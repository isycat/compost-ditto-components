//! A panel's rows: a name and its value.

use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

use compost_components::{
    canvas::{CanvasPath, DrawScope, TextMeasurer},
    md3::text::TextLayoutResult,
};
use compost_foundation::pointer_gestures::{TapHandlers, detect_double_tap_gestures};
use compost_ui::{
    AxisConstraint, ComputedData, Constraint, DownRequirement, LayoutCoordinates, LayoutModifier,
    LayoutModifierChild, LayoutModifierInput, LayoutPolicy, LayoutResult, MeasurementError,
    PointerEventPass, PressKeyEventType, Px, PxPosition,
    layout::{MeasureScope, layout},
    modifier::{CursorModifierExt as _, FocusModifierExt as _, ModifierCapabilityExt as _},
    provide_context, use_context,
    winit::window::CursorIcon,
};

use crate::{
    DittoSizes, MenuEntry, context_menu, ditto_sized, frame::field_button, kit::*,
    press::switchable, switch, theme::MEDIUM, tooltip,
};

/// How wide the names of a panel's rows stand, which dragging the line between a name and its value changes for all of
/// them. [`property_rows`] gives one to its rows.
#[derive(Clone)]
pub struct LabelColumn {
    width: State<Dp>,
    range: (Dp, Dp),
    on_width: Option<Handler<Dp>>,
    names: Rc<RefCell<BTreeMap<u64, String>>>,
}

impl PartialEq for LabelColumn {
    fn eq(&self, other: &Self) -> bool {
        self.width == other.width && self.range == other.range && self.on_width == other.on_width
    }
}

impl LabelColumn {
    /// Keeps a column for as long as what calls this stands, `standard` wide until it is dragged.
    pub fn remember(standard: Dp) -> Self {
        Self {
            width: remember_with_key(standard.0.to_bits(), || standard),
            range: (Dp(48.0), Dp(280.0)),
            on_width: None,
            names: remember(Rc::default).get(),
        }
    }

    /// Dragged no narrower than `least` and no wider than `most`; from a width to the same one, not at all.
    pub fn within(mut self, least: Dp, most: Dp) -> Self {
        self.range = (least, most);
        self
    }

    /// Hears each width it is given by hand, for a program that keeps it.
    pub fn on_width(mut self, hears: impl Fn(Dp) + 'static) -> Self {
        self.on_width = Some(Handler::new(hears));
        self
    }

    fn drag(&self, to: Dp) {
        let (least, most) = self.range;
        let width = Dp(to.0.clamp(least.0, most.0));
        self.set_width(width);
        if let Some(on_width) = &self.on_width {
            on_width.call(width);
        }
    }

    /// The one the rows here stand in.
    pub fn current() -> Option<Self> {
        use_context::<Self>().map(|column| column.get())
    }

    /// Its width.
    pub fn width(&self) -> Dp {
        self.width.get()
    }

    /// Makes it `width` wide.
    pub fn set_width(&self, width: Dp) {
        self.width.set_if_changed(width);
    }
}

/// A row's name in its column, for as long as the row stands.
struct Listed {
    names: Rc<RefCell<BTreeMap<u64, String>>>,
    key: u64,
}

impl Listed {
    fn new(column: &LabelColumn, name: &str) -> Self {
        let mut names = column.names.borrow_mut();
        let key = names.last_key_value().map_or(0, |(last, _)| last + 1);
        names.insert(key, name.to_owned());
        Self {
            names: Rc::clone(&column.names),
            key,
        }
    }
}

impl Drop for Listed {
    fn drop(&mut self) {
        self.names.borrow_mut().remove(&self.key);
    }
}

/// # property_rows
///
/// Rows one under another, 6 apart and 12 by touch, with their names in one column. They are compact in a dialog too.
///
/// ## Parameters
///
/// - `content` — the rows.
/// - `modifier` — layout around them.
/// - `names` — the column their names stand in, its own unless given one.
#[compost]
pub fn property_rows(content: RenderSlot, modifier: Option<Modifier>, names: Option<LabelColumn>) {
    let own = LabelColumn::remember(Ditto::sizes().label);
    ditto_sized(DittoSizes::COMPACT, || {
        provide_context(names.unwrap_or(own), move || {
            column()
                .modifier(modifier.unwrap_or_default())
                .item_spacing(Ditto::sizes().gap)
                .children_shared(content);
        });
    });
}

