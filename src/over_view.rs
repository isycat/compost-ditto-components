//! What floats over a view of the document.

use std::rc::Rc;

use compost_components::{
    canvas::{CanvasPaint, DrawScope, draw_behind},
    md3::{
        modifier::ModifierExt as _, scrollable::remember_scroll_state, text::TextAlign,
        theme::TextStyle,
    },
};
use compost_ui::{
    AxisConstraint, ComputedData, Constraint, DownRequirement, LayoutPolicy, LayoutResult,
    MeasurementError, PointerEventPass, PressKeyEventType, Px, PxPosition,
    layout::{MeasureScope, layout},
    modifier::{CursorModifierExt as _, FocusModifierExt as _},
    winit::window::CursorIcon,
};

use crate::{
    Along, ButtonKind, Handler, IconSize, MenuEntry, Side, button, floating_content, icon_button,
    kit::*,
    menu,
    panel::{heading_height, heading_light, panel_title},
    panel_tabs::{TAB_SIDE, panel_tab_item},
};

/// # heads_up
///
/// What a drag has changed so far, signed, large at the top of the view: “+2 mm”, “+35°”.
///
/// Show it only during a drag, and never a value that shows elsewhere. It stands 16 dp under the breadcrumb, in the
/// middle of the free view.
///
/// ## Parameters
///
/// - `change` — what has changed.
/// - `modifier` — layout around it.
#[compost]
pub fn heads_up(#[prop(into)] change: String, modifier: Option<Modifier>) {
    text(change)
        .modifier(modifier.unwrap_or_default())
        .style(TextStyle {
            font_features: Some("tnum"),
            ..Ditto::types().heads_up
        })
        .color(Ditto::colors().on_surface);
}

/// One answer to a [`prompt`].
#[derive(Clone, PartialEq)]
pub struct Answer {
    /// What it says.
    pub text: String,
    /// Whether it deletes something, and so is red.
    pub deletes: bool,
    /// Gives it.
    pub on_click: Handler,
}

impl Answer {
    /// `text`, which does `on_click`.
    pub fn new(text: impl Into<String>, on_click: impl Fn() + 'static) -> Self {
        Self {
            text: text.into(),
            deletes: false,
            on_click: Handler::new(move |()| on_click()),
        }
    }

    /// Whether it deletes something.
    pub fn deletes(mut self, deletes: bool) -> Self {
        self.deletes = deletes;
        self
    }
}

/// # prompt
///
/// A question over the view that does not stop the work: at its top, in the middle, all of it centred.
///
/// Enter gives the last answer and Escape the first. What the program can simply do needs no question, and what cannot
/// be undone needs a [`dialog`](crate::dialog()).
///
/// ## Parameters
///
/// - `question` — what is asked.
/// - `answers` — in one row, the likely one last.
/// - `modifier` — layout around it.
/// - `about` — what depends on it.
/// - `icon` — a picture beside the question.
#[compost]
pub fn prompt(
    #[prop(into)] question: String,
    answers: Vec<Answer>,
    modifier: Option<Modifier>,
    #[prop(into)] about: Option<String>,
    icon: Option<Symbol>,
) {
    let keys = remember(FocusRequester::new).get();
    launch((), async move { keys.request_focus() });
    let about = about.unwrap_or_default();
    let floats = modifier.unwrap_or_default().floating(Floating::OneOff);
    let (first, last) = (answers.first().cloned(), answers.last().cloned());
    let heard = floats.on_key_event(move |event| {
        if !event.is_key_down() {
            return false;
        }
        let gives = match event.named() {
            Some(NamedKey::Enter) => &last,
            Some(NamedKey::Escape) => &first,
            _ => return false,
        };
        if let Some(answer) = gives {
            answer.on_click.call(());
        }
        true
    });
    boxed()
        .modifier(heard.focus_requester(keys).focusable())
        .children(move || {
            let (question, about, answers) = (question.clone(), about.clone(), answers.clone());
            floating_content(move || {
                let (question, about, answers) = (question.clone(), about.clone(), answers.clone());
                column()
                    .modifier(Modifier::new().padding_symmetric(Dp(20.0), Dp(16.0)))
                    .item_spacing(Dp(2.0))
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .children(move || {
                        hung(question.clone()).picture_optional(icon);
                        if !about.is_empty() {
                            text(about.clone())
                                .style(Ditto::types().body)
                                .align(TextAlign::Center)
                                .color(Ditto::colors().on_surface_variant)
                                .lines(3);
                        }
                        let answers = answers.clone();
                        row()
                            .modifier(Modifier::new().padding(Padding::new(
                                Dp::ZERO,
                                Dp(12.0),
                                Dp::ZERO,
                                Dp::ZERO,
                            )))
                            .item_spacing(Dp(12.0))
                            .children(move || {
                                for (at, answer) in answers.iter().enumerate() {
                                    let main = at + 1 == answers.len() && at > 0;
                                    let kind = match (main, answer.deletes) {
                                        (true, true) => ButtonKind::MainDelete,
                                        (true, false) => ButtonKind::Main,
                                        _ if answers.len() == 1 => ButtonKind::Main,
                                        (false, true) => ButtonKind::Delete,
                                        (false, false) => ButtonKind::Plain,
                                    };
                                    let gives = answer.on_click.clone();
                                    key(at, || {
                                        button(answer.text.clone(), move || gives.call(()))
                                            .kind(kind);
                                    });
                                }
                            });
                    });
            });
        });
}

