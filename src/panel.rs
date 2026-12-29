//! Panels, and what folds.

use compost_components::canvas::{CanvasPaint, DrawScope};
use compost_ui::{
    CursorEventContent, DownRequirement, FocusState, PointerEventPass, PointerInputScope,
    PressKeyEventType, PxPosition,
    modifier::{
        BuildModifierNode, CursorModifierExt as _, FocusModifierExt as _, ModifierBuildContext,
        ModifierCapabilityExt as _,
    },
    provide_context,
    winit::window::CursorIcon,
};

use crate::{
    DittoSizes, Handler, IconSize, MenuEntry, MenuItem, answer_row,
    carry::LIFT,
    context_menu, ditto_sized, floating_content, inline_edit,
    kit::{Latest, latest, *},
    place::{PanelAround, tells_where, with_panel_around},
    property_rows, scroll_column,
    typed::KeysBack,
};

/// The edge of the window a docked panel fills.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Edge {
    /// The left side.
    Left,
    /// The right side.
    Right,
    /// The foot.
    Bottom,
}

/// # panel
///
/// A titled place for one thing, floating over the view or filling a side of the window.
///
/// What it holds scrolls under a fade where it is too tall. Give the panel its width: 288, from 220 to 560.
///
/// ## Parameters
///
/// - `title` — names the thing it shows, never the kind of panel.
/// - `content` — what it holds.
/// - `modifier` — layout around it.
/// - `icon` — a picture before its title.
/// - `docked` — the side of the window it fills.
/// - `folded` — whether only its heading shows.
/// - `on_fold` — takes whether it shall be, from one press anywhere on its heading, which is one button; its arrow only
///   shows whether it is open. Without it, it doesn't fold.
/// - `actions` — at most two icon buttons, which are there while it is open.
/// - `menu` — whatever else its heading can do, on a right press.
/// - `scrolls` — false for a list or table that scrolls by itself, which then has the panel's whole width.
#[compost]
pub fn panel(
    #[prop(into)] title: String,
    content: RenderSlot,
    modifier: Option<Modifier>,
    icon: Option<Symbol>,
    docked: Option<Edge>,
    folded: Option<bool>,
    on_fold: Option<CallbackWith<bool>>,
    actions: Option<RenderSlot>,
    menu: Option<CallbackWith<(), Vec<MenuEntry>>>,
    scrolls: Option<bool>,
) {
    let name = title.clone();
    let heading = move || heading_words(title.clone(), icon, None);
    panel_frame(name, heading, move || content.render())
        .modifier(modifier.unwrap_or_default())
        .docked_optional(docked)
        .folded(folded.unwrap_or(false))
        .on_fold_optional(on_fold)
        .actions_shared(actions.unwrap_or_else(RenderSlot::empty))
        .menu_optional(menu)
        .scrolls(scrolls.unwrap_or(true));
}

#[compost]
pub(crate) fn panel_title(title: String, modifier: Modifier, quiet: Option<bool>) {
    let colors = Ditto::colors();
    text(title)
        .modifier(modifier)
        .style(Ditto::types().panel_title)
        .color(if quiet.unwrap_or(false) {
            colors.on_surface_variant
        } else {
            colors.primary
        });
}

/// The name in a panel's heading, typed anew while `naming` says so, where `on_rename` hears that.
#[compost]
pub(crate) fn panel_name(
    title: String,
    naming: State<bool>,
    modifier: Modifier,
    on_rename: Option<Handler<String>>,
) {
    let Some(on_rename) = on_rename.filter(|_| naming.get()) else {
        panel_title(title, modifier);
        return;
    };
    inline_edit(
        title,
        move |name| on_rename.call(name),
        move |_| naming.set(false),
    )
    .modifier(modifier)
    .style(Ditto::types().panel_title);
}

/// What the program `said` for the menu of a heading that can be renamed, with Rename first of all, but where the program
/// has one of its own, as a thing's own menu does.
pub(crate) fn with_rename(
    said: Vec<MenuEntry>,
    words: &str,
    on_rename: impl Fn() + 'static,
) -> Vec<MenuEntry> {
    let renames = |entry: &MenuEntry| match entry {
        MenuEntry::Item(item) => item.words.trim_end_matches(['…', '.']) == words,
        _ => false,
    };
    if said.iter().any(renames) {
        return said;
    }
    let rename = MenuItem::new(words, on_rename).keys("F2");
    [vec![rename.into()], said].concat()
}

