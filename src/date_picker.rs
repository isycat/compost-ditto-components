//! Picking days.

use compost_components::{canvas::DrawScope, flow_row::flow_row, modifier::ModifierExt as _};

use crate::{
    Along, ButtonKind, Day, IconSize, MenuEntry, MenuItem, Refusal, Shared, Side, button, chip,
    field, floating_content, icon_button, kit::*, layers::layer, menu, place::Beside,
    theme::SEMI_BOLD,
};

/// The days from the first to the last, both of them in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Days {
    /// The first.
    pub from: Day,
    /// The last.
    pub to: Day,
}

/// A range a program often wants, as a chip: “30d”, “This month”.
#[derive(Clone, Debug, PartialEq)]
pub struct DaysShortcut {
    /// What the chip says.
    pub name: String,
    /// The range.
    pub days: Days,
}

/// # date_field
///
/// A field for a day, with a [`date_picker`] under it. Its text may be typed too, as year, month and day.
///
/// ## Parameters
///
/// - `value` — the day, or [`Shared::Mixed`] for none.
/// - `on_set` — takes the new one, or none where it was cleared.
/// - `name` — what a screen reader calls it.
/// - `today` — the day it is.
/// - `modifier` — layout around it.
/// - `optional` — whether it can be cleared.
/// - `enabled` — whether it can be set.
/// - `placeholder` — what shows where there is none.
/// - `say` — writes a day as the program does elsewhere.
#[compost]
pub fn date_field(
    #[prop(into)] value: Shared<Day>,
    on_set: CallbackWith<Option<Day>>,
    #[prop(into)] name: String,
    today: Day,
    modifier: Option<Modifier>,
    optional: Option<bool>,
    enabled: Option<bool>,
    #[prop(into)] placeholder: Option<String>,
    say: Option<CallbackWith<Day, String>>,
) {
    let value = value.same();
    let optional = optional.unwrap_or(false);
    let enabled = enabled.unwrap_or(true);
    let open = remember(|| false);
    let typed = remember(|| None::<Day>);
    let written = value.map(|day| say.map_or_else(|| day.to_string(), |say| say.call(day)));
    let shown = written.clone().unwrap_or_default();
    let placeholder = placeholder.unwrap_or_default();
    boxed()
        .modifier(modifier.unwrap_or_default())
        .children(move || {
            let (kept, checked, opens) = (written.clone(), written.clone(), name.clone());
            field(
                shown.clone(),
                move |text: String| {
                    if text.trim().is_empty() && optional {
                        on_set.call(None);
                    } else if kept.as_ref() != Some(&text)
                        && let Some(day) = Day::read(&text)
                    {
                        on_set.call(Some(day));
                    }
                },
                name.clone(),
            )
            .modifier(Modifier::new().fill_max_width())
            .placeholder(placeholder.clone())
            .enabled(enabled)
            .check(move |text: String| -> Option<Refusal> {
                let stands = text.trim().is_empty() && optional
                    || checked.as_ref() == Some(&text)
                    || Day::read(&text).is_some();
                (!stands).then(|| Refusal::unfinished(Ditto::words().not_a_date()))
            })
            .on_draft(move |draft: Option<String>| {
                typed.set(draft.and_then(|draft| Day::read(&draft)));
            })
            .trail(move || {
                icon_button(DittoIcons::CALENDAR_TODAY, opens.clone(), move || {
                    open.set(!open.get());
                })
                .menu_open(open.get())
                .size(IconSize::Small)
                .enabled(enabled);
            });
            if open.get() {
                layer(
                    Beside::new(Side::Below, Along::Start, Dp(4.0).into()),
                    move || {
                        let from = typed.get().or(value);
                        date_picker(
                            from.map_or(Shared::Mixed, Shared::Same),
                            today,
                            move |day| {
                                open.set(false);
                                on_set.call(day);
                            },
                            move || open.set(false),
                        )
                        .optional(optional);
                    },
                )
                .on_close(move || open.set(false))
                .focusable(true);
            }
        });
}