fn standing(under: Modifier) -> Modifier {
    under
        .fill_max_width()
        .size_in(None, None, Some(Ditto::sizes().control), None)
}

/// What a row says of itself on a second line.
#[compost]
fn about_line(about: String) {
    text(about)
        .modifier(Modifier::new().padding(Padding::new(Dp::ZERO, Dp(2.0), Dp::ZERO, Dp(2.0))))
        .style(Ditto::types().caption)
        .color(Ditto::quiet_ink())
        .lines(6);
}

/// What puts a row's value back to `changed`: to the default, or where `back` says so to what it is elsewhere.
#[compost]
fn back_button(changed: String, back: String, on_back: Option<Callback>) {
    let (symbol, to) = if back.is_empty() {
        (DittoIcons::UNDO, Ditto::words().back_to_default())
    } else {
        (DittoIcons::BACK_TO_SOURCE, back)
    };
    let name = if changed.is_empty() {
        to
    } else {
        format!("{to}: {changed}")
    };
    field_button(symbol, name, move || {
        if let Some(on_back) = on_back {
            on_back.call();
        }
    })
    .tint(Ditto::quiet_ink());
}

/// Whether a page of settings stands where there is room for one column only.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Narrow;

/// Whether what stands here is on a page with room for one column only.
pub(crate) fn narrow() -> bool {
    use_context::<Narrow>().is_some()
}

/// Told by a [`switch`] that it is what a row of a page sets, and by a [`checkbox`](crate::checkbox) where its name is not
/// `above` it.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct PageRowKind {
    pub above: bool,
    switches: State<bool>,
    /// Whether something else stands before it in the row.
    later: State<bool>,
    row: State<Option<LayoutCoordinates>>,
}

impl PageRowKind {
    fn remember(above: bool) -> Self {
        Self {
            above,
            switches: remember(|| false),
            later: remember(|| false),
            row: remember(|| None),
        }
    }

    /// That of the row this stands in.
    pub(crate) fn current() -> Option<Self> {
        use_context::<Option<Self>>()?.get()
    }

    /// Says where in its row what tells it stands.
    pub(crate) fn placed(self, under: Modifier) -> Modifier {
        under.on_layout_coordinates(move |at: LayoutCoordinates| {
            if let Some(row) = self.row.get() {
                self.later
                    .set_if_changed(at.window_bounds().x > row.window_bounds().x);
            }
        })
    }

    /// Tells it for as long as what calls this stands.
    pub(crate) fn told(self) {
        remember_with_key(self, || {
            self.switches.set_if_changed(true);
            Rc::new(Telling(self.switches))
        });
    }
}

struct Telling(State<bool>);

impl Drop for Telling {
    fn drop(&mut self) {
        self.0.try_with_mut(|switches| *switches = false);
    }
}

/// A setting's `value` beside its name. A switch or a checkbox there lines up with the text of the fields in other rows,
/// which stands 8 inside them.
#[compost]
fn on_page_value(value: RenderSlot, modifier: Modifier) {
    let kind = PageRowKind::remember(false);
    let inset = kind.switches.get() && !kind.later.get();
    let stands = modifier
        .push_layout(Inset(if inset { Dp(8.0) } else { Dp::ZERO }))
        .on_layout_coordinates(move |at: LayoutCoordinates| {
            kind.row.set_if_changed(Some(at));
        });
    provide_context(Some(kind), move || {
        row()
            .modifier(stands)
            .item_spacing(Dp(6.0))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .children_shared(value);
    });
}

/// Stands what it holds this far in.
#[derive(Clone, PartialEq)]
struct Inset(Dp);

