//! The one box that finds and runs anything.

use std::rc::Rc;

use compost_components::md3::{
    lazy_list::{lazy_column, remember_lazy_list_state},
    scrollable::ScrollBarBehavior,
    text::TextSpan,
    text_input::{TextInputValue, basic_text_field},
};
use compost_foundation::pointer_gestures::{TapHandlers, detect_double_tap_gestures};
use compost_ui::{
    PxPosition,
    modifier::FocusModifierExt as _,
    provide_context,
    winit::keyboard::{KeyCode, PhysicalKey},
    with_frame_time,
};

use crate::{
    Handler, PointerMoves,
    drawing::Shade,
    field::{found, marked, match_score},
    floating_content, key_sequence, keycap,
    keycap::caps_of,
    keycaps,
    kit::*,
    middle_scroll, scroll_hints,
    theme::BOLD,
    typed::typed_in,
};

/// One thing [`quick_search`] finds and runs: a command, whose name starts with its verb, or a thing, file or setting. In
/// code a kind has a mark for an icon, as in the suggestions, both in the icon's colour.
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
    /// Quieter words after its name that say where it lives, as a file's directory.
    pub detail: String,
    /// What Enter does to it, where it is not run: “opens”.
    pub verb: String,
    /// In code, in place of an icon: a letter on a tile of the icon's colour.
    pub mark: String,
    /// The colour of its icon or mark, where it has one of its own.
    pub icon_color: Option<Color>,
    /// Where the letters it was found by begin in its name, in bytes, for a program that matches by rules of its own.
    pub matched: Option<Vec<usize>>,
    /// How deep it lies in what is listed as a tree.
    pub depth: usize,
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
            detail: String::new(),
            verb: String::new(),
            mark: String::new(),
            icon_color: None,
            matched: None,
            depth: 0,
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

    /// Quieter words after its name.
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = detail.into();
        self
    }

    /// What Enter does to it, where it is not run.
    pub fn verb(mut self, verb: impl Into<String>) -> Self {
        self.verb = verb.into();
        self
    }

    /// In code, in place of an icon: a letter on a tile of the icon's colour.
    pub fn mark(mut self, mark: impl Into<String>) -> Self {
        self.mark = mark.into();
        self
    }

    /// The colour of its icon or mark.
    pub fn icon_color(mut self, color: Color) -> Self {
        self.icon_color = Some(color);
        self
    }

    /// Where the letters it was found by begin in its name, in bytes.
    pub fn matched(mut self, matched: Vec<usize>) -> Self {
        self.matched = Some(matched);
        self
    }

    /// How deep it lies in what is listed as a tree.
    pub fn depth(mut self, depth: usize) -> Self {
        self.depth = depth;
        self
    }

    /// The letters it was found by: those the program says, or those of `query`.
    fn letters(&self, query: &str, color: Color) -> Vec<TextSpan> {
        let Some(letters) = &self.matched else {
            return found(&self.name, query, color);
        };
        let letter = |&at: &usize| {
            let letter = self.name.get(at..)?.chars().next()?;
            Some(at..at + letter.len_utf8())
        };
        marked(letters.iter().filter_map(letter), color)
    }
}

/// What a [`quick_search`] has typed and which of what it finds is chosen, for a program to read and set: one whose own
/// search goes on after a letter is typed, or that opens on one of its things.
#[derive(Clone, PartialEq)]
pub struct SearchState {
    typed: State<TextInputValue>,
    chosen: State<usize>,
    first: Handler<String, usize>,
}

impl SearchState {
    /// Keeps it for as long as what calls this stands. The `query` it opens with is selected where `selected`, for typing
    /// over, and `first` says which of what a text finds is chosen as it is typed.
    pub fn remember(
        query: impl Into<String>,
        selected: bool,
        first: impl Fn(String) -> usize + 'static,
    ) -> Self {
        Self {
            typed: remember(|| {
                let query = query.into();
                let end = query.len();
                TextInputValue::new(query, if selected { 0 } else { end }..end)
            }),
            chosen: remember(|| 0),
            first: remember(|| Handler::new(first)).get(),
        }
    }

    /// What is typed.
    pub fn query(&self) -> String {
        self.typed.with(|typed| typed.text.to_string())
    }

    /// Which of what it finds is chosen.
    pub fn chosen(&self) -> usize {
        self.chosen.get()
    }

    /// Chooses the one `at` this place of what it finds.
    pub fn choose(&self, at: usize) {
        self.chosen.set_if_changed(at);
    }

