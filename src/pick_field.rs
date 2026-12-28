//! Choices by what they look like.

use std::{cmp::Reverse, ops::Range, rc::Rc};

use compost_components::canvas::{DrawScope, draw_behind};
use compost_components::md3::{
    lazy_grid::{GridCells, lazy_vertical_grid, remember_lazy_grid_state},
    scrollable::ScrollBarBehavior,
};

use compost_ui::{FocusState, modifier::FocusModifierExt as _};

use crate::{
    Handler, Shared, Thing,
    carries::carriable_as,
    field::{match_score, search_field},
    floating_content,
    kit::*,
    middle_scroll,
    press::choosable,
    scroll_hints,
    select_field::{Opened, pressed_field},
    theme::SEMI_BOLD,
    tooltip,
};

/// One thing picked by how it looks.
#[derive(Clone, PartialEq)]
pub struct Pick<T> {
    /// What it stands for.
    pub value: T,
    /// Its name.
    pub name: String,
    /// Its tooltip.
    pub about: String,
    /// Fills the place it is given.
    pub picture: Handler,
}

impl<T> Pick<T> {
    /// `value`, by its `name` and its `picture`.
    pub fn new(value: T, name: impl Into<String>, picture: impl Fn() + 'static) -> Self {
        Self {
            value,
            name: name.into(),
            about: String::new(),
            picture: Handler::new(move |()| picture()),
        }
    }

    /// Its tooltip.
    pub fn about(mut self, about: impl Into<String>) -> Self {
        self.about = about.into();
        self
    }

    /// How well it answers `query`: by its name as [`match_score`] says, and below all those where what is said about it
    /// has every word of it.
    fn score(&self, query: &str) -> Option<i32> {
        match_score(&self.name, query).or_else(|| {
            let words = format!("{} {}", self.name, self.about).to_lowercase();
            let begins = |asked: &str| {
                words.match_indices(asked).any(|(at, _)| {
                    !(words[..at].chars().next_back()).is_some_and(char::is_alphanumeric)
                })
            };
            (query.to_lowercase().split(' '))
                .filter(|asked| !asked.is_empty())
                .all(begins)
                .then_some(ABOUT)
        })
    }
}

/// Below what any name comes to.
const ABOUT: i32 = i32::MIN;

/// Things to pick that belong together, under their name.
#[derive(Clone, PartialEq)]
pub struct PickGroup<T> {
    /// What they are called together.
    pub name: String,
    /// The things.
    pub picks: Vec<Pick<T>>,
}

impl<T> PickGroup<T> {
    /// `picks` under `name`.
    pub fn new(name: impl Into<String>, picks: Vec<Pick<T>>) -> Self {
        Self {
            name: name.into(),
            picks,
        }
    }
}

/// Those of `picks` that answer `query`, best first, each with how well; all of them where nothing is asked.
fn found<T: Clone>(picks: &[Pick<T>], query: &str) -> Vec<(i32, Pick<T>)> {
    if query.trim().is_empty() {
        return picks.iter().map(|pick| (0, pick.clone())).collect();
    }
    let mut found: Vec<_> = (picks.iter())
        .filter_map(|pick| Some((pick.score(query)?, pick.clone())))
        .collect();
    found.sort_by_key(|(score, _)| Reverse(*score));
    found
}