impl LayoutModifier for Inset {
    fn measure(
        &self,
        input: &LayoutModifierInput<'_>,
        child: &mut dyn LayoutModifierChild,
    ) -> Result<LayoutResult, MeasurementError> {
        let given = input.layout_input.parent_constraint();
        let inset = self.0.to_px();
        let less = |side: Px| (side - inset).max(Px::ZERO);
        let across = AxisConstraint::new(less(given.width().min), given.width().max.map(less));
        let placed = child.measure(&Constraint::new(across, given.height()))?;
        child.place(PxPosition::new(inset, Px::ZERO));
        Ok(LayoutResult::new(ComputedData {
            width: given.width().clamp(placed.width + inset),
            height: placed.height,
        }))
    }
}

/// A setting under 600 wide: its name with its value below it, or at its end where that is a switch.
#[compost]
fn page_row(modifier: Modifier, name: RenderSlot, value: RenderSlot) {
    let kind = PageRowKind::remember(true);
    layout(PageRow {
        switches: kind.switches.get(),
    })
    .modifier(modifier.fill_max_width())
    .child(move || {
        boxed().children_shared(name);
        provide_context(Some(kind), move || {
            row()
                .item_spacing(Dp(6.0))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children_shared(value);
        });
    });
}

#[derive(Clone, PartialEq)]
struct PageRow {
    switches: bool,
}

impl LayoutPolicy for PageRow {
    fn measure(&self, scope: &mut MeasureScope<'_>) -> Result<LayoutResult, MeasurementError> {
        let children = scope.children();
        let [name, value] = children[..] else {
            return Ok(LayoutResult::new(ComputedData::ZERO));
        };
        let across = scope.parent_constraint().width();
        let width = across.max.unwrap_or(across.min);
        let within = |most: Px| {
            Constraint::new(
                AxisConstraint::new(Px::ZERO, Some(most.max(Px::ZERO))),
                AxisConstraint::NONE,
            )
        };
        if self.switches {
            let end = value.measure(scope, &within(width))?.size();
            let room = within(width - end.width - Dp(16.0).to_px());
            let start = name.measure(scope, &room)?.size();
            let height = start.height.max(end.height).max(Dp(56.0).to_px());
            let middle = |high: Px| Px((height - high).0 / 2);
            let mut result = LayoutResult::new(ComputedData { width, height });
            result.place_child(name, PxPosition::new(Px::ZERO, middle(start.height)));
            result.place_child(
                value,
                PxPosition::new(width - end.width, middle(end.height)),
            );
            return Ok(result);
        }
        let above = name.measure(scope, &within(width))?.size();
        let below = value.measure(scope, &within(width))?.size();
        let from = above.height + Dp(6.0).to_px();
        let mut result = LayoutResult::new(ComputedData {
            width,
            height: from + below.height,
        });
        result.place_child(name, PxPosition::ZERO);
        result.place_child(value, PxPosition::new(Px::ZERO, from));
        Ok(result)
    }
}