/// How strong a floating panel's heading lights at its top edge, and how far down it the light has gone.
const HEADING_LIGHT: f32 = 0.05;
const LIGHT_REACH: f32 = 0.5;

/// The light on a floating panel's heading while the pointer is anywhere on it, its buttons too: from its top edge, gone
/// half way down, and never a band. The panel's own shape rounds its corners. It comes and goes at once.
pub(crate) fn heading_light(under: Modifier) -> Modifier {
    under.push_build(HeadingLight)
}

struct HeadingLight;

impl BuildModifierNode for HeadingLight {
    fn materialize(&self, context: &mut ModifierBuildContext) -> Option<Modifier> {
        let over = context.state(InteractionState::new);
        let watched = Modifier::new().hoverable(over, true);
        if !over.with(InteractionState::is_hovered) {
            return Some(watched);
        }
        let color = Ditto::colors().primary;
        Some(watched.draw_behind(move |scope: DrawScope| {
            let stops = [
                (0.0, color.with_alpha(HEADING_LIGHT)),
                (LIGHT_REACH, color.with_alpha(0.0)),
            ];
            scope.draw_linear_gradient([0.0, 0.0], [0.0, scope.height], &stops);
        }))
    }
}

/// How a panel's heading folds it.
#[derive(Clone)]
struct Folding {
    /// What a screen reader calls it.
    name: String,
    /// And what a press does.
    says: String,
    /// The newest, so that a panel drawn anew between press and release still hears it.
    fold: Latest<Option<Callback>>,
    keys: FocusRequester,
    /// Which of Enter and Space went down on it.
    held: State<Option<NamedKey>>,
}

/// A panel's heading, which folds it at one press, as that is let go: the hand over all of it, and one stop for the keys,
/// with a ring inside its edges. What is typed in it, or pressed on a button of it, doesn't press it.
fn folds(under: Modifier, folding: Folding) -> Modifier {
    let Folding {
        name,
        says,
        fold,
        keys,
        held,
    } = folding;
    let press = Callback::new(move || {
        if let Some(fold) = fold.get() {
            fold.call();
        }
    });
    let ringed = if keys.is_focus_visible() {
        let color = Ditto::colors().primary;
        // Its middle 3 px within the heading's edges.
        under.draw_over(move |scope: DrawScope| {
            let px = |dp: f64| Dp(dp).to_pixels_f32();
            scope.draw_round_rect(
                [px(3.0); 2],
                [scope.width - px(6.0), scope.height - px(6.0)],
                px(8.0),
                CanvasPaint::stroke(color, px(2.0)),
            );
        })
    } else {
        under
    };
    ringed
        .semantics(SemanticsArgs {
            label: Some(name),
            role: Some(Role::Button),
            state_description: Some(says),
            on_click: Some(press),
            ..SemanticsArgs::default()
        })
        .on_focus_changed(move |_: FocusState| {
            held.set_if_changed(None);
        })
        .on_key_event(move |event| {
            let pressed = event
                .named()
                .filter(|key| matches!(key, NamedKey::Enter | NamedKey::Space));
            // On one of its buttons, or in its name's field, they are that one's own.
            if pressed.is_none() || !keys.is_focused() {
                return false;
            }
            // Once, as it is let go, however long it is held.
            if event.is_key_down() {
                held.set_if_changed(pressed);
            } else if held.get() == pressed {
                held.set(None);
                press.call();
            }
            true
        })
        .focus_requester(keys)
        .focusable()
        .hover_cursor_icon(CursorIcon::Pointer)
        .pointer_input_once(move |mut scope| async move {
            scope
                .await_each_gesture(move |scope| heading_press(scope, press))
                .await;
        })
}

async fn heading_press(mut scope: PointerInputScope, press: Callback) {
    let (pass, left) = (PointerEventPass::Main, Some(PressKeyEventType::Left));
    let Some(mut down) = scope
        .await_first_down(pass, left, DownRequirement::Unconsumed)
        .await
    else {
        return;
    };
    down.consume();
    let pointer = down.change.pointer_id;
    let start = down.local_position.unwrap_or(PxPosition::ZERO);
    loop {
        let mut event = scope.await_pointer_event(pass).await;
        if event.is_cancelled() {
            return;
        }
        let Some(change) = (event.changes.iter_mut()).find(|change| change.pointer_id == pointer)
        else {
            continue;
        };
        if change.is_consumed() || matches!(change.content, CursorEventContent::Cancelled(_)) {
            return;
        }
        let released = matches!(change.content, CursorEventContent::Released(_));
        if released {
            change.consume();
        }
        // Once it has gone far enough to carry the panel it folds nothing, wherever it is let go.
        let here = event.cursor_position.unwrap_or(start);
        if here.distance_to(start) >= LIFT.to_pixels_f32() {
            return;
        }
        if released {
            press.call();
            return;
        }
    }
}

