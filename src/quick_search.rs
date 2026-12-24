//! The one box that finds and runs anything.

use std::rc::Rc;

use compost_components::md3::{
    lazy_list::{LazyListController, lazy_column},
    scrollable::ScrollBarBehavior,
};
use compost_ui::{CursorEventContent, winit::keyboard::KeyCode, winit::keyboard::PhysicalKey};

use crate::{
    Handler, Scroll,
    dialog::shade_round,
    drawing::{blurs, over_backdrop},
    field::{found, match_score},
    floating_content, keycap,
    kit::*,
    scroll_hints,
    typed::{OnKey, Typing, typed_text},
};

/// One thing [`quick_search`] finds and runs: a command, whose name starts with its verb, or a thing, file or setting.
#[derive(Clone, PartialEq)]
pub struct SearchItem {
    /// Its name.
    pub name: String,
    /// What it is or where it lives: “Preferences”, “Environment”, a command's menu.
    pub kind: String,
    /// Its picture.
    pub icon: Option<Symbol>,
    /// Its shortcut.
    pub keys: String,
    /// Other words it is found by, as other programs call it.
    pub others: Vec<String>,
    /// What keeps count of its use; its name, unless two share one.
    pub key: String,
    /// Runs it.
    pub run: Handler,
}

impl SearchItem {
    /// One called `name`, which `run` runs.
    pub fn new(name: impl Into<String>, run: impl Fn() + 'static) -> Self {
        let name = name.into();
        Self {
            key: name.clone(),
            name,
            kind: String::new(),
            icon: None,
            keys: String::new(),
            others: Vec::new(),
            run: Handler::new(move |()| run()),
        }
    }

    /// What it is or where it lives.
    pub fn kind(mut self, kind: impl Into<String>) -> Self {
        self.kind = kind.into();
        self
    }

    /// Its picture.
    pub fn icon(mut self, icon: Symbol) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Its shortcut.
    pub fn keys(mut self, keys: impl Into<String>) -> Self {
        self.keys = keys.into();
        self
    }

    /// Other words it is found by.
    pub fn others(mut self, others: Vec<String>) -> Self {
        self.others = others;
        self
    }

    /// What keeps count of its use.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = key.into();
        self
    }
}

/// How often, and how lately, each thing was run from [`quick_search`], for it to say those first. A program keeps
/// what [`saved`](Self::saved) says.
#[derive(Clone, Copy, PartialEq)]
pub struct SearchUse(State<Vec<(String, usize)>>);

impl SearchUse {
    /// What the program `saved`.
    pub fn remember(saved: Option<&str>) -> Self {
        Self(remember(|| used(saved.unwrap_or_default())))
    }

    /// What a program keeps, and gives back.
    pub fn saved(self) -> String {
        self.0.with(|used| {
            let lines: Vec<_> = (used.iter())
                .map(|(key, times)| format!("{times}|{key}"))
                .collect();
            lines.join("\n")
        })
    }

    /// `key` was run just now.
    pub fn note(self, key: &str) {
        self.0.with_mut(|used| {
            let before = used.iter().position(|(one, _)| one == key);
            let times = before.map_or(0, |at| used.remove(at).1);
            used.insert(0, (key.to_owned(), times + 1));
            used.truncate(200);
        });
    }
}

fn used(saved: &str) -> Vec<(String, usize)> {
    (saved.lines())
        .filter_map(|line| {
            let (times, key) = line.split_once('|')?;
            Some((key.to_owned(), times.parse().ok()?))
        })
        .collect()
}

/// Those `query` finds, best first, then those used more, then those used later; all in their own order where nothing
/// is typed.
fn ranked(items: &[SearchItem], query: &str, used: &[(String, usize)]) -> Vec<SearchItem> {
    if query.trim().is_empty() {
        return items.to_vec();
    }
    let wanted = query.trim().to_lowercase();
    let mut found: Vec<_> = (items.iter())
        .filter_map(|item| {
            // Found by another word it stands below what has the word in its name.
            let other = (item.others.iter())
                .filter(|other| other.to_lowercase().contains(&wanted))
                .filter_map(|other| match_score(other, query))
                .max()
                .map(|score| score - 200);
            let score = match_score(&item.name, query)
                .into_iter()
                .chain(other)
                .max()?;
            let age = used.iter().position(|(key, _)| *key == item.key);
            let times = age.map_or(0, |at| used[at].1);
            let order = (
                std::cmp::Reverse(score),
                std::cmp::Reverse(times),
                age.unwrap_or(usize::MAX),
            );
            Some((order, item))
        })
        .collect();
    found.sort_by_key(|(order, _)| *order);
    found.into_iter().map(|(_, item)| item.clone()).collect()
}

