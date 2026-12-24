//! A panel's rows: a name and its value.

use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

use compost_components::{canvas::TextMeasurer, md3::text::TextLayoutResult};
use compost_foundation::pointer_gestures::{TapHandlers, detect_double_tap_gestures};
use compost_ui::{
    DownRequirement, PointerEventPass, PressKeyEventType, modifier::CursorModifierExt as _,
    provide_context, use_context, winit::window::CursorIcon,
};

use crate::{
    MenuEntry,
    frame::{changed_dot, field_button},
    kit::*,
    press::switchable,
    switch, tooltip,
};

/// How wide the names of a panel's rows stand, which dragging the line between a name and its value changes for all of
/// them. [`property_rows`] gives one to its rows.
#[derive(Clone)]
pub struct LabelColumn {
    width: State<Dp>,
    names: Rc<RefCell<BTreeMap<u64, String>>>,
}

impl PartialEq for LabelColumn {
    fn eq(&self, other: &Self) -> bool {
        self.width == other.width
    }
}

impl LabelColumn {
    /// Keeps a column for as long as what calls this stands, `standard` wide until it is dragged.
    pub fn remember(standard: Dp) -> Self {
        Self {
            width: remember_with_key(standard.0.to_bits(), || standard),
            names: remember(Rc::default).get(),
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
/// Rows one under another, 6 apart and 12 by touch, with their names in one column.
///
/// ## Parameters
///
/// - `content` — the rows.
/// - `modifier` — layout around them.
/// - `names` — the column their names stand in, its own unless given one.
#[compost]
pub fn property_rows(content: RenderSlot, modifier: Option<Modifier>, names: Option<LabelColumn>) {
    let own = LabelColumn::remember(Ditto::sizes().label);
    provide_context(names.unwrap_or(own), move || {
        column()
            .modifier(modifier.unwrap_or_default())
            .item_spacing(Ditto::sizes().gap)
            .children_shared(content);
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
        .color(Ditto::colors().on_surface_variant)
        .lines(6);
}

#[compost]
fn back_button(changed: String, on_back: Option<Callback>) {
    let name = format!("{}: {changed}", Ditto::words().back_to_default());
    field_button(DittoIcons::UNDO, name, move || {
        if let Some(on_back) = on_back {
            on_back.call();
        }
    });
}

/// # property_row
///
/// A name and its value on one line; by touch the name stands above.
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
#[compost]
pub fn property_row(
    #[prop(into)] name: String,
    value: RenderSlot,
    modifier: Option<Modifier>,
    #[prop(into)] changed: Option<String>,
    on_back: Option<Callback>,
    #[prop(into)] about: Option<String>,
    menu: Option<CallbackWith<(), Vec<MenuEntry>>>,
) {
    column()
        .modifier(modifier.unwrap_or_default().fill_max_width())
        .children(move || {
            let set = changed.is_some();
            let called = name.clone();
            let label = move |place: Modifier| {
                let called = called.clone();
                crate::context_menu(
                    move || menu.map_or_else(Vec::new, |menu| menu.call(())),
                    move || row_name(called.clone(), set),
                )
                .modifier(place);
            };
            let changed = changed.clone();
            let end = move || {
                value.render();
                if let Some(changed) = changed.clone() {
                    back_button(changed).on_back_optional(on_back);
                }
            };
            if Ditto::touch() {
                label(Modifier::new().padding(Padding::new(Dp::ZERO, Dp::ZERO, Dp::ZERO, Dp(4.0))));
                row()
                    .modifier(standing(Modifier::new()))
                    .item_spacing(Dp(6.0))
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .children(end);
            } else {
                let name = name.clone();
                row()
                    .modifier(standing(Modifier::new()))
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .children(move || {
                        let label = label.clone();
                        name_cell(name.clone(), move || label(Modifier::new()));
                        row()
                            .modifier(Modifier::new().weight(1.0))
                            .item_spacing(Dp(6.0))
                            .cross_axis_alignment(CrossAxisAlignment::Center)
                            .children(end.clone());
                    });
            }
            if let Some(about) = about.clone().filter(|about| !about.is_empty()) {
                about_line(about);
            }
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
) {
    let enabled = enabled.unwrap_or(true);
    column()
        .modifier(modifier.unwrap_or_default().fill_max_width())
        .children(move || {
            let across = standing(Modifier::new());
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
            let (name, changed) = (name.clone(), changed.clone());
            row()
                .modifier(pressed)
                .item_spacing(Dp(6.0))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    let (called, set) = (name.clone(), changed.is_some());
                    if let Some(value) = value {
                        row()
                            .modifier(Modifier::new().weight(1.0))
                            .cross_axis_alignment(CrossAxisAlignment::Center)
                            .children(move || {
                                let said = called.clone();
                                name_cell(called.clone(), move || row_name(said.clone(), set));
                                row()
                                    .modifier(Modifier::new().weight(1.0))
                                    .item_spacing(Dp(6.0))
                                    .cross_axis_alignment(CrossAxisAlignment::Center)
                                    .children_shared(value);
                            });
                    } else {
                        boxed()
                            .modifier(Modifier::new().weight(1.0))
                            .children(move || row_name(called.clone(), set));
                    }
                    if let Some(changed) = changed.clone() {
                        back_button(changed).on_back_optional(on_back);
                    }
                    // Dimmed once, by the row where the row is what is pressed.
                    switch(on, on_change, name.clone()).enabled(enabled || value.is_none());
                });
            if let Some(about) = about.clone().filter(|about| !about.is_empty()) {
                about_line(about);
            }
        });
}

/// A row's name: cut where its column ends, with all of it in a tooltip then.
#[compost]
pub(crate) fn row_name(name: String, changed: bool) {
    let cut = remember(|| false);
    let tip = if cut.get() {
        name.clone()
    } else {
        String::new()
    };
    tooltip(tip, move || {
        let name = name.clone();
        row()
            .item_spacing(Dp(6.0))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .children(move || {
                if changed {
                    changed_dot();
                }
                text(name.clone())
                    .color(Ditto::colors().on_surface_variant)
                    .on_layout(move |laid: TextLayoutResult| {
                        cut.set_if_changed(laid.has_visual_overflow);
                    });
            });
    });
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
    let style = Ditto::types().body;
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
                        fitted.set_width(Dp::from_pixels_f32(widest as f32) + Dp(12.0));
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
                                                        let width = names.width() + by;
                                                        names.set_width(Dp(width
                                                            .0
                                                            .clamp(48.0, 280.0)));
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