/// # date_picker
///
/// One day, picked from its month and kept by OK: what [`date_field`] opens.
///
/// ## Parameters
///
/// - `picked` — the day that stands, or [`Shared::Mixed`] for none.
/// - `today` — the day it is.
/// - `on_pick` — takes the day kept, or none where it was cleared.
/// - `on_cancel` — closes it with nothing done.
/// - `modifier` — layout around it.
/// - `optional` — whether the date may be empty, and can be cleared.
#[compost]
pub fn date_picker(
    #[prop(into)] picked: Shared<Day>,
    today: Day,
    on_pick: CallbackWith<Option<Day>>,
    on_cancel: Callback,
    modifier: Option<Modifier>,
    optional: Option<bool>,
) {
    let picked = picked.same();
    let now = remember_with_key(picked, || picked);
    let keep = Callback::new(move || {
        if let Some(day) = now.get() {
            on_pick.call(Some(day));
        }
    });
    let shown = now.get().map(|day| Days { from: day, to: day });
    calendar(
        today,
        move |day| now.set(Some(day)),
        move || on_cancel.call(),
        move || keep.call(),
        move || {
            if optional.unwrap_or(false) {
                button(Ditto::words().clear(), move || on_pick.call(None)).kind(ButtonKind::Text);
            }
            answers(Ditto::words().ok(), now.get().is_some(), keep, on_cancel);
        },
    )
    .modifier(modifier.unwrap_or_default())
    .shown_optional(shown)
    .jumps_to_optional(now.get());
}

#[compost]
fn answers(#[prop(into)] keeps: String, enabled: bool, keep: Callback, on_cancel: Callback) {
    spacer().modifier(Modifier::new().weight(1.0));
    button(Ditto::words().cancel(), move || on_cancel.call()).kind(ButtonKind::Text);
    button(keeps, move || keep.call())
        .kind(ButtonKind::Text)
        .enabled(enabled);
}

/// # date_range_picker
///
/// A first and a last day, or one of the program's own shortcuts.
///
/// ## Parameters
///
/// - `picked` — the range that stands, or [`Shared::Mixed`] for none.
/// - `today` — the day it is.
/// - `on_pick` — takes the range kept.
/// - `on_cancel` — closes it with nothing done.
/// - `modifier` — layout around it.
/// - `shortcuts` — ranges a program often wants, as chips.
#[compost]
pub fn date_range_picker(
    #[prop(into)] picked: Shared<Days>,
    today: Day,
    on_pick: CallbackWith<Days>,
    on_cancel: Callback,
    modifier: Option<Modifier>,
    shortcuts: Option<Vec<DaysShortcut>>,
) {
    let picked = picked.same();
    let from = remember_with_key(("from", picked), || picked.map(|days| days.from));
    let to = remember_with_key(("to", picked), || picked.map(|days| days.to));
    let under = remember(|| None::<Day>);
    let shown = from.get().map(|first| {
        let end = to.get().or(under.get()).unwrap_or(first);
        Days {
            from: first.min(end),
            to: first.max(end),
        }
    });
    let whole = to.get().is_some();
    let keep = Callback::new(move || {
        if let Some(shown) = shown.filter(|_| whole) {
            on_pick.call(shown);
        }
    });
    let shortcuts = shortcuts.unwrap_or_default();
    let chips = (!shortcuts.is_empty()).then(|| {
        RenderSlot::new(move || {
            for ready in &shortcuts {
                let days = ready.days;
                key(ready.name.clone(), || {
                    chip(
                        ready.name.clone(),
                        whole && shown == Some(days),
                        move |_| {
                            from.set(Some(days.from));
                            to.set(Some(days.to));
                        },
                    );
                });
            }
        })
    });
    calendar(
        today,
        move |day: Day| match from.get().filter(|_| to.get().is_none()) {
            None => {
                from.set(Some(day));
                to.set(None);
                under.set(Some(day));
            }
            Some(first) => {
                from.set(Some(first.min(day)));
                to.set(Some(first.max(day)));
            }
        },
        move || on_cancel.call(),
        move || keep.call(),
        move || {
            answers(Ditto::words().apply(), whole, keep, on_cancel);
        },
    )
    .modifier(modifier.unwrap_or_default())
    .shown_optional(shown)
    .on_point(move |day| {
        under.set_if_changed(Some(day));
    })
    .jumps_to_optional(picked.map(|days| days.to))
    .chips_optional(chips);
}

const CELL: f64 = 48.0;