/// # property_row
///
/// A name and its value on one line; by touch the name stands above.
///
/// It is a setting, compact in a dialog too, as Export's are. A field that a dialog itself asks for stands in a
/// [`dialog_row`](crate::dialog_row).
///
/// ## Parameters
///
/// - `name` — the name.
/// - `value` — what it holds, in the row after its name.
/// - `modifier` — layout around it.
/// - `changed` — what a value set here by hand would go back to, as it reads: it has a dot before its name and a button
///   back.
/// - `on_back` — goes back to it.
/// - `about` — explains it on a second line, on pages.
/// - `menu` — what a right press on the name offers.
/// - `label` — goes on the name, where a program hears that press itself.
/// - `tip` — explains the name in a tooltip.
/// - `wraps` — its values make the row taller, the name beside their first line.
/// - `on_page` — on a page of settings a name is as bright as other text and takes a second line where it is long; above its
///   value, as under 600 wide, a lone switch still stands at the end of its line.
/// - `back` — for a value that is another thing's until one is set here, as a target's of its project: whose it goes back
///   to, as "Back to the project's". The button is then round, and there is no dot.
#[compost]
pub fn property_row(
    #[prop(into)] name: String,
    value: RenderSlot,
    modifier: Option<Modifier>,
    #[prop(into)] changed: Option<String>,
    on_back: Option<Callback>,
    #[prop(into)] about: Option<String>,
    menu: Option<CallbackWith<(), Vec<MenuEntry>>>,
    label: Option<Modifier>,
    #[prop(into)] tip: Option<String>,
    wraps: Option<bool>,
    on_page: Option<bool>,
    #[prop(into)] back: Option<String>,
) {
    let back = back.unwrap_or_default();
    let label = label.unwrap_or_default();
    let tip = tip.unwrap_or_default();
    let wraps = wraps.unwrap_or(false);
    let on_page = on_page.unwrap_or(false);
    ditto_sized(DittoSizes::COMPACT, || {
        column()
            .modifier(modifier.unwrap_or_default().fill_max_width())
            .children(move || {
                let set = changed.is_some();
                let (called, label, tip) = (name.clone(), label.clone(), tip.clone());
                let named = move |place: Modifier| {
                    let (called, tip) = (called.clone(), tip.clone());
                    let place = place.then(label.clone());
                    let Some(menu) = menu else {
                        row_name(called, set)
                            .tip(tip)
                            .modifier(place)
                            .on_page(on_page);
                        return;
                    };
                    context_menu(
                        move || menu.call(()),
                        move || {
                            row_name(called.clone(), set)
                                .tip(tip.clone())
                                .on_page(on_page)
                        },
                    )
                    .modifier(place);
                };
                let (changed, back) = (changed.clone(), back.clone());
                let end = move || {
                    value.render();
                    if let Some(changed) = changed.clone() {
                        back_button(changed, back.clone()).on_back_optional(on_back);
                    }
                };
                let marked = if set {
                    let edge = if on_page {
                        PAGE_EDGE
                    } else {
                        Ditto::sizes().padding
                    };
                    changed_line(Modifier::new(), edge, wraps && !Ditto::touch())
                } else {
                    Modifier::new()
                };
                if on_page && (Ditto::touch() || narrow()) {
                    page_row(marked, move || named(Modifier::new()), end);
                } else if Ditto::touch() {
                    column().modifier(marked).children(move || {
                        let below = Padding::new(Dp::ZERO, Dp::ZERO, Dp::ZERO, Dp(4.0));
                        named(Modifier::new().padding(below));
                        row()
                            .modifier(standing(Modifier::new()))
                            .item_spacing(Dp(6.0))
                            .cross_axis_alignment(CrossAxisAlignment::Center)
                            .children(end.clone());
                    });
                } else {
                    let name = name.clone();
                    row()
                        .modifier(standing(marked))
                        .cross_axis_alignment(if wraps {
                            CrossAxisAlignment::Start
                        } else {
                            CrossAxisAlignment::Center
                        })
                        .children(move || {
                            let named = named.clone();
                            let place = if wraps {
                                Modifier::new()
                                    .height(Ditto::sizes().control)
                                    .wrap_content_height(Alignment::CenterStart, false)
                            } else {
                                Modifier::new()
                            };
                            name_cell(name.clone(), move || named(place.clone()));
                            let rest = Modifier::new().weight(1.0);
                            if on_page {
                                on_page_value(end.clone(), rest);
                                return;
                            }
                            row()
                                .modifier(rest)
                                .item_spacing(Dp(6.0))
                                .cross_axis_alignment(CrossAxisAlignment::Center)
                                .children(end.clone());
                        });
                }
                if let Some(about) = about.clone().filter(|about| !about.is_empty()) {
                    about_line(about);
                }
            });
    });
}