/// Those groups of `groups` in which something answers `query`, the one with the best first.
fn found_groups<T: Clone>(groups: &[PickGroup<T>], query: &str) -> Vec<PickGroup<T>> {
    if query.trim().is_empty() {
        return groups.to_vec();
    }
    let mut all: Vec<_> = (groups.iter())
        .filter_map(|group| {
            let picks = found(&group.picks, query);
            let best = picks.first()?.0;
            let picks = picks.into_iter().map(|(_, pick)| pick).collect();
            Some((best, PickGroup::new(group.name.clone(), picks)))
        })
        .collect();
    all.sort_by_key(|(best, _)| Reverse(*best));
    all.into_iter().map(|(_, group)| group).collect()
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
                    .on_done(move || close.call())
                    .on_escape(move || {
                        close.call();
                        true
                    });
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
/// - `on_escape` — Escape once the search is empty, in place of leaving the search: false where it is still to be heard
///   outside, as by the popup it is in.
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
    on_escape: Option<CallbackWith<(), bool>>,
) {
    let chosen = chosen.same();
    let columns = columns.unwrap_or(4);
    let height = height.unwrap_or(Dp(356.0));
    let query = remember(String::new);
    let asked = query.get();
    let blank = asked.trim().is_empty();
    let matching = move || -> Vec<Pick<T>> {
        let found = found(&all, &query.get());
        found.into_iter().map(|(_, pick)| pick).collect()
    };
    let shown = matching();
    let stands = shown
        .iter()
        .position(|pick| chosen.as_ref() == Some(&pick.value));
    // The one the arrows have come to; none until they are used, or letters have narrowed the grid.
    let lit = remember_with_key(asked.clone(), || (!blank).then_some(0_usize));
    let grid = remember_lazy_grid_state();
    launch((), async move {
        if let Some(at) = stands.filter(|&at| at >= columns * 3) {
            grid.scroll_to_item(at);
        }
    });
    let now = lit.get();
    launch(now, async move {
        let Some(now) = now else { return };
        let whole = grid.visible_items().iter().any(|it| {
            it.index == now && it.offset >= 0.0 && it.offset + it.size <= grid.viewport_end_offset()
        });
        if !whole {
            grid.animate_scroll_to_item(now);
        }
    });
    let take = CallbackWith::new(move |value: T| {
        on_pick.call(value);
        if let Some(on_done) = on_done {
            on_done.call();
        }
    });
    let there = shown.clone();
    let keyed = move |event: KeyEvent| {
        let at = now.or(stands);
        let within = query.with(String::is_empty) || now.is_some_and(|now| now > 0);
        let to = match event.named() {
            Some(NamedKey::ArrowDown) => Some(at.map_or(0, |at| at + columns)),
            Some(NamedKey::ArrowUp) => at.and_then(|at| at.checked_sub(columns)),
            // In the words typed the arrows across move the caret, until the arrows down have gone into the grid.
            Some(NamedKey::ArrowLeft) if within => at.and_then(|at| at.checked_sub(1)),
            Some(NamedKey::ArrowRight) if within => Some(at.map_or(0, |at| at + 1)),
            Some(NamedKey::Enter) => at,
            _ => return false,
        };
        // Enter may come before what was typed is drawn: it takes what the words find now, not what the last frame showed.
        if event.is_key_down() && event.is(NamedKey::Enter) && query.with(|now| *now != asked) {
            if let Some(first) = matching().first() {
                take.call(first.value.clone());
            }
            return true;
        }
        if let Some(to) = to.filter(|&to| event.is_key_down() && to < there.len()) {
            if event.is(NamedKey::Enter) {
                take.call(there[to].value.clone());
            } else {
                lit.set(Some(to));
            }
        }
        true
    };
    column()
        .modifier(modifier.unwrap_or_default())
        .children(move || {
            search_field(query.get(), move |asked| query.set(asked), search.clone())
                .modifier(Modifier::new().fill_max_width())
                .on_key(keyed.clone())
                .focused(focused.unwrap_or(true))
                .on_escape_optional(on_escape);
            if shown.is_empty() {
                text(Ditto::words().nothing_by_that_name())
                    .modifier(Modifier::new().padding_all(Dp(8.0)))
                    .color(Ditto::colors().on_surface_variant);
            }
            let (shown, chosen) = (shown.clone(), chosen.clone());
            scroll_hints(grid, move || {
                let (shown, chosen) = (shown.clone(), chosen.clone());
                lazy_vertical_grid()
                    .columns(GridCells::fixed(columns))
                    .modifier(middle_scroll(Modifier::new().fill_max_width(), grid))
                    .state(grid)
                    .scrollbar_behavior(ScrollBarBehavior::Hidden)
                    .cross_axis_spacing(Dp(3.0))
                    .main_axis_spacing(Dp(2.0))
                    .max_viewport_main(height.to_px())
                    .items(shown.len(), move |at| {
                        let pick = &shown[at];
                        let value = pick.value.clone();
                        pick_card(
                            pick.name.clone(),
                            pick.picture.clone(),
                            chosen.as_ref() == Some(&pick.value),
                            now == Some(at),
                            move || take.call(value.clone()),
                        );
                    });
            })
            .modifier(Modifier::new().padding(Padding::new(
                Dp::ZERO,
                Dp(6.0),
                Dp::ZERO,
                Dp::ZERO,
            )));
        });
}

