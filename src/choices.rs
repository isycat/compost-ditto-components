//! One or some of a few, side by side.

use compost_ui::{
    AxisConstraint, ComputedData, Constraint, LayoutPolicy, LayoutResult, MeasurementError, Px,
    PxPosition,
    layout::{MeasureScope, layout},
    modifier::FocusModifierExt as _,
};

use crate::{
    floating_content,
    kit::*,
    lit_word::{line_under, lit_word},
    press::{choosable, switchable},
    tooltip,
};

/// One of a few to choose from.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice<T> {
    /// What stands for it.
    pub value: T,
    /// Its name.
    pub name: String,
    /// A picture beside its name.
    pub icon: Option<Symbol>,
    /// Shows the picture alone, the name then its tooltip.
    pub icon_only: bool,
    /// A colour that says something of its own, as an axis's or what an operation does; else the row's.
    pub color: Option<Color>,
    /// Whether it can be chosen now.
    pub enabled: bool,
    /// What choosing it does, in a tooltip.
    pub tip: String,
}

impl<T> Choice<T> {
    /// `value`, called `name`.
    pub fn new(value: T, name: impl Into<String>) -> Self {
        Self {
            value,
            name: name.into(),
            icon: None,
            icon_only: false,
            color: None,
            enabled: true,
            tip: String::new(),
        }
    }

    /// What choosing it does, in a tooltip.
    pub fn tip(mut self, tip: impl Into<String>) -> Self {
        self.tip = tip.into();
        self
    }

    /// A picture beside its name.
    pub fn icon(mut self, icon: Symbol) -> Self {
        self.icon = Some(icon);
        self
    }

    /// A picture in place of its name, which is then its tooltip.
    pub fn icon_only(mut self, icon: Symbol) -> Self {
        self.icon = Some(icon);
        self.icon_only = true;
        self
    }

    /// A colour that says something of its own.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Whether it can be chosen now.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

/// # segmented_choice
///
/// Two to six choices side by side with one chosen, for compact views: the narrow panels of dense rows beside or over
/// the work. One track with a line round it.
///
/// Settings pages and dialogs take a [`button_group`] instead, and how a document is shown a [`view_switch`].
///
/// ## Parameters
///
/// - `choices` — what there is to choose from.
/// - `chosen` — the one that is.
/// - `on_choose` — told the one it becomes.
/// - `modifier` — layout around it.
/// - `fill` — shares out the width it is given by the length of the names.
#[compost]
pub fn segmented_choice<T: Clone + PartialEq + 'static>(
    choices: Vec<Choice<T>>,
    chosen: T,
    on_choose: CallbackWith<T>,
    modifier: Option<Modifier>,
    fill: Option<bool>,
) {
    let fill = fill.unwrap_or(false);
    let moved = arrows_move(
        modifier.unwrap_or_default().semantics(SemanticsArgs {
            role: Some(Role::RadioGroup),
            ..SemanticsArgs::default()
        }),
        choices.clone(),
        chosen.clone(),
        on_choose,
    );
    choice_track(moved, fill, move || {
        for (at, choice) in choices.iter().enumerate() {
            let on = choice.value == chosen;
            let value = choice.value.clone();
            let look = segment(choice, on).role(Role::RadioButton);
            key(at, || {
                let pressed = choosable(Modifier::new(), look, on, move || {
                    on_choose.call(value.clone())
                });
                choice_face(Named::of(choice), on, sized(pressed, fill));
            });
        }
    });
}

/// # segmented_toggles
///
/// [`segmented_choice`] where each is on or off by itself, as symmetry planes are.
///
/// ## Parameters
///
/// - `choices` — what can be on.
/// - `on` — those that are.
/// - `on_change` — told those that are then.
/// - `modifier` — layout around it.
/// - `fill` — shares out the width it is given by the length of the names.
#[compost]
pub fn segmented_toggles<T: Clone + PartialEq + 'static>(
    choices: Vec<Choice<T>>,
    on: Vec<T>,
    on_change: CallbackWith<Vec<T>>,
    modifier: Option<Modifier>,
    fill: Option<bool>,
) {
    let fill = fill.unwrap_or(false);
    choice_track(modifier.unwrap_or_default(), fill, move || {
        for (at, choice) in choices.iter().enumerate() {
            let lit = on.contains(&choice.value);
            let (value, were) = (choice.value.clone(), on.clone());
            let look = segment(choice, lit).role(Role::CheckBox);
            key(at, || {
                let pressed = switchable(Modifier::new(), look, lit, move |now: bool| {
                    let mut on = were.clone();
                    on.retain(|on| *on != value);
                    if now {
                        on.push(value.clone());
                    }
                    on_change.call(on);
                });
                choice_face(Named::of(choice), lit, sized(pressed, fill));
            });
        }
    });
}