/// # quick_search
///
/// The one box that finds and runs anything the program can do now: give it only what can run. Escape clears it, then
/// closes.
///
/// ## Parameters
///
/// - `items` — all it finds.
/// - `on_close` — closes it.
/// - `modifier` — layout around the window it lies over.
/// - `quick` — stand first while nothing is typed, and run by their number, 1 to 9 and then 0.
/// - `used` — says those run often and lately first.
/// - `placeholder` — what it says while it is empty.
/// - `shades` — darkens the window behind it, as over text, and never over a view.
#[compost]
pub fn quick_search(
    items: Vec<SearchItem>,
    on_close: Callback,
    modifier: Option<Modifier>,
    quick: Option<Vec<SearchItem>>,
    used: Option<SearchUse>,
    #[prop(into)] placeholder: Option<String>,
    shades: Option<bool>,
) {
    let scrim = Ditto::colors().scrim;
    let shade = (shades.unwrap_or(false)).then(|| scrim.with_alpha(scrim.a / 2.0));
    let blurs = blurs();
    let mut stands = modifier.unwrap_or_default().fill_max_size();
    if let Some(shade) = shade.filter(|_| !blurs) {
        stands = stands.background(shade);
    }
    let closes = on_pointer(stands, move |mut input| {
        let pressed = input.pointer_changes.iter().any(|change| {
            !change.is_consumed() && matches!(change.content, CursorEventContent::Released(_))
        });
        if pressed && inside(&input).is_some() {
            on_close.call();
        }
        input.consume_pointer_changes();
    })
    .block_touch_propagation();
    let above = if Ditto::touch() { 16.0 } else { 80.0 };
    let placeholder = placeholder.unwrap_or_else(|| Ditto::words().search_everything());
    let quick = quick.unwrap_or_default();
    let size = remember(|| [0.0_f32; 2]);
    let search = RenderSlot::new(move || {
        let taken = on_pointer(Modifier::new(), |mut input| {
            if inside(&input).is_some() {
                input.consume_pointer_changes();
            }
        });
        let taken = on_size(taken, move |across, tall| {
            size.set_if_changed([across, tall]);
        });
        quick_search_box(items.clone(), move || on_close.call(), placeholder.clone())
            .modifier(taken)
            .quick(quick.clone())
            .used_optional(used)
            .shaded(shade.is_some());
    });
    boxed().modifier(closes).children(move || {
        let edges = Modifier::new().padding(room(16.0, above, 16.0, 16.0));
        boxed()
            .modifier(Modifier::new().fill_max_size().then(edges.clone()))
            .alignment(Alignment::TopCenter)
            .children_shared(search);
        if let Some(shade) = shade.filter(|_| blurs) {
            let shape = Floating::Dialog.shape();
            shade_round(size.get(), shape, shade, Alignment::TopCenter, edges);
        }
    });
}

const ROW: Dp = Dp(36.0);
const ROWS: usize = 14;