/// How high a panel's heading is.
pub(crate) fn heading_height() -> Dp {
    Dp(if Ditto::touch() { 48.0 } else { 36.0 })
}

/// # panel_heading
///
/// The heading of a [`panel`] alone, for a place whose program lays out what is under it: a pane, a window of a panel's
/// own.
///
/// ## Parameters
///
/// - `title` — what it is.
/// - `modifier` — layout around it.
/// - `icon` — a picture before its title.
/// - `menu` — whatever it can do, on a right press.
/// - `actions` — at most two small icon buttons.
/// - `icon_color` — for an icon whose colour says its kind, as in a tree.
#[compost]
pub fn panel_heading(
    #[prop(into)] title: String,
    modifier: Option<Modifier>,
    icon: Option<Symbol>,
    menu: Option<CallbackWith<(), Vec<MenuEntry>>>,
    actions: Option<RenderSlot>,
    icon_color: Option<Color>,
) {
    let entries = move || menu.map_or_else(Vec::new, |menu| menu.call(()));
    context_menu(entries, move || {
        let title = title.clone();
        row()
            .modifier(
                Modifier::new()
                    .fill_max_width()
                    .height(heading_height())
                    .padding(Padding::new(
                        Ditto::sizes().padding,
                        Dp::ZERO,
                        Dp(4.0),
                        Dp::ZERO,
                    )),
            )
            .item_spacing(Dp(2.0))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .children(move || {
                heading_words(title.clone(), icon, icon_color);
                if let Some(actions) = actions {
                    actions.render();
                }
            });
    })
    .modifier(modifier.unwrap_or_default());
}

/// The picture and the title of a heading.
fn heading_words(title: String, icon: Option<Symbol>, icon_color: Option<Color>) {
    if let Some(symbol) = icon {
        let end = Padding::new(Dp::ZERO, Dp::ZERO, Dp(6.0), Dp::ZERO);
        crate::icon(symbol)
            .modifier(Modifier::new().padding(end))
            .size(Ditto::sizes().small_icon)
            .tint(icon_color.unwrap_or_else(Ditto::quiet_ink));
    }
    panel_title(title, Modifier::new().weight(1.0));
}

/// A panel called `name`, `headed` being the gestures its heading has beyond folding.
#[compost]
pub(crate) fn panel_frame(
    name: String,
    heading: RenderSlot,
    content: RenderSlot,
    modifier: Option<Modifier>,
    docked: Option<Edge>,
    folded: Option<bool>,
    on_fold: Option<CallbackWith<bool>>,
    headed: Option<Modifier>,
    actions: Option<RenderSlot>,
    menu: Option<CallbackWith<(), Vec<MenuEntry>>>,
    scrolls: Option<bool>,
) {
    let folded = folded.unwrap_or(false);
    let scrolls = scrolls.unwrap_or(true);
    let around = PanelAround::remember();
    let modifier = tells_where(modifier.unwrap_or_default(), around);
    let ground = if docked.is_none() {
        modifier.floating(Floating::Panel)
    } else {
        modifier.background(Ditto::colors().glass)
    };
    let headed = headed.unwrap_or_default();
    let entries = move || menu.map_or_else(Vec::new, |menu| menu.call(()));
    let words = Ditto::words();
    let folding = Folding {
        name,
        says: if folded { words.open() } else { words.fold() },
        fold: latest(on_fold.map(|on_fold| Callback::new(move || on_fold.call(!folded)))),
        keys: remember(FocusRequester::new).get(),
        held: remember(|| None),
    };
    let floats = docked.is_none();
    boxed().modifier(ground).children(move || {
        let (headed, folding) = (headed.clone(), folding.clone());
        panel_content(around, move || {
            let (headed, folding) = (headed.clone(), folding.clone());
            column()
                .modifier(Modifier::new().fill_max_width())
                .children(move || {
                    let (headed, folding) = (headed.clone(), folding.clone());
                    context_menu(entries, move || {
                        let mut held = Modifier::new().fill_max_width().height(heading_height());
                        if on_fold.is_some() {
                            // Outside the drag, which must see each press first.
                            held = folds(held, folding.clone());
                        }
                        held = held.then(headed.clone());
                        if floats {
                            held = heading_light(held);
                        }
                        let side = Ditto::sizes().padding.0;
                        row()
                            .modifier(held.padding(Padding::new(
                                Dp(side),
                                Dp::ZERO,
                                Dp(4.0),
                                Dp::ZERO,
                            )))
                            .item_spacing(Dp(2.0))
                            .cross_axis_alignment(CrossAxisAlignment::Center)
                            .children(move || {
                                heading.render();
                                ditto_sized(DittoSizes::COMPACT, || {
                                    if let Some(actions) = actions.filter(|_| !folded) {
                                        actions.render();
                                    }
                                    if on_fold.is_some() {
                                        fold_mark(folded);
                                    }
                                });
                            });
                    });
                    unfolding(!folded, move || {
                        let inside = Modifier::new().fill_max_width();
                        if scrolls {
                            scroll_column(move || {
                                panel_body(move || content.render());
                            })
                            .modifier(inside);
                            return;
                        }
                        let foot = if docked.is_none() { 12.0 } else { 0.0 };
                        column()
                            .modifier(inside.clip_shape(corners([0.0, 0.0, foot, foot].map(Dp))))
                            .children_shared(content);
                    });
                });
            if let Some(docked) = docked {
                docked_line(docked);
            }
        });
    });
}