/// The question in the middle of its room, its icon hung 8 to the left of it, with as much room kept at the right.
#[compost]
fn hung(question: String, picture: Option<Symbol>) {
    layout(Hung).child(move || {
        text(question.clone())
            .style(Ditto::types().title)
            .color(Ditto::colors().on_surface);
        if let Some(picture) = picture {
            icon(picture).size(Dp(20.0));
        }
    });
}

#[derive(Clone, Copy, PartialEq)]
struct Hung;

impl LayoutPolicy for Hung {
    fn measure(&self, scope: &mut MeasureScope<'_>) -> Result<LayoutResult, MeasurementError> {
        let most = scope.parent_constraint();
        let (across, down) = (most.width().max, most.height().max);
        let children = scope.children();
        let up_to = |across| {
            Constraint::new(
                AxisConstraint::new(Px::ZERO, across),
                AxisConstraint::new(Px::ZERO, down),
            )
        };
        let picture = match children.get(1) {
            Some(picture) => Some((*picture, picture.measure(scope, &up_to(across))?.size())),
            None => None,
        };
        let side = picture.map_or(0, |(_, size)| size.width.0 + Dp(8.0).to_px().0);
        let free = across.map(|across| Px((across.0 - side * 2).max(0)));
        let said = children[0].measure(scope, &up_to(free))?.size();
        let height = said
            .height
            .max(picture.map_or(Px::ZERO, |(_, size)| size.height));
        let mut result = LayoutResult::new(ComputedData {
            width: Px(said.width.0 + side * 2),
            height,
        });
        let middle = |own: Px| Px((height.0 - own.0) / 2);
        result.place_child(children[0], PxPosition::new(Px(side), middle(said.height)));
        if let Some((picture, size)) = picture {
            result.place_child(picture, PxPosition::new(Px::ZERO, middle(size.height)));
        }
        Ok(result)
    }
}