#[compost]
pub(crate) fn quick_search_box(
    items: Vec<SearchItem>,
    on_close: Callback,
    placeholder: String,
    modifier: Option<Modifier>,
    quick: Option<Vec<SearchItem>>,
    used: Option<SearchUse>,
    shaded: Option<bool>,
) {
    let query = remember(String::new);
    let chosen = remember(|| 0_usize);
    let quick = quick.unwrap_or_default();
    let quickly = quick.len();
    let mut all = quick.clone();
    all.extend(items.into_iter().filter(|item| !quick.contains(item)));
    let blank = query.with(|query| query.trim().is_empty());
    let shown: Rc<[SearchItem]> = if blank {
        all.into()
    } else {
        let used = used.map_or_else(Vec::new, |used| used.0.get());
        query.with(|query| ranked(&all, query, &used)).into()
    };
    let typing = Typing::remember();
    launch((), async move { typing.focus().request_focus() });
    let scroll = Scroll::remember();
    let list = remember(LazyListController::new);
    let count = shown.len();
    // Where a row starts, the rule under the quick ones counted in.
    let ruled = blank && quickly > 0 && count > quickly;
    let top = move |at: usize| {
        let rule = if ruled && at >= quickly { px(7.0) } else { 0.0 };
        at as f32 * ROW.to_pixels_f32() + rule
    };
    let at = chosen.get();
    launch((at, count, blank), async move {
        let (from, room) = (scroll.offset(), scroll.viewport());
        if count == 0 || room <= 0.0 || top(at) >= from && top(at + 1) <= from + room {
            return;
        }
        let first = (0..count).find(|&row| top(row + 1) > from).unwrap_or(0);
        let last = (0..count).rfind(|&row| top(row) < from + room).unwrap_or(0);
        let to = if at < first {
            at
        } else {
            (at + 1 + first).saturating_sub(last)
        };
        scroll.to(top(to));
    });

    let run = Handler::new(move |item: SearchItem| {
        if let Some(used) = used {
            used.note(&item.key);
        }
        on_close.call();
        item.run.call(());
    });
    let (runs, rows, numbered) = (run.clone(), shown.clone(), quick);
    let hears = move |stroke: &Stroke<'_>| {
        if !stroke.down() {
            return false;
        }
        let at = chosen.get();
        let last = rows.len().saturating_sub(1);
        match stroke.named() {
            Some(NamedKey::ArrowDown) => {
                chosen.set_if_changed(if at >= last { 0 } else { at + 1 });
            }
            Some(NamedKey::ArrowUp) => {
                chosen.set_if_changed(if at == 0 { last } else { at - 1 });
            }
            Some(NamedKey::PageDown) => {
                chosen.set_if_changed((at + ROWS).min(last));
            }
            Some(NamedKey::PageUp) => {
                chosen.set_if_changed(at.saturating_sub(ROWS));
            }
            Some(NamedKey::Enter) => {
                if let Some(item) = rows.get(at) {
                    runs.call(item.clone());
                }
            }
            Some(NamedKey::Escape) => {
                if query.with(String::is_empty) {
                    on_close.call();
                } else {
                    query.set(String::new());
                    chosen.set_if_changed(0);
                }
            }
            _ => {
                let item = digit(stroke)
                    .filter(|_| query.with(String::is_empty))
                    .and_then(|at| numbered.get(at));
                let Some(item) = item else { return false };
                runs.call(item.clone());
            }
        }
        true
    };
    let sized = modifier
        .unwrap_or_default()
        .size_in(None, Some(Dp(600.0)), None, None)
        .fill_max_width();
    let shape = Floating::Dialog.shape();
    let grounded = if blurs() {
        over_backdrop(sized, shape, shaded.unwrap_or(false))
    } else {
        sized.floating(Floating::Dialog)
    };
    boxed()
        .modifier(on_keys_first(grounded, hears))
        .children(move || {
            let (shown, run, placeholder) = (shown.clone(), run.clone(), placeholder.clone());
            floating_content(move || {
                let (shown, run, placeholder) = (shown.clone(), run.clone(), placeholder.clone());
                column().children(move || {
                    let placeholder = placeholder.clone();
                    row()
                        .modifier(
                            Modifier::new()
                                .fill_max_width()
                                .padding(room(20.0, 12.0, 16.0, 10.0)),
                        )
                        .item_spacing(Dp(12.0))
                        .cross_axis_alignment(CrossAxisAlignment::Center)
                        .children(move || {
                            icon(DittoIcons::SEARCH).size(Dp(20.0));
                            let mut style = Ditto::types().body;
                            style.font_size = Dp(16.0);
                            style.line_height = Some(Dp(24.0));
                            let placeholder = placeholder.clone();
                            typed_text(typing, query.get(), placeholder.clone(), |_| {})
                                .modifier(Modifier::new().weight(1.0))
                                .placeholder(placeholder)
                                .style(style)
                                .on_draft(move |draft: Option<String>| {
                                    if let Some(draft) = draft {
                                        query.set(draft);
                                        chosen.set_if_changed(0);
                                    }
                                })
                                .on_key(OnKey::new(|_| false));
                        });
                    if shown.is_empty() {
                        text(format!("{}.", Ditto::words().nothing_by_that_name()))
                            .modifier(Modifier::new().padding(room(20.0, 4.0, 20.0, 12.0)))
                            .color(Ditto::colors().on_surface_variant);
                    } else {
                        let (shown, run) = (shown.clone(), run.clone());
                        scroll_hints(scroll, move || {
                            let (shown, run) = (shown.clone(), run.clone());
                            lazy_column()
                                .modifier(
                                    Modifier::new()
                                        .fill_max_width()
                                        .padding_symmetric(Dp(8.0), Dp::ZERO),
                                )
                                .controller(list)
                                .viewport_controller(scroll.0)
                                .scrollbar_behavior(ScrollBarBehavior::Hidden)
                                .max_viewport_main(Dp(ROW.0 * ROWS as f64).to_px())
                                .items(shown.len(), move |at| {
                                    let item = shown[at].clone();
                                    let number =
                                        (blank && at < quickly && at <= 9).then_some((at + 1) % 10);
                                    let run = run.clone();
                                    column().children(move || {
                                        let (does, run) = (item.clone(), run.clone());
                                        search_row(
                                            item.clone(),
                                            query.get(),
                                            at == chosen.get(),
                                            move || {
                                                chosen.set_if_changed(at);
                                            },
                                            move || run.call(does.clone()),
                                        )
                                        .number_optional(number);
                                        if ruled && at + 1 == quickly {
                                            spacer().modifier(
                                                Modifier::new()
                                                    .padding_symmetric(Dp(12.0), Dp(3.0))
                                                    .fill_max_width()
                                                    .height(Dp(1.0))
                                                    .background(Ditto::colors().outline_variant),
                                            );
                                        }
                                    });
                                });
                        })
                        .modifier(Modifier::new().weight_with_fill(1.0, false));
                    }
                    if !Ditto::touch() {
                        key_legend();
                    }
                });
            });
        });
}