/// What floats in a panel that stands where `around` says.
#[compost]
fn panel_content(around: PanelAround, content: RenderSlot) {
    floating_content(move || with_panel_around(Some(around), || content.render()));
}

/// Whether a panel is open: an icon with the room of a button, and none of what makes it one.
#[compost]
fn fold_mark(folded: bool) {
    let size = IconSize::Normal;
    boxed()
        .modifier(Modifier::new().size(size.across(), size.across()))
        .alignment(Alignment::Center)
        .children(move || {
            icon(if folded {
                DittoIcons::KEYBOARD_ARROW_DOWN
            } else {
                DittoIcons::KEYBOARD_ARROW_UP
            })
            .size(size.icon())
            .tint(Ditto::quiet_ink());
        });
}

/// The one line a docked panel has, on the edge that faces the work.
#[compost]
fn docked_line(docked: Edge) {
    let one = Dp(1.0);
    let line = Modifier::new();
    let line = match docked {
        Edge::Left => (line.align(Alignment::CenterEnd).width(one)).fill_max_height(),
        Edge::Right => (line.align(Alignment::CenterStart).width(one)).fill_max_height(),
        Edge::Bottom => (line.align(Alignment::TopCenter).height(one)).fill_max_width(),
    };
    boxed()
        .modifier(Modifier::new().match_parent_size())
        .children(move || {
            spacer().modifier(line.clone().background(Ditto::colors().outline_variant));
        });
}

#[compost]
fn panel_body(content: RenderSlot) {
    let side = Ditto::sizes().padding.0;
    property_rows(move || content.render()).modifier(
        Modifier::new().fill_max_width().padding(Padding::new(
            Dp(side),
            Dp::ZERO,
            Dp(side),
            Dp(side),
        )),
    );
}

/// `content` while `open`. It is there and gone at once.
#[compost]
pub(crate) fn unfolding(open: bool, content: RenderSlot) {
    if open {
        content.render();
    }
}

/// # popover
///
/// The surface of a panel with no heading, for the small things that float beside what they are about: a rename box, a
/// card, a legend.
///
/// ## Parameters
///
/// - `content` — what stands on it.
/// - `modifier` — layout around it.
#[compost]
pub fn popover(content: RenderSlot, modifier: Option<Modifier>) {
    boxed()
        .modifier(modifier.unwrap_or_default().floating(Floating::Panel))
        .children(move || {
            floating_content(move || {
                column()
                    .modifier(Modifier::new().padding_all(Ditto::sizes().padding))
                    .item_spacing(Ditto::sizes().gap)
                    .children_shared(content);
            });
        });
}