const TRACK: Shape = rounded(Dp(8.0));

fn segment<T>(choice: &Choice<T>, on: bool) -> Pressable {
    Pressable::new(TRACK).enabled(choice.enabled).ground(if on {
        Ditto::colors().secondary_container
    } else {
        Color::TRANSPARENT
    })
}

/// A choice's height and the room at its sides.
fn sized(pressed: Modifier, fill: bool) -> Modifier {
    let side = if fill {
        6.0
    } else if Ditto::touch() {
        18.0
    } else {
        10.0
    };
    pressed
        .height(Ditto::sizes().control)
        .padding_symmetric(Dp(side), Dp::ZERO)
}

#[compost]
fn choice_track(modifier: Modifier, fill: bool, content: RenderSlot) {
    let colors = Ditto::colors();
    let drawn = modifier
        .padding_symmetric(Dp(1.0), Dp::ZERO)
        .outside_line(TRACK, Dp(1.0), colors.outline_variant)
        .background_with_shape(colors.surface_container, TRACK);
    layout(Shared {
        fill,
        gap: Dp::ZERO,
    })
    .modifier(drawn)
    .child(content);
}

/// What a choice shows, whatever it stands for.
#[derive(Clone, PartialEq)]
struct Named {
    name: String,
    icon: Option<Symbol>,
    icon_only: bool,
    color: Option<Color>,
    tip: String,
}

impl Named {
    fn of<T>(choice: &Choice<T>) -> Self {
        Self {
            name: choice.name.clone(),
            icon: choice.icon,
            icon_only: choice.icon_only,
            color: choice.color,
            tip: choice.tip.clone(),
        }
    }

    /// Its tooltip: its own, or its name where that is not written.
    fn tip(&self) -> String {
        if !self.tip.is_empty() {
            self.tip.clone()
        } else if self.icon_only {
            self.name.clone()
        } else {
            String::new()
        }
    }
}

#[compost]
fn choice_face(choice: Named, on: bool, modifier: Modifier) {
    let quiet = if on {
        Ditto::colors().on_secondary_container
    } else {
        Ditto::colors().on_surface_variant
    };
    // Beside an icon the colour is the icon's alone, and the word stays plain.
    let ink = match choice.color {
        None => quiet,
        Some(color) if choice.icon.is_none() => color,
        Some(_) if on => quiet,
        Some(_) => Ditto::colors().on_surface,
    };
    let icon_ink = choice.color.unwrap_or(quiet);
    tooltip(choice.tip(), move || {
        let choice = choice.clone();
        // The names keep together in the middle of what width there is.
        row()
            .modifier(modifier.clone())
            .main_axis_alignment(MainAxisAlignment::Center)
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .item_spacing(Dp(6.0))
            .children(move || {
                if let Some(symbol) = choice.icon {
                    icon(symbol)
                        .label_optional(choice.icon_only.then(|| choice.name.clone()))
                        .size(Ditto::control_icon())
                        .tint(icon_ink);
                }
                if !choice.icon_only {
                    text(choice.name.clone())
                        .style(Ditto::control_label())
                        .color(ink);
                }
            });
    });
}