/// # switch_row
///
/// A name with its switch at the row's end; the whole row presses it.
///
/// ## Parameters
///
/// - `name` — the name.
/// - `on` — whether it is on, or that the things chosen disagree.
/// - `on_change` — takes what a press makes of it.
/// - `modifier` — layout around it.
/// - `enabled` — whether it can be pressed.
/// - `about` — explains it on a second line, on pages.
/// - `changed` — what a value set here by hand would go back to, as it reads.
/// - `on_back` — goes back to it.
/// - `value` — a value that can be switched off stands before its switch, in the same row.
/// - `tip` — help shown over the name.
/// - `back` — whose value it goes back to, as a [`property_row`]'s.
#[compost]
pub fn switch_row(
    #[prop(into)] name: String,
    #[prop(into)] on: crate::Marked,
    on_change: CallbackWith<bool>,
    modifier: Option<Modifier>,
    enabled: Option<bool>,
    #[prop(into)] about: Option<String>,
    #[prop(into)] changed: Option<String>,
    on_back: Option<Callback>,
    value: Option<RenderSlot>,
    #[prop(into)] tip: Option<String>,
    #[prop(into)] back: Option<String>,
) {
    let enabled = enabled.unwrap_or(true);
    let back = back.unwrap_or_default();
    ditto_sized(DittoSizes::COMPACT, || {
        column()
            .modifier(modifier.unwrap_or_default().fill_max_width())
            .children(move || {
                let marked = if changed.is_some() {
                    changed_line(Modifier::new(), Ditto::sizes().padding, false)
                } else {
                    Modifier::new()
                };
                let across = standing(marked);
                let pressed = if value.is_none() {
                    switchable(
                        across,
                        Pressable::new(rounded(Dp(8.0)))
                            .role(Role::Switch)
                            .enabled(enabled),
                        on == crate::Marked::On,
                        on_change,
                    )
                } else {
                    across
                };
                let (name, changed, tip) = (name.clone(), changed.clone(), tip.clone());
                let back = back.clone();
                row()
                    .modifier(pressed)
                    .item_spacing(Dp(6.0))
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .children(move || {
                        let set = changed.is_some();
                        let (called, tip) = (name.clone(), tip.clone());
                        if let Some(value) = value {
                            row()
                                .modifier(Modifier::new().weight(1.0))
                                .cross_axis_alignment(CrossAxisAlignment::Center)
                                .children(move || {
                                    let (said, tip) = (called.clone(), tip.clone());
                                    name_cell(called.clone(), move || {
                                        row_name(said.clone(), set).tip_optional(tip.clone());
                                    });
                                    row()
                                        .modifier(Modifier::new().weight(1.0))
                                        .item_spacing(Dp(6.0))
                                        .cross_axis_alignment(CrossAxisAlignment::Center)
                                        .children_shared(value);
                                });
                        } else {
                            boxed()
                                .modifier(Modifier::new().weight(1.0))
                                .children(move || {
                                    row_name(called.clone(), set).tip_optional(tip.clone());
                                });
                        }
                        if let Some(changed) = changed.clone() {
                            back_button(changed, back.clone()).on_back_optional(on_back);
                        }
                        // Dimmed once, by the row where the row is what is pressed.
                        switch(on, on_change, name.clone()).enabled(enabled || value.is_none());
                    });
                if let Some(about) = about.clone().filter(|about| !about.is_empty()) {
                    about_line(about);
                }
            });
    });
}

/// A row's name: cut where its column ends, with all of it in a tooltip then.
#[compost]
pub(crate) fn row_name(
    name: String,
    changed: bool,
    #[prop(into)] tip: Option<String>,
    modifier: Option<Modifier>,
    on_page: Option<bool>,
) {
    let on_page = on_page.unwrap_or(false);
    let cut = remember(|| false);
    let tip = match tip.unwrap_or_default() {
        tip if !cut.get() => tip,
        tip if tip.is_empty() => name.clone(),
        tip => format!("{name}: {tip}"),
    };
    tooltip(tip, move || {
        let style = if on_page && (Ditto::touch() || narrow()) {
            Ditto::types().page
        } else {
            Ditto::types().body
        };
        text(name.clone())
            .style(if changed { changed_name(style) } else { style })
            .color(if on_page || changed {
                Ditto::ink()
            } else {
                Ditto::quiet_ink()
            })
            .lines(if on_page { 2 } else { 1 })
            .on_layout(move |laid: TextLayoutResult| {
                cut.set_if_changed(laid.has_visual_overflow);
            });
    })
    .modifier(modifier.unwrap_or_default());
}

/// The name of a value that was changed.
pub(crate) fn changed_name(style: TextStyle) -> TextStyle {
    TextStyle {
        font_weight: MEDIUM,
        ..style
    }
}

/// How far left of the names of a page of settings the line of a changed one stands.
const PAGE_EDGE: Dp = Dp(12.0);