/// # one_off_panel
///
/// The panel of something done once: its settings, then Cancel and the button that does it, in the coloured outline.
///
/// Enter does it and Escape cancels, which leaves no trace of it. A mode that stays on, such as sculpting, is a
/// [`panel`].
///
/// ## Parameters
///
/// - `title` — what is done.
/// - `on_main` — does it.
/// - `content` — its settings.
/// - `on_cancel` — takes it back; without it there is nothing to take back, and the main button alone closes it.
/// - `cancel` — what that is called, Cancel unless said otherwise: Close where `on_main` mends what the panel found and
///   leaving changes nothing.
/// - `modifier` — layout around it.
/// - `main` — what the main button says, Apply unless said otherwise.
/// - `icon` — a picture before its title.
/// - `enabled` — whether it can be done now.
/// - `busy` — its work runs.
/// - `aside` — what else can be done to an item it edits, such as Delete, at the foot's left.
#[compost]
pub fn one_off_panel(
    #[prop(into)] title: String,
    on_main: Callback,
    content: RenderSlot,
    on_cancel: Option<Callback>,
    #[prop(into)] cancel: Option<String>,
    modifier: Option<Modifier>,
    #[prop(into)] main: Option<String>,
    icon: Option<Symbol>,
    enabled: Option<bool>,
    busy: Option<bool>,
    aside: Option<RenderSlot>,
) {
    let main = main.unwrap_or_else(|| Ditto::words().apply());
    let enabled = enabled.unwrap_or(true);
    let keys = remember(FocusRequester::new).get();
    launch((), async move { keys.request_focus() });
    let around = PanelAround::remember();
    let floats = tells_where(modifier.unwrap_or_default(), around).floating(Floating::OneOff);
    let heard = floats.on_key_event(move |event| {
        if !event.is_key_down() {
            return false;
        }
        if event.is(NamedKey::Enter) {
            if enabled {
                on_main.call();
            }
            return enabled;
        }
        let cancels = event.is(NamedKey::Escape);
        if cancels {
            on_cancel.unwrap_or(on_main).call();
        }
        cancels
    });
    boxed()
        .modifier(heard.focus_requester(keys).focus_target())
        .children(move || {
            let (title, main, cancel) = (title.clone(), main.clone(), cancel.clone());
            provide_context(KeysBack(Some(keys)), move || {
                panel_content(around, move || {
                    let (title, main, cancel) = (title.clone(), main.clone(), cancel.clone());
                    column()
                        .modifier(Modifier::new().fill_max_width())
                        .children(move || {
                            let side = Ditto::sizes().padding;
                            let title = title.clone();
                            let stands = Modifier::new().fill_max_width().height(heading_height());
                            row()
                                .modifier(heading_light(stands).padding_symmetric(side, Dp::ZERO))
                                .item_spacing(Dp(8.0))
                                .cross_axis_alignment(CrossAxisAlignment::Center)
                                .children(move || {
                                    if let Some(symbol) = icon {
                                        crate::icon(symbol).size(Ditto::sizes().small_icon);
                                    }
                                    panel_title(title.clone(), Modifier::new().weight(1.0));
                                });
                            column()
                                .modifier(Modifier::new().weight_with_fill(1.0, false))
                                .children(move || {
                                    scroll_column(move || {
                                        property_rows(move || content.render()).modifier(
                                            Modifier::new().fill_max_width().padding_symmetric(
                                                Ditto::sizes().padding,
                                                Dp::ZERO,
                                            ),
                                        );
                                    })
                                    .modifier(Modifier::new().fill_max_width());
                                });
                            answer_row(main.clone(), move || on_main.call())
                                .modifier(Modifier::new().padding(Padding::new(
                                    Dp(side.0),
                                    Dp(16.0),
                                    Dp(side.0),
                                    Dp(side.0),
                                )))
                                .on_cancel_optional(on_cancel)
                                .cancel_optional(cancel.clone())
                                .enabled(enabled)
                                .busy(busy.unwrap_or(false))
                                .aside_shared(aside.unwrap_or_else(RenderSlot::empty));
                        });
                })
            });
        });
}

/// An arrow that turns over as what it heads folds.
#[compost]
pub(crate) fn fold_arrow(open: bool, modifier: Option<Modifier>) {
    let turn = if open { 0.0 } else { -90.0 };
    icon(DittoIcons::KEYBOARD_ARROW_DOWN)
        .modifier(modifier.unwrap_or_default().rotate(turn))
        .size(Dp(14.0))
        .tint(Ditto::colors().on_surface_variant);
}