#[compost]
fn calendar(
    today: Day,
    on_day: CallbackWith<Day>,
    on_cancel: Callback,
    on_keep: Callback,
    foot: RenderSlot,
    modifier: Option<Modifier>,
    shown: Option<Days>,
    on_point: Option<CallbackWith<Day>>,
    jumps_to: Option<Day>,
    chips: Option<RenderSlot>,
) {
    let month = remember(|| jumps_to.unwrap_or(today).first());
    launch(jumps_to, async move {
        if let Some(jumps_to) = jumps_to {
            month.set_if_changed(jumps_to.first());
        }
    });
    let stands = modifier.unwrap_or_default().floating(Floating::Menu);
    let keyed = stands.on_key_event(move |event| {
        if !event.is_key_down() {
            return false;
        }
        match event.named() {
            Some(NamedKey::Escape) => on_cancel.call(),
            Some(NamedKey::PageUp) => month.set(month.get().plus_months(-1)),
            Some(NamedKey::PageDown) => month.set(month.get().plus_months(1)),
            Some(NamedKey::Enter) => on_keep.call(),
            _ => return false,
        }
        true
    });
    boxed().modifier(keyed).children(move || {
        floating_content(move || {
            column()
                .modifier(
                    Modifier::new()
                        .width(Dp(CELL * 7.0 + 24.0))
                        .padding_symmetric(Dp(12.0), Dp(4.0)),
                )
                .children(move || {
                    month_line(month);
                    weekday_line();
                    let now = month.get();
                    let first = now.plus_days(-i64::from(now.weekday()));
                    let days = now.weekday() + Day::length_of(now.year(), now.month());
                    for week in 0..days.div_ceil(7) {
                        key(week, || {
                            row().children(move || {
                                for at in 0..7 {
                                    let day = first.plus_days(i64::from(week * 7 + at));
                                    key(at, || {
                                        day_cell(day, now, today, on_day)
                                            .shown_optional(shown)
                                            .on_point_optional(on_point);
                                    });
                                }
                            });
                        });
                    }
                    if let Some(chips) = chips {
                        flow_row()
                            .modifier(Modifier::new().padding_symmetric(Dp::ZERO, Dp(8.0)))
                            .item_spacing(Dp(8.0))
                            .line_spacing(Dp(8.0))
                            .children_shared(chips);
                    }
                    row()
                        .modifier(
                            Modifier::new()
                                .fill_max_width()
                                .padding_symmetric(Dp::ZERO, Dp(4.0)),
                        )
                        .item_spacing(Dp(8.0))
                        .cross_axis_alignment(CrossAxisAlignment::Center)
                        .children_shared(foot);
                });
        });
    });
}

#[compost]
fn weekday_line() {
    row().children(|| {
        for (at, name) in Ditto::words().weekdays().into_iter().enumerate() {
            key(at, || {
                boxed()
                    .modifier(Modifier::new().size(Dp(CELL), Dp(40.0)))
                    .alignment(Alignment::Center)
                    .children(move || {
                        text(name.clone());
                    });
            });
        }
    });
}

#[compost]
fn month_line(month: State<Day>) {
    let words = Ditto::words();
    let now = month.get();
    row()
        .modifier(
            Modifier::new()
                .fill_max_width()
                .padding_symmetric(Dp::ZERO, Dp(2.0)),
        )
        .main_axis_alignment(MainAxisAlignment::SpaceBetween)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            let goes = move |to: Option<Day>| {
                if let Some(to) = to {
                    month.set(to);
                }
            };
            let names = words.months();
            turner(
                names[now.month() as usize - 1].clone(),
                words.previous_month(),
                words.next_month(),
                move |by| month.set(month.get().plus_months(by)),
                move || -> Vec<MenuEntry> {
                    (names.iter().zip(1..))
                        .map(|(name, at)| {
                            MenuItem::new(name.clone(), move || {
                                goes(Day::new(month.get().year(), at, 1));
                            })
                            .checked(at == now.month())
                            .into()
                        })
                        .collect()
                },
            );
            turner(
                now.year().to_string(),
                words.previous_year(),
                words.next_year(),
                move |by| month.set(month.get().plus_months(by * 12)),
                move || -> Vec<MenuEntry> {
                    (now.year() - 10..=now.year() + 10)
                        .map(|year| {
                            MenuItem::new(year.to_string(), move || {
                                goes(Day::new(year, month.get().month(), 1));
                            })
                            .checked(year == now.year())
                            .into()
                        })
                        .collect()
                },
            );
        });
}