/// # second_view
///
/// A second look at the document, floating over the first.
///
/// Its heading has the name, at most one grey remark, then the swap or the expanding, and the cross. Where it can show more
/// than one thing, tabs name them in place of the name; whatever else is chosen about the view is in the menu of its
/// [`view_eye`]. It is dragged by the heading and sized by its corner.
///
/// ## Parameters
///
/// - `name` — what it shows.
/// - `on_close` — closes it.
/// - `content` — the view.
/// - `modifier` — layout around it, with its size.
/// - `remark` — says more, in grey.
/// - `on_swap` — exchanges it with the main view.
/// - `on_expand` — makes it the main view, where there is nothing to exchange.
/// - `on_drag` — takes how far it was dragged, right and down.
/// - `on_size` — takes how much larger it was made, right and down.
/// - `tabs` — the things it can show.
/// - `shown` — the one that is lit.
/// - `on_tab` — takes the one pressed.
#[compost]
pub fn second_view(
    #[prop(into)] name: String,
    on_close: Callback,
    content: RenderSlot,
    modifier: Option<Modifier>,
    #[prop(into)] remark: Option<String>,
    on_swap: Option<Callback>,
    on_expand: Option<Callback>,
    on_drag: Option<CallbackWith<[Dp; 2]>>,
    on_size: Option<CallbackWith<[Dp; 2]>>,
    tabs: Option<Vec<String>>,
    shown: Option<usize>,
    on_tab: Option<CallbackWith<usize>>,
) {
    let remark = remark.unwrap_or_default();
    let tabs: Rc<[String]> = tabs.unwrap_or_default().into();
    boxed()
        .modifier(modifier.unwrap_or_default().floating(Floating::Panel))
        .children(move || {
            let (name, remark, tabs) = (name.clone(), remark.clone(), tabs.clone());
            floating_content(move || {
                let (name, remark, tabs) = (name.clone(), remark.clone(), tabs.clone());
                column()
                    .modifier(Modifier::new().fill_max_width())
                    .children(move || {
                        second_heading(name.clone(), remark.clone(), tabs.clone(), on_close)
                            .shown_optional(shown)
                            .on_tab_optional(on_tab)
                            .on_swap_optional(on_swap)
                            .on_expand_optional(on_expand)
                            .on_drag_optional(on_drag);
                        boxed()
                            .modifier(
                                Modifier::new()
                                    .weight(1.0)
                                    .fill_max_width()
                                    .padding(Padding::new(Dp(8.0), Dp::ZERO, Dp(8.0), Dp(8.0)))
                                    .clip_shape(rounded(Dp(8.0)))
                                    .background(Ditto::colors().surface_lowest),
                            )
                            .children_shared(content);
                    });
                size_corner().on_size_optional(on_size);
            });
        });
}

#[compost]
fn second_heading(
    name: String,
    remark: String,
    tabs: Rc<[String]>,
    on_close: Callback,
    on_swap: Option<Callback>,
    on_expand: Option<Callback>,
    on_drag: Option<CallbackWith<[Dp; 2]>>,
    shown: Option<usize>,
    on_tab: Option<CallbackWith<usize>>,
) {
    let start = Ditto::sizes().padding.0 - if tabs.is_empty() { 0.0 } else { TAB_SIDE.0 };
    let stands = heading_light(Modifier::new().fill_max_width().height(heading_height()));
    row()
        .modifier(carried(stands, on_drag).padding(Padding::new(
            Dp(start),
            Dp::ZERO,
            Dp(8.0),
            Dp::ZERO,
        )))
        .item_spacing(Dp(4.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            let words = Ditto::words();
            let beside =
                Modifier::new().padding(Padding::new(Dp(4.0), Dp::ZERO, Dp::ZERO, Dp::ZERO));
            let remarked = |place: Modifier| {
                text(remark.clone())
                    .modifier(place)
                    .style(Ditto::types().caption)
                    .color(Ditto::colors().on_surface_variant);
            };
            if tabs.is_empty() {
                panel_title(name.clone(), Modifier::new());
                remarked(Modifier::new().weight(1.0).then(beside));
            } else {
                let (tabs, remark) = (tabs.clone(), remark.clone());
                row()
                    .modifier(Modifier::new().weight(1.0))
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .children(move || {
                        // They scroll where they have no room; what they leave free drags the view.
                        let tabs = tabs.clone();
                        row()
                            .modifier(
                                Modifier::new()
                                    .weight_with_fill(1.0, false)
                                    .horizontal_scroll(remember_scroll_state().controller())
                                    .semantics(SemanticsArgs {
                                        role: Some(Role::TabList),
                                        ..SemanticsArgs::default()
                                    }),
                            )
                            .children(move || {
                                for (at, tab) in tabs.iter().enumerate() {
                                    let lit = at == shown.unwrap_or(0);
                                    panel_tab_item(tab.clone(), lit, move || {
                                        if let Some(on_tab) = on_tab {
                                            on_tab.call(at);
                                        }
                                    });
                                }
                            });
                        if !remark.is_empty() {
                            text(remark.clone())
                                .modifier(beside.clone().size_in(None, Some(Dp(120.0)), None, None))
                                .style(Ditto::types().caption)
                                .color(Ditto::colors().on_surface_variant);
                        }
                    });
            }
            let small = |symbol, says: String, does: Callback| {
                icon_button(symbol, says, move || does.call()).size(IconSize::Small);
            };
            if let Some(on_swap) = on_swap {
                small(DittoIcons::SWAP_HORIZ, words.swap_views(), on_swap);
            }
            if let Some(on_expand) = on_expand {
                small(DittoIcons::OPEN_IN_FULL, words.expand_view(), on_expand);
            }
            small(DittoIcons::CLOSE, words.close(), on_close);
        });
}

