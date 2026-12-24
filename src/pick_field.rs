//! Choices by what they look like.

use compost_components::md3::{
    lazy_list::{LazyListController, lazy_column},
    scrollable::ScrollBarBehavior,
};
use compost_ui::{
    AxisConstraint, ComputedData, Constraint, LayoutPolicy, LayoutResult, MeasurementError, Px,
    PxPosition,
    layout::{MeasureScope, layout},
};

use crate::{
    Handler, Scroll, Shared,
    field::search_field,
    floating_content,
    kit::*,
    press::choosable,
    scroll_hints,
    select_field::{Opened, pressed_field, ranked},
    theme::SEMI_BOLD,
    typed::OnKey,
};

/// One thing picked by how it looks.
#[derive(Clone, PartialEq)]
pub struct Pick<T> {
    /// What it stands for.
    pub value: T,
    /// Its name.
    pub name: String,
    /// Fills the square it is given.
    pub picture: Handler,
}

impl<T> Pick<T> {
    /// `value`, by its `name` and its `picture`.
    pub fn new(value: T, name: impl Into<String>, picture: impl Fn() + 'static) -> Self {
        Self {
            value,
            name: name.into(),
            picture: Handler::new(move |()| picture()),
        }
    }
}

/// # pick_field
///
/// A choice whose entries are pictures: an alpha, a stamp, a brush shape, a pattern. Never for a plain list of names.
///
/// It opens a search over a [`picker_grid`].
///
/// ## Parameters
///
/// - `all` — what there is to pick.
/// - `chosen` — the one that stands, or none.
/// - `on_pick` — takes the one picked.
/// - `name` — what it is called, for who cannot see its label.
/// - `search` — says what is searched: Search alphas and stamps.
/// - `modifier` — layout around it.
/// - `enabled` — whether it can be opened.
/// - `error` — what is wrong with the one that stands.
/// - `placeholder` — what shows where none is chosen.
/// - `on_load_file` — the last row: what is loaded joins `all` and is chosen.
#[compost]
pub fn pick_field<T: Clone + PartialEq + 'static>(
    all: Vec<Pick<T>>,
    #[prop(into)] chosen: Shared<T>,
    on_pick: CallbackWith<T>,
    #[prop(into)] name: String,
    #[prop(into)] search: String,
    modifier: Option<Modifier>,
    enabled: Option<bool>,
    #[prop(into)] error: Option<String>,
    #[prop(into)] placeholder: Option<String>,
    on_load_file: Option<Callback>,
) {
    let chosen = chosen.same();
    let now = all
        .iter()
        .find(|pick| chosen.as_ref() == Some(&pick.value))
        .cloned();
    let shown = now.as_ref().map(|now| now.name.clone()).unwrap_or_default();
    let small = now.map(|now| {
        Handler::new(move |()| {
            let size = Ditto::sizes().small_icon;
            let picture = now.picture.clone();
            square(Modifier::new().size(size, size), Dp(3.0), picture);
        })
    });
    let opened = Handler::new(move |Opened { close, .. }: Opened| {
        let (all, chosen, search) = (all.clone(), chosen.clone(), search.clone());
        floating_content(move || {
            let (all, chosen, search) = (all.clone(), chosen.clone(), search.clone());
            column()
                .modifier(
                    Modifier::new()
                        .floating(Floating::Menu)
                        .width(Dp(288.0))
                        .padding_all(Dp(4.0)),
                )
                .children(move || {
                    picker_grid(
                        all.clone(),
                        chosen.clone(),
                        move |pick| on_pick.call(pick),
                        search.clone(),
                    )
                    .modifier(Modifier::new().padding_all(Dp(4.0)))
                    .on_done(move || close.call());
                    if let Some(on_load_file) = on_load_file {
                        load_row(move || {
                            close.call();
                            on_load_file.call();
                        });
                    }
                });
        });
    });
    pressed_field(name, shown, opened)
        .modifier(modifier.unwrap_or_default())
        .enabled(enabled.unwrap_or(true))
        .error_optional(error)
        .placeholder(placeholder.unwrap_or_default())
        .picture_optional(small);
}

