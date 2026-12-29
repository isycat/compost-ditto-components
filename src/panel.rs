//! Panels, and what folds.

use std::time::Duration;

use compost_components::animated_visibility::{VisibilityTransition, animated_visibility};
use compost_foundation::pointer_gestures::{
    DOUBLE_TAP_TIMEOUT, TapHandlers, detect_double_tap_gestures,
};
use compost_ui::{
    PointerEventPass, PressKeyEventType, PxPosition, modifier::FocusModifierExt as _,
    provide_context, time::Instant,
};

use crate::{
    Handler, MenuEntry, answer_row,
    carry::TOUCH_SLOP,
    context_menu, floating_content, icon_button, inline_edit,
    kit::*,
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
/// - `on_fold` — takes whether it shall be, from its arrow or a double press; without it, it doesn't fold.
/// - `actions` — at most two small icon buttons, which still work while it is folded.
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
    let heading = move || heading_words(title.clone(), icon, None);
    panel_frame(heading, move || content.render())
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

/// How long after the first press a second one on a panel's name still belongs to it.
const SECOND_PRESS: Duration = Duration::from_secs(3);

/// The name in a panel's heading. A slow second press on it begins typing another, where `on_rename` hears that; two
/// quick ones fold the panel.
#[compost]
pub(crate) fn panel_name(title: String, modifier: Modifier, on_rename: Option<Handler<String>>) {
    let naming = remember(|| false);
    let Some(on_rename) = on_rename else {
        panel_title(title, modifier);
        return;
    };
    if naming.get() {
        inline_edit(
            title,
            move |name| on_rename.call(name),
            move |_| naming.set(false),
        )
        .modifier(modifier)
        .style(Ditto::types().panel_title);
        return;
    }
    boxed().modifier(modifier).children(move || {
        // Only watched, so that the heading still folds the panel and carries it.
        let watched = Modifier::new().pointer_input_once(move |mut scope| async move {
            let pass = PointerEventPass::Initial;
            let mut last = None::<Instant>;
            loop {
                let event = scope.await_pointer_event(pass).await;
                if !event.is_press()
                    || !event.is_pressed(PressKeyEventType::Left)
                    || !event.is_pointer_inside()
                {
                    continue;
                }
                let Some(press) = event.changes.first().cloned() else {
                    continue;
                };
                let from = event.cursor_position.unwrap_or(PxPosition::ZERO);
                let since = last.map(|last| press.timestamp.saturating_duration_since(last));
                let mut still = true;
                loop {
                    let now = scope.await_pointer_event(pass).await;
                    if now.is_cancelled() {
                        break;
                    }
                    let at = now.cursor_position.unwrap_or(from);
                    still &= at.distance_to(from) < TOUCH_SLOP.to_pixels_f32();
                    if !now.is_pressed(PressKeyEventType::Left) {
                        break;
                    }
                }
                last = still.then_some(press.timestamp);
                if still
                    && since
                        .is_some_and(|since| (DOUBLE_TAP_TIMEOUT..=SECOND_PRESS).contains(&since))
                {
                    naming.set(true);
                }
            }
        });
        panel_title(title.clone(), watched);
    });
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

/// A panel, `headed` being the gestures its heading has beyond folding.
#[compost]
pub(crate) fn panel_frame(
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
    boxed().modifier(ground).children(move || {
        let headed = headed.clone();
        panel_content(around, move || {
            let headed = headed.clone();
            column()
                .modifier(Modifier::new().fill_max_width())
                .children(move || {
                    let headed = headed.clone();
                    context_menu(entries, move || {
                        let mut held = Modifier::new().fill_max_width().height(heading_height());
                        if let Some(on_fold) = on_fold {
                            // The taps outside the drag: they keep each press to themselves, and the drag must see it first.
                            let double = CallbackWith::new(move |_| on_fold.call(!folded));
                            held = held.pointer_input(
                                (folded, on_fold),
                                move |mut scope| async move {
                                    let taps = TapHandlers {
                                        on_double_tap: Some(double),
                                        ..TapHandlers::default()
                                    };
                                    detect_double_tap_gestures(&mut scope, taps).await;
                                },
                            );
                        }
                        let side = Ditto::sizes().padding.0;
                        row()
                            .modifier(held.then(headed.clone()).padding(Padding::new(
                                Dp(side),
                                Dp::ZERO,
                                Dp(4.0),
                                Dp::ZERO,
                            )))
                            .item_spacing(Dp(2.0))
                            .cross_axis_alignment(CrossAxisAlignment::Center)
                            .children(move || {
                                heading.render();
                                if let Some(actions) = actions {
                                    actions.render();
                                }
                                if let Some(on_fold) = on_fold {
                                    fold_button(folded, move || on_fold.call(!folded));
                                }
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

#[compost]
fn fold_button(folded: bool, on_fold: Callback) {
    let words = Ditto::words();
    let (symbol, says) = if folded {
        (DittoIcons::KEYBOARD_ARROW_DOWN, words.open())
    } else {
        (DittoIcons::KEYBOARD_ARROW_UP, words.fold())
    };
    icon_button(symbol, says, move || on_fold.call());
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

/// `content` while `open`, which folds away to nothing: at once with reduced motion.
#[compost]
pub(crate) fn unfolding(open: bool, content: RenderSlot) {
    let time = AnimationSpec::tween(Ditto::motion().standard());
    let folds = VisibilityTransition::resize_from(Alignment::TopStart).animate_with(time);
    animated_visibility(open, move || content.render())
        .enter(folds)
        .exit(folds);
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
                            row()
                                .modifier(
                                    Modifier::new()
                                        .fill_max_width()
                                        .height(heading_height())
                                        .padding_symmetric(side, Dp::ZERO),
                                )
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
    let turn = animate_float_as_state(
        if open { 0.0 } else { -90.0 },
        AnimationSpec::tween(Ditto::motion().standard()),
    )
    .value();
    icon(DittoIcons::KEYBOARD_ARROW_DOWN)
        .modifier(modifier.unwrap_or_default().rotate(turn))
        .size(Dp(14.0))
        .tint(Ditto::colors().on_surface_variant);
}