/// A month or a year between its two arrows, which opens the list of them.
#[compost]
fn turner(
    name: String,
    before: String,
    after: String,
    on_turn: CallbackWith<i32>,
    all: CallbackWith<(), Vec<MenuEntry>>,
) {
    let open = remember(|| false);
    row()
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            icon_button(DittoIcons::KEYBOARD_ARROW_LEFT, before.clone(), move || {
                on_turn.call(-1)
            })
            .size(IconSize::Small);
            let name = name.clone();
            boxed().children(move || {
                let name = name.clone();
                let look = Pressable::new(Shape::CAPSULE);
                row()
                    .modifier(
                        pressable(
                            menu_trigger(Modifier::new().height(Dp(32.0)), open.get()),
                            look,
                            move || {
                                open.set(true);
                            },
                        )
                        .padding(Padding::new(
                            Dp(8.0),
                            Dp::ZERO,
                            Dp(4.0),
                            Dp::ZERO,
                        )),
                    )
                    .item_spacing(Dp(2.0))
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .children(move || {
                        text(name.clone())
                            .style(Ditto::types().label)
                            .color(Ditto::colors().on_surface_variant);
                        icon(DittoIcons::ARROW_DROP_DOWN).size(Dp(18.0));
                    });
                if open.get() {
                    menu(move || open.set(false), move || all.call(()))
                        .least(Dp(100.0))
                        .most(12);
                }
            });
            icon_button(DittoIcons::KEYBOARD_ARROW_RIGHT, after.clone(), move || {
                on_turn.call(1)
            })
            .size(IconSize::Small);
        });
}

#[compost]
fn day_cell(
    day: Day,
    month: Day,
    today: Day,
    on_day: CallbackWith<Day>,
    shown: Option<Days>,
    on_point: Option<CallbackWith<Day>>,
) {
    let colors = Ditto::colors();
    let end = shown.is_some_and(|shown| day == shown.from || day == shown.to);
    let between =
        shown.filter(|shown| shown.from != shown.to && (shown.from..=shown.to).contains(&day));
    let source = remember(InteractionState::new);
    let pointed = source.with(InteractionState::is_hovered);
    launch(pointed, async move {
        if let Some(on_point) = on_point.filter(|_| pointed) {
            on_point.call(day);
        }
    });
    let band = move |draw: DrawScope| {
        // One band from the middle of the first day to the middle of the last.
        let Some(shown) = between else { return };
        let middle = draw.width / 2.0;
        let from = if day == shown.from { middle } else { 0.0 };
        let to = if day == shown.to { middle } else { draw.width };
        let high = Dp(40.0).to_pixels_f32();
        let at = [from, (draw.height - high) / 2.0];
        draw.draw_rect(at, [to - from, high], colors.secondary_container);
    };
    boxed()
        .modifier(Modifier::new().size(Dp(CELL), Dp(CELL)).draw_behind(band))
        .alignment(Alignment::Center)
        .children(move || {
            let ground = if end {
                colors.primary
            } else {
                Color::TRANSPARENT
            };
            let line = if day == today && !end {
                colors.primary
            } else {
                Color::TRANSPARENT
            };
            let look = Pressable::new(Shape::CAPSULE).source(source).ground(ground);
            let stands = Modifier::new()
                .size(Dp(40.0), Dp(40.0))
                .semantics(SemanticsArgs {
                    selected: Some(end || between.is_some()),
                    ..SemanticsArgs::labelled(day.to_string())
                })
                .alpha(if day.month() == month.month() {
                    1.0
                } else {
                    0.38
                });
            boxed()
                .modifier(
                    pressable(stands, look, move || on_day.call(day)).inside_line(
                        Dp(1.0),
                        line,
                        Shape::CAPSULE,
                    ),
                )
                .alignment(Alignment::Center)
                .children(move || {
                    let mut style = Ditto::types().body;
                    if end {
                        style.font_weight = SEMI_BOLD;
                    }
                    text(day.day().to_string()).style(style).color(if end {
                        colors.on_primary
                    } else if between.is_some() {
                        colors.on_secondary_container
                    } else if day == today {
                        colors.primary
                    } else {
                        colors.on_surface
                    });
                });
        });
}