/// What a view is sized by: two lines across its corner.
#[compost]
fn size_corner(on_size: Option<CallbackWith<[Dp; 2]>>) {
    let line = Ditto::colors().outline;
    let stands = Modifier::new()
        .align(Alignment::BottomEnd)
        .size(Dp(14.0), Dp(14.0))
        .hover_cursor_icon(CursorIcon::Pointer);
    spacer().modifier(draw_behind(
        carried(stands, on_size),
        move |draw: DrawScope| {
            let (right, foot) = (
                draw.width - Dp(3.0).to_pixels_f32(),
                draw.height - Dp(3.0).to_pixels_f32(),
            );
            for long in [Dp(9.0).to_pixels_f32(), Dp(5.0).to_pixels_f32()] {
                let paint = CanvasPaint::stroke(line, Dp(1.0).to_pixels_f32());
                draw.draw_line([right - long, foot], [right, foot - long], paint);
            }
        },
    ));
}

fn carried(under: Modifier, on_drag: Option<CallbackWith<[Dp; 2]>>) -> Modifier {
    let told = remember(|| on_drag);
    told.set_if_changed(on_drag);
    under.pointer_input_once(move |mut scope| async move {
        scope
            .await_each_gesture(move |mut scope| async move {
                let (pass, left) = (PointerEventPass::Main, Some(PressKeyEventType::Left));
                let unconsumed = DownRequirement::Unconsumed;
                let Some(down) = scope.await_first_down(pass, left, unconsumed).await else {
                    return;
                };
                scope
                    .drag(&down, |change| {
                        let by = change.position_change;
                        change.consume();
                        if let Some(told) = told.get() {
                            told.call([by.x, by.y].map(Dp::from_pixels_f32));
                        }
                    })
                    .await;
            })
            .await;
    })
}

/// # view_eye
///
/// The bare floating eye at a view's bottom right, which opens its view menu: shading, overlays, the channel shown. It
/// has no box and no ground.
///
/// ## Parameters
///
/// - `entries` — what the menu lists.
/// - `modifier` — layout around it.
/// - `small` — in a [`second_view`].
#[compost]
pub fn view_eye(
    entries: CallbackWith<(), Vec<MenuEntry>>,
    modifier: Option<Modifier>,
    small: Option<bool>,
) {
    let open = remember(|| false);
    boxed()
        .modifier(modifier.unwrap_or_default())
        .children(move || {
            icon_button(DittoIcons::VISIBILITY, Ditto::words().view(), move || {
                open.set(!open.get());
            })
            .menu_open(open.get())
            .bare(true)
            .size(if small.unwrap_or(false) {
                IconSize::Small
            } else {
                IconSize::Tool
            })
            .tip_side(Side::Left);
            if open.get() {
                menu(move || open.set(false), move || entries.call(()))
                    .side(Side::Above)
                    .along(Along::End);
            }
        });
}