/// # picker_groups
///
/// What a panel offers to put into the work, as the elements of an interface: groups under a search, some tiles to a
/// row, filling the panel. Letters narrow them to those whose name answers, best first, and after them those whose
/// [`Pick::about`] has the words. From the search the arrows go about the tiles, and Enter picks the one lit, which is
/// the first as soon as something is typed. A press picks one too, and one can be dragged to where it goes.
///
/// ## Parameters
///
/// - `groups` — what there is to pick.
/// - `on_pick` — takes the one picked.
/// - `search` — says what is searched.
/// - `modifier` — layout around it.
/// - `focused` — whether the search has the keyboard as it appears; not, unless said otherwise.
/// - `carried` — what is carried where one is dragged, for a list with [`Takes`](crate::Takes) or a view that
///   [`takes_carried`](crate::takes_carried()).
/// - `columns` — how many tiles stand side by side, 2 unless said otherwise.
/// - `height` — given, it is as high as its tiles, and scrolls past this: for a popup, 10 in from whose sides all of it
///   then stands.
/// - `face` — what is drawn at the pointer while one is carried, on a ground of its own, as a
///   [`carried_label`](crate::carried_label()); it may change meanwhile. Without, the tile's picture.
/// - `on_escape` — Escape once the search is empty, in place of leaving the search: false where it is still to be heard
///   outside. With a `height` it is, so that the popup it is in closes.
#[compost]
pub fn picker_groups<T: Clone + PartialEq + 'static>(
    groups: Vec<PickGroup<T>>,
    on_pick: CallbackWith<T>,
    #[prop(into)] search: String,
    modifier: Option<Modifier>,
    focused: Option<bool>,
    carried: Option<CallbackWith<T, Thing>>,
    columns: Option<usize>,
    height: Option<Dp>,
    face: Option<CallbackWith<T>>,
    on_escape: Option<CallbackWith<(), bool>>,
) {
    let columns = columns.unwrap_or(2);
    let popup = height.is_some();
    let on_escape = on_escape.or_else(|| popup.then(|| CallbackWith::new(|()| false)));
    let query = remember(String::new);
    let asked = query.get();
    let blank = asked.trim().is_empty();
    let shown = found_groups(&groups, &asked);
    let tiles = Rc::new(Tiles::new(&shown, columns));
    // The one the arrows have come to; none until they are used, or letters have narrowed the grid.
    let lit = remember_with_key(asked.clone(), || (!blank).then_some(0_usize));
    // Whether the arrows across go about the tiles, and no longer move the caret in the words typed.
    let walks = remember_with_key(asked.clone(), || blank);
    let typing = remember(|| false);
    let grid = remember_lazy_grid_state();
    let now = lit.get();
    let spots = tiles.clone();
    launch((asked.clone(), now), async move {
        let Some(now) = now.filter(|&now| now < spots.picks.len()) else {
            return;
        };
        let (top, place) = (spots.top_of(now), spots.places[now]);
        let seen = grid.visible_items();
        let above = seen.iter().any(|it| it.index == top && it.offset >= 0.0);
        let below = (seen.iter())
            .any(|it| it.index == place && it.offset + it.size <= grid.viewport_end_offset());
        if !above || !below {
            grid.animate_scroll_to_item(top);
        }
    });
    let keyed = move |event: KeyEvent| {
        let last = tiles.picks.len();
        let to = match event.named() {
            Some(NamedKey::ArrowDown) => tiles.under(now, true),
            Some(NamedKey::ArrowUp) => tiles.under(now, false),
            Some(NamedKey::ArrowLeft) if walks.get() => now.and_then(|now| now.checked_sub(1)),
            Some(NamedKey::ArrowRight) if walks.get() => Some(now.map_or(0, |now| now + 1)),
            Some(NamedKey::Enter) => now,
            _ => return false,
        };
        if !event.is_key_down() {
            return true;
        }
        if event.is(NamedKey::Enter) {
            // Enter may come before what was typed is drawn: it takes what the words find now, not what the last frame
            // showed.
            let pick = if query.with(|now| *now != asked) {
                (found_groups(&groups, &query.get()).first())
                    .and_then(|group| Some(group.picks.first()?.value.clone()))
            } else {
                to.and_then(|to| Some(tiles.picks.get(to)?.clone()))
            };
            if let Some(pick) = pick {
                on_pick.call(pick);
            }
        } else if let Some(to) = to.filter(|&to| to < last) {
            walks.set(true);
            lit.set(Some(to));
        }
        true
    };
    column()
        .modifier(modifier.unwrap_or_default())
        .children(move || {
            let (side, below) = if popup { (10.0, 8.0) } else { (8.0, 6.0) };
            search_field(query.get(), move |asked| query.set(asked), search.clone())
                .modifier(
                    Modifier::new()
                        .fill_max_width()
                        .padding(Padding::new(Dp(side), Dp::ZERO, Dp(side), Dp(below)))
                        .on_focus_changed(move |now: FocusState| {
                            typing.set_if_changed(now.has_focus());
                        }),
                )
                .on_key(keyed.clone())
                .focused(focused.unwrap_or(false))
                .on_escape_optional(on_escape);
            if shown.is_empty() {
                text(Ditto::words().nothing_by_that_name())
                    .modifier(Modifier::new().padding_symmetric(Dp(12.0), Dp(8.0)))
                    .color(Ditto::colors().on_surface_variant);
            }
            let now = now.filter(|_| typing.get());
            let shown = shown.clone();
            scroll_hints(grid, move || {
                let room = Modifier::new();
                let room = if popup {
                    room.fill_max_width()
                } else {
                    room.fill_max_size()
                };
                let mut tiled = lazy_vertical_grid()
                    .columns(GridCells::fixed(columns))
                    .modifier(middle_scroll(room, grid))
                    .state(grid)
                    .scrollbar_behavior(ScrollBarBehavior::Hidden)
                    .content_padding_values(Padding::new(Dp(10.0), Dp::ZERO, Dp(10.0), Dp(8.0)))
                    .cross_axis_spacing(Dp(8.0))
                    .main_axis_spacing(Dp(8.0));
                if let Some(height) = height {
                    tiled = tiled.max_viewport_main(height.to_px());
                }
                let mut before = 0;
                for group in shown.clone() {
                    let first = before;
                    before += group.picks.len();
                    if !group.name.is_empty() {
                        let name = group.name.clone();
                        tiled = tiled.whole_line_item(move || group_name(name.clone(), popup));
                    }
                    tiled = tiled.items(group.picks.len(), move |at| {
                        pick_offer(group.picks[at].clone(), now == Some(first + at), on_pick)
                            .carried_optional(carried)
                            .face_optional(face);
                    });
                }
            })
            .modifier(if popup {
                Modifier::new()
            } else {
                Modifier::new().weight(1.0)
            });
        });
}