/// # button_group
///
/// Two to six choices as buttons side by side with one chosen, for settings pages and dialogs, and wherever such
/// buttons stand already. Compact views take a [`segmented_choice`].
///
/// ## Parameters
///
/// - `choices` — what there is to choose from.
/// - `chosen` — the one that is.
/// - `on_choose` — told the one it becomes.
/// - `modifier` — layout around it.
/// - `fill` — shares out the width it is given by the length of the names.
#[compost]
pub fn button_group<T: Clone + PartialEq + 'static>(
    choices: Vec<Choice<T>>,
    chosen: T,
    on_choose: CallbackWith<T>,
    modifier: Option<Modifier>,
    fill: Option<bool>,
) {
    let fill = fill.unwrap_or(false);
    let round = Dp(16.0_f64.min(Ditto::sizes().control.0 / 2.0));
    let moved = arrows_move(
        modifier.unwrap_or_default().semantics(SemanticsArgs {
            role: Some(Role::RadioGroup),
            ..SemanticsArgs::default()
        }),
        choices.clone(),
        chosen.clone(),
        on_choose,
    );
    layout(Shared { fill, gap: Dp(2.0) })
        .modifier(moved)
        .child(move || {
            for (at, choice) in choices.iter().enumerate() {
                let on = choice.value == chosen;
                let start = if on || at == 0 { round } else { Dp(4.0) };
                let end = if on || at + 1 == choices.len() {
                    round
                } else {
                    Dp(4.0)
                };
                let look = Pressable::new(corners([start, end, end, start]))
                    .role(Role::RadioButton)
                    .enabled(choice.enabled)
                    .ground(if on {
                        Ditto::colors().secondary_container
                    } else {
                        Ditto::unchosen()
                    });
                let value = choice.value.clone();
                key(at, || {
                    let pressed = choosable(Modifier::new(), look, on, move || {
                        on_choose.call(value.clone())
                    });
                    choice_face(Named::of(choice), on, sized(pressed, fill));
                });
            }
        });
}

/// # choice_tiles
///
/// What to make or how to cut, each of the choices known by its shape: tiles with a large icon over the name, `across`
/// in a line, of which one is chosen. For the head of a tool's panel; where words say as much it is a
/// [`segmented_choice`].
///
/// ## Parameters
///
/// - `choices` — what there is to choose from.
/// - `chosen` — the one that is.
/// - `on_choose` — told the one it becomes.
/// - `modifier` — layout around it.
/// - `across` — how many stand in a line.
#[compost]
pub fn choice_tiles<T: Clone + PartialEq + 'static>(
    choices: Vec<Choice<T>>,
    chosen: T,
    on_choose: CallbackWith<T>,
    modifier: Option<Modifier>,
    across: Option<usize>,
) {
    let across = across.unwrap_or(3);
    let moved = arrows_move_across(
        modifier
            .unwrap_or_default()
            .fill_max_width()
            .semantics(SemanticsArgs {
                role: Some(Role::RadioGroup),
                ..SemanticsArgs::default()
            }),
        choices.clone(),
        chosen.clone(),
        on_choose,
        across,
    );
    column()
        .modifier(moved)
        .item_spacing(Dp(6.0))
        .children(move || {
            for (at, line) in choices.chunks(across).enumerate() {
                let (line, chosen) = (line.to_vec(), chosen.clone());
                key(at, || {
                    row().item_spacing(Dp(6.0)).children(move || {
                        for (at, choice) in line.iter().enumerate() {
                            let on = choice.value == chosen;
                            let value = choice.value.clone();
                            let look = Pressable::new(TILE)
                                .role(Role::RadioButton)
                                .enabled(choice.enabled)
                                .ground(if on {
                                    Ditto::colors().primary_container
                                } else {
                                    Ditto::colors().well
                                });
                            key(at, || {
                                let pressed = choosable(
                                    Modifier::new().fill_max_width().height(Dp(64.0)),
                                    look,
                                    on,
                                    move || on_choose.call(value.clone()),
                                );
                                choice_tile(Named::of(choice), on, pressed);
                            });
                        }
                        for _ in line.len()..across {
                            spacer().modifier(Modifier::new().weight(1.0));
                        }
                    });
                });
            }
        });
}

const TILE: Shape = rounded(Dp(10.0));

#[compost]
fn choice_tile(choice: Named, on: bool, modifier: Modifier) {
    let ink = if on {
        Ditto::colors().accent_text
    } else {
        Ditto::colors().on_surface_variant
    };
    let style = TextStyle {
        font_weight: crate::theme::MEDIUM,
        ..Ditto::types().small
    };
    tooltip(choice.tip(), move || {
        let choice = choice.clone();
        column()
            .modifier(
                modifier
                    .clone()
                    .padding(Padding::new(Dp::ZERO, Dp(8.0), Dp::ZERO, Dp(6.0))),
            )
            .main_axis_alignment(MainAxisAlignment::SpaceBetween)
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .children(move || {
                if let Some(symbol) = choice.icon {
                    icon(symbol)
                        .label_optional(choice.icon_only.then(|| choice.name.clone()))
                        .size(Dp(24.0))
                        .tint(choice.color.unwrap_or(ink));
                }
                if !choice.icon_only {
                    text(choice.name.clone()).style(style).color(ink);
                }
            });
    })
    .modifier(Modifier::new().weight(1.0));
}