/// What its keys do, at its foot.
#[compost]
fn key_legend() {
    row()
        .modifier(
            Modifier::new()
                .fill_max_width()
                .padding(room(20.0, 10.0, 20.0, 14.0)),
        )
        .item_spacing(Dp(8.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(|| {
            let words = Ditto::words();
            let quiet = Ditto::colors().on_surface_variant;
            let caption = Ditto::types().caption;
            keycap("↑");
            keycap("↓");
            text(words.chooses()).style(caption).color(quiet);
            keycap("Enter");
            text(words.runs()).style(caption).color(quiet);
            spacer().modifier(Modifier::new().weight(1.0));
            keycap("Esc");
            text(words.closes()).style(caption).color(quiet);
        });
}

#[compost]
fn search_row(
    item: SearchItem,
    query: String,
    lit: bool,
    on_point: Callback,
    on_click: Callback,
    number: Option<usize>,
) {
    let colors = Ditto::colors();
    let (ink, quiet, ground) = if lit {
        let ink = colors.on_primary_container;
        (ink, ink, colors.primary_container)
    } else {
        (
            colors.on_surface,
            colors.on_surface_variant,
            Color::TRANSPARENT,
        )
    };
    let pointed = on_pointer(Modifier::new().fill_max_width().height(ROW), move |input| {
        let moved = (input.pointer_changes.iter())
            .any(|change| matches!(change.content, CursorEventContent::Moved(_)));
        if moved && inside(&input).is_some() {
            on_point.call();
        }
    });
    let look = Pressable::new(rounded(Dp(12.0))).ground(ground);
    row()
        .modifier(
            pressable(pointed, look, move || on_click.call()).padding_symmetric(Dp(12.0), Dp::ZERO),
        )
        .item_spacing(Dp(12.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            if let Some(number) = number {
                keycap(number.to_string());
            }
            if let Some(symbol) = item.icon {
                icon(symbol).size(Ditto::sizes().small_icon).tint(quiet);
            }
            text(item.name.clone())
                .spans(found(&item.name, &query))
                .modifier(Modifier::new().weight(1.0))
                .color(ink);
            for more in [&item.kind, &item.keys] {
                if !more.is_empty() {
                    text(more.clone())
                        .style(Ditto::types().caption)
                        .color(quiet);
                }
            }
        });
}

/// Which quick item a key runs: 1 the first, and 0 the tenth.
fn digit(stroke: &Stroke<'_>) -> Option<usize> {
    let PhysicalKey::Code(code) = stroke.event().physical_key else {
        return None;
    };
    let digits = [
        [KeyCode::Digit1, KeyCode::Numpad1],
        [KeyCode::Digit2, KeyCode::Numpad2],
        [KeyCode::Digit3, KeyCode::Numpad3],
        [KeyCode::Digit4, KeyCode::Numpad4],
        [KeyCode::Digit5, KeyCode::Numpad5],
        [KeyCode::Digit6, KeyCode::Numpad6],
        [KeyCode::Digit7, KeyCode::Numpad7],
        [KeyCode::Digit8, KeyCode::Numpad8],
        [KeyCode::Digit9, KeyCode::Numpad9],
        [KeyCode::Digit0, KeyCode::Numpad0],
    ];
    digits.iter().position(|codes| codes.contains(&code))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_run_more_stands_first_among_equals() {
        let items = ["Export", "Extrude"].map(|name| SearchItem::new(name, || {}));
        let names = |used: &str| -> Vec<_> {
            (ranked(&items, "ex", &self::used(used)).into_iter())
                .map(|item| item.name)
                .collect()
        };
        assert_eq!(names(""), ["Export", "Extrude"]);
        assert_eq!(names("3|Extrude\n1|Export"), ["Extrude", "Export"]);
    }

    #[test]
    fn another_word_finds_it_below_its_own_name() {
        let items = [
            SearchItem::new("Mirror", || {}).others(vec!["Flip".to_owned()]),
            SearchItem::new("Flip normals", || {}),
        ];
        let found = ranked(&items, "flip", &[]);
        assert_eq!(found[0].name, "Flip normals");
        assert_eq!(found[1].name, "Mirror");
    }
}