/// What stands over the tiles of a group.
#[compost]
fn group_name(name: String, popup: bool) {
    let side = Dp(if popup { 0.0 } else { 2.0 });
    let named = SemanticsArgs {
        role: Some(Role::Heading),
        ..SemanticsArgs::default()
    };
    text(name)
        .modifier(
            Modifier::new()
                .padding_symmetric(side, Dp::ZERO)
                .semantics(named),
        )
        .style(Ditto::types().caption)
        .color(Ditto::colors().on_surface_variant);
}

/// A tile with its tooltip, that can be dragged away where there is something to carry.
#[compost]
fn pick_offer<T: Clone + PartialEq + 'static>(
    pick: Pick<T>,
    lit: bool,
    on_pick: CallbackWith<T>,
    carried: Option<CallbackWith<T, Thing>>,
    face: Option<CallbackWith<T>>,
) {
    tooltip(pick.about.clone(), move || {
        let own = pick.clone();
        let tile = move || {
            let value = own.value.clone();
            pick_tile(own.name.clone(), own.picture.clone(), lit, move || {
                on_pick.call(value.clone());
            });
        };
        let Some(carried) = carried else {
            tile();
            return;
        };
        let pick = pick.clone();
        let thing = carried.call(pick.value.clone());
        let shown = move || {
            if let Some(face) = face {
                face.call(pick.value.clone());
                return;
            }
            let picture = pick.picture.clone();
            boxed()
                .modifier(Modifier::new().size(Dp(111.0), Dp(56.0)))
                .alignment(Alignment::Center)
                .children(move || picture.call(()));
        };
        carriable_as(thing, face.is_some(), shown, tile);
    });
}