/// Left and Right move the choice and apply it at once.
fn arrows_move<T: Clone + PartialEq + 'static>(
    under: Modifier,
    choices: Vec<Choice<T>>,
    chosen: T,
    on_choose: CallbackWith<T>,
) -> Modifier {
    arrows_move_across(under, choices, chosen, on_choose, 0)
}

/// Left and Right move the choice and apply it at once, and Up and Down where there are lines of them, `across` in each.
fn arrows_move_across<T: Clone + PartialEq + 'static>(
    under: Modifier,
    choices: Vec<Choice<T>>,
    chosen: T,
    on_choose: CallbackWith<T>,
    across: usize,
) -> Modifier {
    under.on_key_event(move |event| {
        let by = match event.named() {
            Some(NamedKey::ArrowLeft) => -1,
            Some(NamedKey::ArrowRight) => 1,
            Some(NamedKey::ArrowUp) if across > 0 => -(across as isize),
            Some(NamedKey::ArrowDown) if across > 0 => across as isize,
            _ => return false,
        };
        if event.is_key_down() {
            let from = choices.iter().position(|choice| choice.value == chosen);
            let mut at = from.map_or(-1, |at| at as isize) + by;
            while let Some(choice) = usize::try_from(at).ok().and_then(|at| choices.get(at)) {
                if choice.enabled {
                    on_choose.call(choice.value.clone());
                    break;
                }
                at += by;
            }
        }
        true
    })
}

/// Parts in a row `gap` apart: each as wide as it asks, or, where they `fill` a width, sharing what is left alike.
#[derive(Clone, PartialEq)]
struct Shared {
    fill: bool,
    gap: Dp,
}

impl Shared {
    fn widths(&self, asked: &[i32], room: Option<i32>) -> Vec<i32> {
        let total: i32 = asked.iter().sum();
        let count = asked.len() as i32;
        match room {
            Some(room) if count > 0 && total > room => asked
                .iter()
                // Too narrow for the names: each gives way by its own share.
                .map(|&wide| (i64::from(wide) * i64::from(room) / i64::from(total)) as i32)
                .collect(),
            Some(room) if count > 0 && self.fill => {
                let spare = room - total;
                asked
                    .iter()
                    .zip(0..)
                    .map(|(wide, at)| wide + spare / count + i32::from(at < spare % count))
                    .collect()
            }
            _ => asked.to_vec(),
        }
    }
}

impl LayoutPolicy for Shared {
    fn measure(&self, scope: &mut MeasureScope<'_>) -> Result<LayoutResult, MeasurementError> {
        let parent = scope.parent_constraint();
        let (width, height) = (parent.width(), parent.height());
        let between = self.gap.to_px().0;
        let children = scope.children();
        let mut asked = Vec::with_capacity(children.len());
        for child in &children {
            asked.push(child.max_intrinsic_width(scope, None)?.0);
        }
        let gaps = between * (children.len() as i32 - 1).max(0);
        let widths = self.widths(&asked, width.max.map(|most| most.0 - gaps));
        let mut sizes = Vec::with_capacity(children.len());
        for (child, wide) in children.iter().zip(&widths) {
            let wide = Px((*wide).max(0));
            let across = Constraint::new(AxisConstraint::exact(wide), AxisConstraint::NONE);
            sizes.push(child.measure(scope, &across)?.size());
        }
        let tallest = sizes
            .iter()
            .map(|size| size.height)
            .max()
            .unwrap_or(Px::ZERO);
        let mut result = LayoutResult::new(ComputedData {
            width: Px(widths.iter().sum::<i32>() + gaps).max(width.min),
            height: height.min.max(tallest),
        });
        let mut x = 0;
        for (child, size) in children.iter().zip(&sizes) {
            result.place_child(*child, PxPosition::new(Px(x), Px::ZERO));
            x += size.width.0 + between;
        }
        Ok(result)
    }
}