/// The line that marks a row whose value was changed, `edge` left of where the row begins: in a panel that is the panel's
/// own edge. It is centred on the row, or on its `first_line` where the name stands beside that. It takes no room, so that
/// all names begin at one place, and goes before whatever clips the row.
pub(crate) fn changed_line(under: Modifier, edge: Dp, first_line: bool) -> Modifier {
    let color = Ditto::colors().changed;
    let line = Ditto::sizes().control;
    under.draw_behind(move |scope: DrawScope| {
        let (wide, high) = (Dp(2.0).to_pixels_f32(), Dp(16.0).to_pixels_f32());
        let across = if first_line {
            line.to_pixels_f32().min(scope.height)
        } else {
            scope.height
        };
        let at = [-edge.to_pixels_f32(), (across - high) / 2.0];
        let round = Dp(1.0).to_pixels_f32();
        let mut path = CanvasPath::new();
        path.add_round_rect(at, [wide, high], [0.0, round, round, 0.0]);
        scope.draw_path(&path, color);
    })
}

/// The column a row's `name` stands in. The line at its end is dragged to make it wider; a double press there fits the
/// longest name.
#[compost]
pub(crate) fn name_cell(name: String, content: RenderSlot) {
    let Some(names) = LabelColumn::current() else {
        boxed()
            .modifier(
                Modifier::new()
                    .width(Ditto::sizes().label)
                    .padding(Padding::new(Dp::ZERO, Dp::ZERO, Dp(4.0), Dp::ZERO)),
            )
            .children_shared(content);
        return;
    };
    // As wide as it gets once its value is changed.
    let style = changed_name(Ditto::types().body);
    remember_with_key(name.clone(), || Listed::new(&names, &name));
    boxed()
        .modifier(Modifier::new().width(names.width()))
        .alignment(Alignment::CenterStart)
        .children(move || {
            boxed()
                .modifier(Modifier::new().padding(Padding::new(
                    Dp::ZERO,
                    Dp::ZERO,
                    Dp(6.0),
                    Dp::ZERO,
                )))
                .children_shared(content);
            let names = names.clone();
            if names.range.0 >= names.range.1 {
                return;
            }
            boxed()
                .modifier(Modifier::new().match_parent_size())
                .alignment(Alignment::CenterEnd)
                .children(move || {
                    let (fitted, dragged) = (names.clone(), names.clone());
                    let on_double_tap = CallbackWith::new(move |_| {
                        let measurer = TextMeasurer::default();
                        let widest = (fitted.names.borrow().values())
                            .map(|name| measurer.measure_style(name, style).metrics().size[0])
                            .max()
                            .unwrap_or(0);
                        fitted.drag(Dp::from_pixels_f32(widest as f32) + Dp(12.0));
                    });
                    spacer().modifier(
                        Modifier::new()
                            .width(Dp(6.0))
                            .fill_max_height()
                            .hover_cursor_icon(CursorIcon::EwResize)
                            .pointer_input_once(move |mut scope| async move {
                                let taps = TapHandlers {
                                    on_double_tap: Some(on_double_tap),
                                    ..TapHandlers::default()
                                };
                                detect_double_tap_gestures(&mut scope, taps).await;
                            })
                            .pointer_input_once(move |scope| {
                                let dragged = dragged.clone();
                                async move {
                                    let mut scope = scope;
                                    scope
                                        .await_each_gesture(move |mut scope| {
                                            let names = dragged.clone();
                                            async move {
                                                let (pass, left) = (
                                                    PointerEventPass::Main,
                                                    Some(PressKeyEventType::Left),
                                                );
                                                let Some(down) = scope
                                                    .await_first_down(
                                                        pass,
                                                        left,
                                                        DownRequirement::Any,
                                                    )
                                                    .await
                                                else {
                                                    return;
                                                };
                                                scope
                                                    .drag(&down, |change| {
                                                        let by = Dp::from_pixels_f32(
                                                            change.position_change.x,
                                                        );
                                                        names.drag(names.width() + by);
                                                        change.consume();
                                                    })
                                                    .await;
                                            }
                                        })
                                        .await
                                }
                            }),
                    );
                });
        });
}