/// The tiles of some groups in rows of some columns, where each group begins a row of its own under its name.
struct Tiles<T> {
    picks: Vec<T>,
    /// Where each stands in the grid, whose items the names are too.
    places: Vec<usize>,
    rows: Vec<Range<usize>>,
    /// The rows that have a group's name over them.
    named: Vec<usize>,
}

impl<T: Clone> Tiles<T> {
    fn new(groups: &[PickGroup<T>], columns: usize) -> Self {
        let mut tiles = Self {
            picks: Vec::new(),
            places: Vec::new(),
            rows: Vec::new(),
            named: Vec::new(),
        };
        let mut place = 0;
        for group in groups {
            if !group.name.is_empty() {
                place += 1;
                if !group.picks.is_empty() {
                    tiles.named.push(tiles.rows.len());
                }
            }
            for row in group.picks.chunks(columns) {
                let first = tiles.picks.len();
                tiles.rows.push(first..first + row.len());
                tiles
                    .picks
                    .extend(row.iter().map(|pick| pick.value.clone()));
                tiles.places.extend(place..place + row.len());
                place += row.len();
            }
        }
        tiles
    }

    /// The tile a row on from `tile`, or a row back, in its column or the last there is; the first where none is lit,
    /// and itself where no row follows.
    fn under(&self, tile: Option<usize>, on: bool) -> Option<usize> {
        let Some((tile, row)) = tile.and_then(|tile| Some((tile, self.row_of(tile)?))) else {
            return if on { Some(0) } else { tile };
        };
        let next = if on {
            Some(row + 1)
        } else {
            row.checked_sub(1)
        };
        let Some(next) = next.and_then(|next| self.rows.get(next)) else {
            return Some(tile);
        };
        Some((next.start + tile - self.rows[row].start).min(next.end - 1))
    }

    /// What the grid scrolls to for `tile` to be seen: its row, with the name over it.
    fn top_of(&self, tile: usize) -> usize {
        let Some(row) = self.row_of(tile) else {
            return 0;
        };
        self.places[self.rows[row].start] - usize::from(self.named.contains(&row))
    }

    fn row_of(&self, tile: usize) -> Option<usize> {
        self.rows.iter().position(|row| row.contains(&tile))
    }
}

#[compost]
fn pick_tile(name: String, picture: Handler, lit: bool, on_press: Callback) {
    let colors = Ditto::colors();
    let shape = rounded(Dp(8.0));
    let mut under = Modifier::new().fill_max_width();
    if lit {
        // Round the tile, in half the room between two.
        let ground = colors.secondary_container;
        under = draw_behind(under, move |scope: DrawScope| {
            let out = Dp(4.0).to_px().to_f32();
            let size = [scope.width + out * 2.0, scope.height + out * 2.0];
            scope.draw_round_rect([-out, -out], size, Dp(12.0).to_px().to_f32(), ground);
        });
    }
    column()
        .modifier(choosable(under, Pressable::new(shape), lit, on_press))
        .item_spacing(Dp(5.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            let picture = picture.clone();
            boxed()
                .modifier(
                    Modifier::new()
                        .fill_max_width()
                        .height(Dp(56.0))
                        .clip_shape(shape)
                        .background(colors.surface_lowest),
                )
                .alignment(Alignment::Center)
                .children(move || picture.call(()));
            text(name.clone())
                .style(Ditto::types().caption)
                .color(if lit {
                    colors.on_secondary_container
                } else {
                    colors.on_surface
                });
        });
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