/// # view_switch
///
/// Changes how one document is shown (Live, Source, Split, Preview; Design, Code), floating at the top right of its
/// pane. What the whole program does is changed by a [`mode_selector`](crate::mode_selector).
///
/// ## Parameters
///
/// - `views` — the ways of showing it.
/// - `shown` — the one it is shown in.
/// - `on_show` — told the one it becomes.
/// - `modifier` — layout around it.
#[compost]
pub fn view_switch<T: Clone + PartialEq + 'static>(
    views: Vec<Choice<T>>,
    shown: T,
    on_show: CallbackWith<T>,
    modifier: Option<Modifier>,
) {
    let height = Dp(if Ditto::touch() { 48.0 } else { 34.0 });
    let source = remember(InteractionState::new);
    let focus = remember(FocusRequester::new).get();
    let reached = source.with(InteractionState::is_hovered) || focus.is_focus_visible_within();
    // At rest it lets what it floats over show through.
    let strength = animate_float_as_state(
        if reached || Ditto::touch() { 1.0 } else { 0.5 },
        AnimationSpec::tween(Ditto::motion().fast()),
    )
    .value();
    let bar = modifier
        .unwrap_or_default()
        .alpha(strength)
        .hoverable(source, true)
        .focus_requester(focus)
        .focus_group(None)
        .floating(Floating::Bar)
        .height(height)
        .padding_symmetric(Dp(6.0), Dp::ZERO);
    tab_row(views, shown, on_show, bar, true, Vec::new());
}

/// Space between a tab's hit area and its name, for aligning the row to page content.
pub const VIEW_TAB_INSET: Dp = Dp(10.0);

/// Tabs in the page itself, without a floating background, outline or shadow.
/// The first name begins [VIEW_TAB_INSET] inside the first tab's hit area.
/// Optional `counts` pair a view's value with a neutral badge. Use the
/// choice's tip to explain what the count measures to assistive technology.
#[compost]
pub fn view_tabs<T: Clone + PartialEq + 'static>(
    views: Vec<Choice<T>>,
    shown: T,
    on_show: CallbackWith<T>,
    modifier: Option<Modifier>,
    counts: Option<Vec<(T, usize)>>,
) {
    let bar = modifier.unwrap_or_default().height(Dp(34.0));
    tab_row(
        views,
        shown,
        on_show,
        bar,
        false,
        counts.unwrap_or_default(),
    );
}

fn tab_row<T: Clone + PartialEq + 'static>(
    views: Vec<Choice<T>>,
    shown: T,
    on_show: CallbackWith<T>,
    bar: Modifier,
    floating: bool,
    counts: Vec<(T, usize)>,
) {
    let bar = bar.semantics(SemanticsArgs {
        role: Some(Role::TabList),
        ..SemanticsArgs::default()
    });
    row()
        .modifier(arrows_move(bar, views.clone(), shown.clone(), on_show))
        .item_spacing(if floating { Dp(2.0) } else { Dp::ZERO })
        .children(move || {
            let (views, shown, counts) = (views.clone(), shown.clone(), counts.clone());
            let labels = move || {
                for (at, view) in views.iter().enumerate() {
                    let value = view.value.clone();
                    let on = view.value == shown;
                    let count = counts.iter().find(|(v, _)| v == &value).map(|p| p.1);
                    key(at, || {
                        let pressed = choosable(
                            Modifier::new().fill_max_height(),
                            Pressable::new(rounded(Dp::ZERO))
                                .role(Role::Tab)
                                .enabled(view.enabled),
                            on,
                            move || on_show.call(value.clone()),
                        );
                        let name = view.name.clone();
                        let pressed = if let Some(number) = count {
                            pressed.semantics(SemanticsArgs {
                                state_description: Some(if view.tip.is_empty() {
                                    number.to_string()
                                } else {
                                    view.tip.clone()
                                }),
                                ..SemanticsArgs::labelled(name.clone())
                            })
                        } else {
                            pressed
                        };
                        tooltip(view.tip.clone(), move || {
                            let name = name.clone();
                            boxed()
                                .modifier(
                                    pressed
                                        .clone()
                                        .padding_symmetric(VIEW_TAB_INSET, Dp::ZERO)
                                        .max_intrinsic_width(),
                                )
                                .alignment(Alignment::Center)
                                .children(move || {
                                    if let Some(number) = count {
                                        let name = name.clone();
                                        row()
                                            .item_spacing(Dp(6.0))
                                            .cross_axis_alignment(CrossAxisAlignment::Center)
                                            .children(move || {
                                                lit_word(name.clone(), on);
                                                crate::count_badge(number).asks(false);
                                            });
                                    } else {
                                        lit_word(name.clone(), on);
                                    }
                                    if on {
                                        spacer().modifier(line_under(
                                            Modifier::new().align(Alignment::BottomCenter),
                                            Ditto::colors().primary,
                                            Dp(2.0),
                                        ));
                                    }
                                });
                        });
                    });
                }
            };
            if floating {
                floating_content(labels);
            } else {
                labels();
            }
        });
}