#[compost]
fn load_row(on_press: Callback) {
    spacer().modifier(
        Modifier::new()
            .fill_max_width()
            .padding_symmetric(Dp(10.0), Dp(3.0))
            .height(Dp(1.0))
            .background(Ditto::colors().outline_variant),
    );
    let pressed = pressable(
        Modifier::new()
            .fill_max_width()
            .height(Ditto::sizes().menu_row),
        Pressable::new(rounded(Dp(12.0))),
        on_press,
    );
    row()
        .modifier(pressed.padding_symmetric(Dp(12.0), Dp::ZERO))
        .item_spacing(Dp(12.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(|| {
            icon(DittoIcons::FOLDER_OPEN)
                .size(Ditto::sizes().small_icon)
                .tint(Ditto::colors().on_surface_variant);
            text(Ditto::words().load_from_file());
        });
}

/// # picker_grid
///
/// Things to pick by their pictures, under a search that has the keyboard: letters narrow them, the arrows go about
/// the grid, and Enter takes the one lit. Only the one chosen has a line round it.
///
/// ## Parameters
///
/// - `all` — what there is to pick.
/// - `chosen` — the one that stands, or none.
/// - `on_pick` — takes the one picked.
/// - `search` — says what is searched.
/// - `modifier` — layout around it.
/// - `columns` — how many stand side by side, 4 unless said otherwise.
/// - `height` — the most of the grid that shows before it scrolls, 356 dp unless said otherwise.
/// - `focused` — whether the search has the keyboard as it appears.
/// - `on_done` — called once one is taken with Enter or a press, as a popup closes then; a library that stays open
///   leaves it out.
#[compost]
pub fn picker_grid<T: Clone + PartialEq + 'static>(
    all: Vec<Pick<T>>,
    #[prop(into)] chosen: Shared<T>,
    on_pick: CallbackWith<T>,
    #[prop(into)] search: String,
    modifier: Option<Modifier>,
    columns: Option<usize>,
    height: Option<Dp>,
    focused: Option<bool>,
    on_done: Option<Callback>,
) {
    let chosen = chosen.same();
    let columns = columns.unwrap_or(4);
    let height = height.unwrap_or(Dp(356.0));
    let query = remember(String::new);
    let asked = query.get();
    let blank = asked.trim().is_empty();
    let shown = if blank {
        all
    } else {
        ranked(&all, &asked, |pick| &pick.name)
    };
    let stands = shown
        .iter()
        .position(|pick| chosen.as_ref() == Some(&pick.value));
    // The one the arrows have come to; none until they are used, or letters have narrowed the grid.
    let lit = remember_with_key(asked, || (!blank).then_some(0_usize));
    let grid = remember(LazyListController::new);
    let scroll = Scroll::remember();
    let line = remember(|| 0.0_f32);
    launch((), async move {
        if let Some(at) = stands.filter(|&at| at >= columns * 3) {
            grid.with_mut(|grid| grid.scroll_to_item(at / columns, Dp::ZERO));
        }
    });
    let now = lit.get();
    launch(now, async move {
        let Some(row) = now.map(|now| now / columns) else {
            return;
        };
        let (pitch, gap) = (line.get(), px(2.0));
        let top = (pitch + gap) * row as f32;
        let whole = pitch > 0.0
            && top >= scroll.offset()
            && top + pitch <= scroll.offset() + scroll.viewport();
        if !whole {
            grid.with_mut(|grid| grid.animate_scroll_to_item(row, Dp::ZERO));
        }
    });
    let take = CallbackWith::new(move |value: T| {
        on_pick.call(value);
        if let Some(on_done) = on_done {
            on_done.call();
        }
    });
    let there = shown.clone();
    let keyed = OnKey::new(move |stroke| {
        let at = now.or(stands);
        let within = query.with(String::is_empty) || now.is_some_and(|now| now > 0);
        let to = match stroke.named() {
            Some(NamedKey::ArrowDown) => Some(at.map_or(0, |at| at + columns)),
            Some(NamedKey::ArrowUp) => at.and_then(|at| at.checked_sub(columns)),
            // In the words typed the arrows across move the caret, until the arrows down have gone into the grid.
            Some(NamedKey::ArrowLeft) if within => at.and_then(|at| at.checked_sub(1)),
            Some(NamedKey::ArrowRight) if within => Some(at.map_or(0, |at| at + 1)),
            Some(NamedKey::Enter) => at,
            _ => return false,
        };
        if let Some(to) = to.filter(|&to| stroke.down() && to < there.len()) {
            if stroke.is(NamedKey::Enter) {
                take.call(there[to].value.clone());
            } else {
                lit.set(Some(to));
            }
        }
        true
    });
    column()
        .modifier(modifier.unwrap_or_default())
        .children(move || {
            search_field(query.get(), move |asked| query.set(asked), search.clone())
                .modifier(Modifier::new().fill_max_width())
                .on_key(keyed.clone())
                .focused(focused.unwrap_or(true));
            if shown.is_empty() {
                text(Ditto::words().nothing_by_that_name())
                    .modifier(Modifier::new().padding_all(Dp(8.0)))
                    .color(Ditto::colors().on_surface_variant);
            }
            let (shown, chosen) = (shown.clone(), chosen.clone());
            scroll_hints(scroll, move || {
                let (shown, chosen) = (shown.clone(), chosen.clone());
                lazy_column()
                    .modifier(Modifier::new().fill_max_width())
                    .controller(grid)
                    .viewport_controller(scroll.0)
                    .scrollbar_behavior(ScrollBarBehavior::Hidden)
                    .item_spacing(Dp(2.0))
                    .max_viewport_main(height.to_px())
                    .items(shown.len().div_ceil(columns), move |at| {
                        let from = at * columns;
                        let picks = shown[from..shown.len().min(from + columns)].to_vec();
                        let chosen = chosen.clone();
                        let measured = on_size(Modifier::new().fill_max_width(), move |_, tall| {
                            line.set_if_changed(tall);
                        });
                        layout(Slots {
                            columns,
                            gap: Dp(3.0),
                        })
                        .modifier(measured)
                        .child(move || {
                            for (index, pick) in picks.iter().enumerate() {
                                let value = pick.value.clone();
                                pick_card(
                                    pick.name.clone(),
                                    pick.picture.clone(),
                                    chosen.as_ref() == Some(&pick.value),
                                    now == Some(from + index),
                                    move || take.call(value.clone()),
                                );
                            }
                        });
                    });
            })
            .modifier(Modifier::new().padding(room(0.0, 6.0, 0.0, 0.0)));
        });
}

/// One line of a grid: `columns` alike, the first a pixel wider where they don't come out even.
#[derive(Clone, Copy, PartialEq)]
struct Slots {
    columns: usize,
    gap: Dp,
}

impl LayoutPolicy for Slots {
    fn measure(&self, scope: &mut MeasureScope<'_>) -> Result<LayoutResult, MeasurementError> {
        let width = scope.parent_constraint().width().max.unwrap_or(Px::ZERO).0;
        let (count, gap) = (self.columns as i32, self.gap.to_px().0);
        let shared = (width - gap * (count - 1)).max(0);
        let mut result = LayoutResult::new(ComputedData::ZERO);
        let (mut x, mut height) = (0, Px::ZERO);
        for (at, child) in (0..).zip(scope.children()) {
            let slot = shared / count + i32::from(at < shared % count);
            let within = Constraint::new(AxisConstraint::exact(Px(slot)), AxisConstraint::NONE);
            height = height.max(child.measure(scope, &within)?.size().height);
            result.place_child(child, PxPosition::new(Px(x), Px::ZERO));
            x += slot + gap;
        }
        result.size = ComputedData {
            width: Px(width),
            height,
        };
        Ok(result)
    }
}

/// What the pictures lie on, in every scheme: alphas and stamps are light on black.
fn picture_ground() -> Color {
    Color::from_srgba8(0x07, 0x07, 0x0B, 0xFF)
}

/// `picture` in a square that is cut round.
#[compost]
fn square(modifier: Modifier, corner: Dp, picture: Handler) {
    boxed()
        .modifier(
            modifier
                .clip_shape(rounded(corner))
                .background(picture_ground()),
        )
        .propagate_min_constraints(true)
        .children(move || picture.call(()));
}

#[compost]
fn pick_card(name: String, picture: Handler, chosen: bool, lit: bool, on_press: Callback) {
    let colors = Ditto::colors();
    let shape = rounded(Dp(8.0));
    let mut under = Modifier::new().fill_max_width();
    if chosen {
        under = under.inside_line(Dp(2.0), colors.primary, shape);
    }
    let look = Pressable::new(shape).ground(if chosen {
        colors.primary_container
    } else if lit {
        colors.state_hover
    } else {
        Color::TRANSPARENT
    });
    column()
        .modifier(choosable(under, look, chosen, on_press).padding_all(Dp(6.0)))
        .item_spacing(Dp(4.0))
        .children(move || {
            square(
                Modifier::new().fill_max_width().aspect_ratio(1.0),
                Dp(6.0),
                picture.clone(),
            );
            let mut style = Ditto::types().caption;
            if chosen {
                style.font_weight = SEMI_BOLD;
            }
            text(name.clone()).style(style).color(if chosen {
                colors.on_primary_container
            } else {
                colors.on_surface
            });
        });
}