    fn write(&self, text: TextInputValue) {
        let other = self.typed.with(|typed| typed.text != text.text);
        self.typed.set(text);
        if other {
            self.choose(self.first.call(self.query()));
        }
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
/// - `shades` — darkens the window behind it a little, as over text, and never over a view.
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
    let quick = quick.unwrap_or_default();
    let first = quick.clone();
    let finds = move |query: String| {
        let others = items.iter().filter(|item| !first.contains(item));
        if query.trim().is_empty() {
            return others.cloned().collect();
        }
        let all: Vec<_> = first.iter().chain(others).cloned().collect();
        let used = used.map_or_else(Vec::new, |used| used.0.get());
        ranked(&all, &query, &used)
    };
    quick_search_by(finds, on_close)
        .modifier_optional(modifier)
        .quick(quick)
        .used_optional(used)
        .placeholder_optional(placeholder)
        .shades_optional(shades);
}

/// # quick_search_by
///
/// [`quick_search`] for a program with an index of its own.
///
/// ## Parameters
///
/// - `find` — gives what a query finds, best first, and what stands under the `quick` ones where it is blank.
/// - `on_close` — closes it.
/// - `modifier` — layout around the window it lies over.
/// - `quick` — stand first while nothing is typed, and run by their number, 1 to 9 and then 0.
/// - `used` — is told of what is run.
/// - `placeholder` — what it says while it is empty.
/// - `shades` — darkens the window behind it a little, as over text, and never over a view.
/// - `query` — typed already as it opens.
/// - `state` — what is typed and chosen, for a program to hold.
/// - `nothing` — what it says where a query finds nothing.
/// - `tag` — marks its field for tests.
/// - `on_preview_key` — hears each key it has no use for, before its field does.
#[compost]
pub fn quick_search_by(
    find: CallbackWith<String, Vec<SearchItem>>,
    on_close: Callback,
    modifier: Option<Modifier>,
    quick: Option<Vec<SearchItem>>,
    used: Option<SearchUse>,
    #[prop(into)] placeholder: Option<String>,
    shades: Option<bool>,
    #[prop(into)] query: Option<String>,
    state: Option<SearchState>,
    nothing: Option<CallbackWith<String, String>>,
    #[prop(into)] tag: Option<String>,
    on_preview_key: Option<CallbackWith<KeyEvent, bool>>,
) {
    let own = SearchState::remember(query.unwrap_or_default(), false, |_| 0);
    let state = state.unwrap_or(own);
    let nothing = nothing.unwrap_or_else(|| {
        let words = Ditto::words().nothing_by_that_name();
        CallbackWith::new(move |_| format!("{words}."))
    });
    let scrim = Ditto::colors().scrim;
    let shade = if shades.unwrap_or(false) {
        scrim.with_alpha(scrim.a / 2.0)
    } else {
        Color::TRANSPARENT
    };
    let above = Dp(if Ditto::touch() { 16.0 } else { 80.0 });
    let placeholder = placeholder.unwrap_or_else(|| Ditto::words().search_everything());
    let quick = quick.unwrap_or_default();
    let closes = CallbackWith::new(move |_: PxPosition| on_close.call());
    let stands = modifier
        .unwrap_or_default()
        .fill_max_size()
        .background(shade)
        .pointer_input_once(move |mut scope| async move {
            let handlers = TapHandlers {
                on_tap: Some(closes),
                on_double_tap: None,
            };
            detect_double_tap_gestures(&mut scope, handlers).await;
        })
        .padding(Padding::new(Dp(16.0), above, Dp(16.0), Dp(16.0)));
    boxed()
        .modifier(stands)
        .alignment(Alignment::TopCenter)
        .children(move || {
            let taken = Modifier::new().pointer_input_once(|mut scope| async move {
                detect_double_tap_gestures(&mut scope, TapHandlers::default()).await;
            });
            provide_context(Shade(shade), || {
                quick_search_box(move |query| find.call(query), on_close, placeholder.clone())
                    .modifier(taken)
                    .quick(quick.clone())
                    .used_optional(used)
                    .state(state.clone())
                    .nothing(move |query| nothing.call(query))
                    .tag_optional(tag.clone())
                    .on_preview_key_optional(on_preview_key);
            });
        });
}

const ROW: Dp = Dp(36.0);
const ROWS: usize = 14;
/// The room over the first row and under the last.
const ABOVE: Dp = Dp(6.0);
const UNDER: Dp = Dp(8.0);
/// The least of the column of kinds.
const KIND: Dp = Dp(72.0);

#[compost]
pub(crate) fn quick_search_box(
    find: CallbackWith<String, Vec<SearchItem>>,
    on_close: Callback,
    placeholder: String,
    modifier: Option<Modifier>,
    quick: Option<Vec<SearchItem>>,
    used: Option<SearchUse>,
    state: Option<SearchState>,
    nothing: Option<CallbackWith<String, String>>,
    tag: Option<String>,
    on_preview_key: Option<CallbackWith<KeyEvent, bool>>,
) {
    let own = SearchState::remember("", false, |_| 0);
    let state = state.unwrap_or(own);
    let query = state.query();
    let quick = quick.unwrap_or_default();
    let quickly = quick.len();
    let blank = query.trim().is_empty();
    let first = quick.clone();
    let finds = move |query: String| -> Rc<[SearchItem]> {
        let blank = query.trim().is_empty();
        let first = if blank { first.as_slice() } else { &[] };
        first
            .iter()
            .cloned()
            .chain(find.call(query.clone()))
            .collect()
    };
    let shown = finds(query.clone());
    let list = remember_lazy_list_state();
    let mouse = PointerMoves::remember();
    let keys = remember(FocusRequester::new).get();
    launch((), async move { keys.request_focus() });
    let count = shown.len();
    let at = state.chosen();
    launch((at, count, query.clone()), async move {
        if count == 0 {
            return;
        }
        // Once what is found now is laid out: the last text may have found fewer.
        while list.total_items_count() != count || list.visible_items().is_empty() {
            with_frame_time(|_| ()).await;
        }
        let seen = list.visible_items();
        // Without the room above and under the rows, where they show too as they are scrolled.
        let above = ABOVE.to_pixels_f32();
        let room = list.viewport_end_offset() - UNDER.to_pixels_f32();
        let row = seen.iter().find(|it| it.index == at);
        let first = seen.iter().find(|it| it.offset >= above);
        if row.is_some_and(|row| row.offset >= above && row.offset + row.size <= room) {
        } else if at < first.unwrap_or(&seen[0]).index {
            list.scroll_to_item_offset(at, -above);
        } else {
            let row = row.unwrap_or(&seen[seen.len() - 1]);
            list.scroll_to_item_offset(at, row.size - room);
        }
    });

    let run = Handler::new(move |item: SearchItem| {
        if let Some(used) = used {
            used.note(&item.key);
        }
        on_close.call();
        item.run.call(());
    });
    let (runs, rows, numbered) = (run.clone(), shown.clone(), quick);
    let (now, asked) = (state.clone(), query.clone());
    let hears = move |event: &KeyEvent| {
        if !event.is_key_down() {
            return false;
        }
        // What the text finds as it is now: keys come faster than frames where a view is slow, and what is shown is the
        // last frame's.
        let current = || {
            if now.query() == asked {
                rows.clone()
            } else {
                finds(now.query())
            }
        };
        let at = now.chosen();
        match event.named() {
            Some(NamedKey::ArrowDown) => {
                if let count @ 1.. = current().len() {
                    now.choose((at + 1) % count);
                }
            }
            Some(NamedKey::ArrowUp) => {
                if let count @ 1.. = current().len() {
                    now.choose((at + count - 1) % count);
                }
            }
            Some(NamedKey::PageDown) => {
                now.choose((at + ROWS).min(current().len().saturating_sub(1)));
            }
            Some(NamedKey::PageUp) => now.choose(at.saturating_sub(ROWS)),
            Some(NamedKey::Enter) => {
                if let Some(item) = current().get(at) {
                    runs.call(item.clone());
                }
            }
            Some(NamedKey::Escape) => {
                if now.query().is_empty() {
                    on_close.call();
                } else {
                    now.write(TextInputValue::default());
                }
            }
            _ => {
                let item = digit(event)
                    .filter(|_| now.query().is_empty())
                    .and_then(|at| numbered.get(at));
                let Some(item) = item else {
                    return on_preview_key.is_some_and(|hears| hears.call(event.clone()));
                };
                runs.call(item.clone());
            }
        }
        true
    };
    let chosen = state.chosen;
    let sized = modifier
        .unwrap_or_default()
        .size_in(None, Some(Dp(600.0)), None, None)
        .fill_max_width()
        .then(mouse.over());
    boxed()
        .modifier(sized.floating(Floating::Dialog).on_preview_key_event(hears))
        .children(move || {
            let (query, tag, state) = (query.clone(), tag.clone(), state.clone());
            let (shown, run, placeholder) = (shown.clone(), run.clone(), placeholder.clone());
            floating_content(move || {
                let (query, tag, state) = (query.clone(), tag.clone(), state.clone());
                let (shown, run, placeholder) = (shown.clone(), run.clone(), placeholder.clone());
                column().children(move || {
                    let (placeholder, tag, state) =
                        (placeholder.clone(), tag.clone(), state.clone());
                    row()
                        .modifier(
                            Modifier::new()
                                .fill_max_width()
                                .height(Dp(56.0))
                                .padding_symmetric(Dp(20.0), Dp::ZERO),
                        )
                        .item_spacing(Dp(12.0))
                        .cross_axis_alignment(CrossAxisAlignment::Center)
                        .children(move || {
                            icon(DittoIcons::SEARCH).size(Dp(20.0));
                            let (placeholder, tag, state) =
                                (placeholder.clone(), tag.clone(), state.clone());
                            boxed()
                                .modifier(Modifier::new().weight(1.0))
                                .children(move || {
                                    let style = TextStyle {
                                        font_size: Dp(16.0),
                                        line_height: Some(Dp(24.0)),
                                        ..Ditto::types().body
                                    };
                                    let colors = Ditto::colors();
                                    let value = state.typed.get();
                                    if value.text.is_empty() {
                                        text(placeholder.clone())
                                            .style(style)
                                            .color(colors.on_surface_variant);
                                    }
                                    let labelled = SemanticsArgs {
                                        test_tag: tag.clone(),
                                        ..SemanticsArgs::labelled(placeholder.clone())
                                    };
                                    let hears = state.clone();
                                    basic_text_field(value, move |to| hears.write(to))
                                        .modifier(
                                            typed_in()
                                                .fill_max_width()
                                                .focus_requester(keys)
                                                .semantics(labelled),
                                        )
                                        .style(style)
                                        .color(colors.on_surface)
                                        .single_line(true)
                                        .cursor_color(colors.primary);
                                });
                        });
                    search_line();
                    if shown.is_empty() {
                        let says = nothing.map(|nothing| nothing.call(query.clone()));
                        text(says.unwrap_or_default())
                            .modifier(Modifier::new().padding_symmetric(Dp(20.0), Dp(12.0)))
                            .color(Ditto::colors().on_surface_variant);
                    } else {
                        let (shown, run) = (shown.clone(), run.clone());
                        let query = query.clone();
                        // Names stand in one column: one with no icon keeps the room where others have theirs.
                        let iconed =
                            (shown.iter()).any(|item| item.icon.is_some() || !item.mark.is_empty());
                        scroll_hints(list, move || {
                            let (shown, run) = (shown.clone(), run.clone());
                            let query = query.clone();
                            lazy_column()
                                .modifier(
                                    middle_scroll(Modifier::new().fill_max_width(), list)
                                        .padding_symmetric(Dp(8.0), Dp::ZERO),
                                )
                                .content_padding_values(Padding::new(
                                    Dp::ZERO,
                                    ABOVE,
                                    Dp::ZERO,
                                    UNDER,
                                ))
                                .state(list)
                                .scrollbar_behavior(ScrollBarBehavior::Hidden)
                                .max_viewport_main(
                                    (Dp(ROW.0 * ROWS as f64) + ABOVE + UNDER).to_px(),
                                )
                                .items(shown.len(), move |at| {
                                    let item = shown[at].clone();
                                    let number =
                                        (blank && at < quickly && at <= 9).then_some((at + 1) % 10);
                                    let numbered = blank && at < quickly;
                                    let (run, query) = (run.clone(), query.clone());
                                    column().children(move || {
                                        let (does, run) = (item.clone(), run.clone());
                                        search_row(
                                            item.clone(),
                                            query.clone(),
                                            at == chosen.get(),
                                            iconed,
                                            mouse,
                                            move || {
                                                chosen.set_if_changed(at);
                                            },
                                            move || run.call(does.clone()),
                                        )
                                        .number_optional(number);
                                        if numbered && at + 1 == quickly && at + 1 < count {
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
                        search_line();
                        let verb = shown.get(chosen.get()).map(|item| item.verb.clone());
                        let verb = verb.filter(|verb| !verb.is_empty());
                        row()
                            .modifier(Modifier::new().fill_max_width().padding(Padding::new(
                                Dp(20.0),
                                Dp(10.0),
                                Dp(20.0),
                                Dp(12.0),
                            )))
                            .item_spacing(Dp(18.0))
                            .cross_axis_alignment(CrossAxisAlignment::Center)
                            .children(move || {
                                let words = Ditto::words();
                                let keys = |keys: &[&str]| {
                                    keys.iter().map(|&key| key.to_owned()).collect()
                                };
                                search_keys(words.chooses(), keys(&["↑", "↓"]));
                                search_keys(
                                    verb.clone().unwrap_or_else(|| words.runs()),
                                    keys(&["Enter"]),
                                );
                                search_keys(words.closes(), keys(&["Esc"]));
                            });
                    }
                });
            });
        });
}

/// Under the field, and over the keys at the foot.
#[compost]
fn search_line() {
    spacer().modifier(
        Modifier::new()
            .fill_max_width()
            .height(Dp(1.0))
            .background(Ditto::colors().outline_variant),
    );
}

/// What `keys` do here.
#[compost]
fn search_keys(does: String, keys: Vec<String>) {
    row()
        .item_spacing(Dp(6.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            keycaps(keys.clone());
            text(does.clone())
                .style(Ditto::types().caption)
                .color(Ditto::colors().on_surface_variant);
        });
}

#[compost]
fn search_row(
    item: SearchItem,
    query: String,
    lit: bool,
    iconed: bool,
    mouse: PointerMoves,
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
    let pointed = Modifier::new()
        .fill_max_width()
        .height(ROW)
        .then(mouse.row(on_point));
    let look = Pressable::new(rounded(Dp(12.0))).ground(ground);
    row()
        .modifier(
            pressable(pointed, look, move || on_click.call()).padding(Padding::new(
                Dp(12.0 + 16.0 * item.depth as f64),
                Dp::ZERO,
                Dp(12.0),
                Dp::ZERO,
            )),
        )
        .item_spacing(Dp(12.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            if let Some(number) = number {
                keycap(number.to_string());
            }
            let tint = item.icon_color.unwrap_or(quiet);
            if !item.mark.is_empty() {
                let mark = item.mark.clone();
                let tile = Modifier::new()
                    .size(Dp(16.0), Dp(16.0))
                    .background_with_shape(tint.with_alpha(0.22), rounded(Dp(4.0)));
                boxed()
                    .modifier(tile)
                    .alignment(Alignment::Center)
                    .children(move || {
                        let style = TextStyle {
                            font_size: Dp(10.0),
                            line_height: Some(Dp(12.0)),
                            font_weight: BOLD,
                            ..Ditto::types().caption
                        };
                        text(mark.clone()).style(style).color(tint);
                    });
            } else if let Some(symbol) = item.icon {
                icon(symbol).size(Ditto::sizes().small_icon).tint(tint);
            } else if iconed {
                let side = Ditto::sizes().small_icon;
                spacer().modifier(Modifier::new().size(side, side));
            }
            let (name, detail) = (item.name.clone(), item.detail.clone());
            let letters = item.letters(&query, Ditto::colors().primary);
            row()
                .modifier(Modifier::new().weight(1.0))
                .item_spacing(Dp(10.0))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    let place = Modifier::new().weight_with_fill(1.0, false);
                    text(name.clone())
                        .spans(letters.clone())
                        .modifier(place.clone())
                        .color(ink);
                    if !detail.is_empty() {
                        text(detail.clone())
                            .modifier(place)
                            .style(Ditto::types().caption)
                            .color(quiet);
                    }
                });
            if !item.keys.is_empty() && !Ditto::touch() {
                key_sequence(caps_of(&item.keys));
            }
            // In a column of their own, so that the keys end alike.
            if !item.kind.is_empty() {
                let kind = item.kind.clone();
                boxed()
                    .modifier(Modifier::new().size_in(Some(KIND), None, None, None))
                    .alignment(Alignment::CenterEnd)
                    .children(move || {
                        text(kind.clone())
                            .style(Ditto::types().caption)
                            .color(quiet);
                    });
            }
        });
}

/// Which quick item a key runs: 1 the first, and 0 the tenth.
fn digit(event: &KeyEvent) -> Option<usize> {
    let PhysicalKey::Code(code) = event.event().physical_key else {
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
        let items = ["Export", "Extend"].map(|name| SearchItem::new(name, || {}));
        let names = |used: &str| -> Vec<_> {
            (ranked(&items, "ex", &self::used(used)).into_iter())
                .map(|item| item.name)
                .collect()
        };
        assert_eq!(names(""), ["Export", "Extend"]);
        assert_eq!(names("3|Extend\n1|Export"), ["Extend", "Export"]);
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
