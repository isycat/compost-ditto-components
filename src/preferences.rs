//! Every setting of a program.

use std::collections::HashMap;

use compost_components::{
    boxed::box_with_constraints,
    md3::{
        modifier::ModifierExt as _,
        scrollable::{ScrollState, remember_scroll_state},
    },
};
use compost_ui::{
    Constraint, FocusState, LayoutCoordinates, PxPosition, modifier::FocusModifierExt as _,
    provide_context,
};

use crate::{
    ButtonKind, Edge, Handler, IconSize, LabelColumn, Side, button,
    button::restore_button,
    field::match_score,
    icon_button,
    item_list::piece_shape,
    kit::*,
    looked_at, looking, middle_scroll, panel,
    press::choosable,
    property_row,
    property_row::{Narrow, narrow},
    property_rows, scroll_column,
    scroll_hints::fades_up,
    scrollbar, search_field,
    theme::MEDIUM,
    tooltip,
};

/// One setting: its name, a line of help, which its name's tooltip says, and the control that applies it at once.
#[derive(Clone, PartialEq)]
pub struct Setting {
    /// Its name.
    pub name: String,
    /// A line of help.
    pub about: String,
    /// Other words it is found by.
    pub others: Vec<String>,
    /// What the default is, while the setting is another.
    pub default: Option<String>,
    /// Goes back to the default.
    pub on_default: Option<Handler>,
    /// The name of the few settings of its section it stands with; the first of them has it above it.
    pub group: String,
    /// Help written out under it, in a line or two. Only where missing it can cost something, as what sends something away
    /// or deletes for good, or where the setting can't be filled in without it; all other help is `about`.
    pub note: String,
    /// All of its row, in place of its name, help and value: as a command's, whose keys, place and warning are one piece.
    /// Told whether the pointer is on it.
    pub row: Option<Handler<bool>>,
    /// The control.
    pub value: Handler,
}

impl Setting {
    /// A setting by its name, with the control `value` draws.
    pub fn new(name: impl Into<String>, value: impl Fn() + 'static) -> Self {
        Self {
            name: name.into(),
            about: String::new(),
            others: Vec::new(),
            default: None,
            on_default: None,
            group: String::new(),
            note: String::new(),
            row: None,
            value: Handler::new(move |()| value()),
        }
    }

    /// Help in the name's tooltip.
    pub fn about(mut self, about: impl Into<String>) -> Self {
        self.about = about.into();
        self
    }

    /// Help written out under it, only where missing it can cost something.
    pub fn note(mut self, note: impl Into<String>) -> Self {
        self.note = note.into();
        self
    }

    /// Other words it is found by.
    pub fn others(mut self, others: Vec<String>) -> Self {
        self.others = others;
        self
    }

    /// What the default is, and what goes back to it.
    pub fn changed(mut self, default: impl Into<String>, on_default: impl Fn() + 'static) -> Self {
        self.default = Some(default.into());
        self.on_default = Some(Handler::new(move |()| on_default()));
        self
    }

    /// The name of the few settings it stands with.
    pub fn group(mut self, group: impl Into<String>) -> Self {
        self.group = group.into();
        self
    }

    /// All of its row, told whether the pointer is on it.
    pub fn row(mut self, draws: impl Fn(bool) + 'static) -> Self {
        self.row = Some(Handler::new(draws));
        self
    }

    /// How well `query` finds it, best first: its words whole in the name, at the start of a word there, inside one, in
    /// its other words or its help, or only its letters in the name one after another; none where it does not.
    fn found_by(&self, query: &str) -> Option<FoundBy> {
        let query = query.trim();
        let (name, sought): (Vec<char>, Vec<char>) =
            (self.name.chars().collect(), query.chars().collect());
        let same = |a: char, b: char| a == b || a.to_lowercase().eq(b.to_lowercase());
        let word = |at: usize| name.get(at).is_some_and(|letter| letter.is_alphanumeric());
        let named = (0..(name.len() + 1).saturating_sub(sought.len()))
            .filter(|&at| (sought.iter().zip(&name[at..])).all(|(&a, &b)| same(a, b)))
            .map(|at| {
                if at > 0 && word(at - 1) {
                    FoundBy::Inside
                } else if word(at + sought.len()) {
                    FoundBy::WordStart
                } else {
                    FoundBy::Word
                }
            })
            .min();
        named.or_else(|| {
            if (self.others.iter())
                .chain([&self.about, &self.note])
                .any(|words| holds(words, query))
            {
                Some(FoundBy::OtherWords)
            } else {
                match_score(&self.name, query).map(|_| FoundBy::Letters)
            }
        })
    }
}

/// How a setting is found, the best first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum FoundBy {
    Word,
    WordStart,
    Inside,
    OtherWords,
    Letters,
}

/// The settings of `section` that `query` finds, best first, those of one group together; and how well the best is found.
fn hits_in(section: &SettingsSection, query: &str) -> Option<(Vec<Setting>, FoundBy)> {
    let mut groups: Vec<Vec<(&Setting, FoundBy)>> = Vec::new();
    for setting in &section.settings {
        let Some(by) = setting.found_by(query) else {
            continue;
        };
        match (groups.iter_mut()).find(|group| group[0].0.group == setting.group) {
            Some(group) => group.push((setting, by)),
            None => groups.push(vec![(setting, by)]),
        }
    }
    for group in &mut groups {
        group.sort_by_key(|(_, by)| *by);
    }
    groups.sort_by_key(|group| group[0].1);
    let best = groups.first()?[0].1;
    let hits = groups.into_iter().flatten();
    Some((hits.map(|(setting, _)| setting.clone()).collect(), best))
}

fn holds(words: &str, query: &str) -> bool {
    words.to_lowercase().contains(&query.to_lowercase())
}

/// Settings that belong together, and below them, where it has any, a list or table of the person's own. One without a
/// name, among others, has no heading and no place in the list of sections: the settings a page begins with.
#[derive(Clone, PartialEq)]
pub struct SettingsSection {
    /// Its name.
    pub name: String,
    /// Its settings.
    pub settings: Vec<Setting>,
    /// Whether its settings are things of one kind, as commands, each a piece on a ground of its own.
    pub list: bool,
    /// What stands at the end of its heading, as a button that adds to it.
    pub action: Option<Handler>,
    /// What its settings are for or how they are set, written out under its heading.
    pub note: String,
    /// The person's own list or table.
    pub more: Option<Handler>,
}

impl SettingsSection {
    /// These settings under a name of their own.
    pub fn new(name: impl Into<String>, settings: Vec<Setting>) -> Self {
        Self {
            name: name.into(),
            settings,
            list: false,
            action: None,
            note: String::new(),
            more: None,
        }
    }

    /// Has its settings each stand on a ground of its own.
    pub fn list(mut self) -> Self {
        self.list = true;
        self
    }

    /// What stands at the end of its heading.
    pub fn action(mut self, draws: impl Fn() + 'static) -> Self {
        self.action = Some(Handler::new(move |()| draws()));
        self
    }

    /// What its settings are for or how they are set.
    pub fn note(mut self, note: impl Into<String>) -> Self {
        self.note = note.into();
        self
    }

    /// The person's own list or table.
    pub fn more(mut self, draws: impl Fn() + 'static) -> Self {
        self.more = Some(Handler::new(move |()| draws()));
        self
    }
}

/// The settings of what is picked on a page of [`preferences`], as of a rule in a list: a flush panel at the page's right,
/// over its full height, headed by the picked thing's title and icon.
///
/// The page's column stays where it is. A press on anything but the panel and the picked piece of the page's
/// [`item_list`](crate::item_list()) ends the pick, and so does Escape.
#[derive(Clone, PartialEq)]
pub struct SettingsAside {
    /// What is picked.
    pub title: String,
    /// Ends the pick.
    pub on_close: Handler,
    /// Its icon.
    pub icon: Option<Symbol>,
    /// What stands at the end of its heading.
    pub actions: Option<Handler>,
    /// Its settings.
    pub content: Handler,
}

impl SettingsAside {
    /// The settings `content` of what is called `title`, until `on_close`.
    pub fn new(
        title: impl Into<String>,
        on_close: impl Fn() + 'static,
        content: impl Fn() + 'static,
    ) -> Self {
        Self {
            title: title.into(),
            on_close: Handler::new(move |()| on_close()),
            icon: None,
            actions: None,
            content: Handler::new(move |()| content()),
        }
    }

    /// Its icon.
    pub fn icon(mut self, icon: Symbol) -> Self {
        self.icon = Some(icon);
        self
    }

    /// What stands at the end of its heading.
    pub fn actions(mut self, draws: impl Fn() + 'static) -> Self {
        self.actions = Some(Handler::new(move |()| draws()));
        self
    }

    fn act(&self) {
        if let Some(actions) = &self.actions {
            actions.call(());
        }
    }
}

/// A page of [`preferences`].
#[derive(Clone, PartialEq)]
pub struct SettingsPage {
    /// What tells it apart.
    pub key: String,
    /// Its name.
    pub name: String,
    /// Its icon.
    pub icon: Symbol,
    /// Its sections.
    pub sections: Vec<SettingsSection>,
    /// Puts all of it back, by “Restore defaults” at its end, which is there only while something on it is `changed`; a list
    /// the person made has none.
    pub on_reset: Option<Handler>,
    /// Whether anything on it can be put back.
    pub changed: bool,
    /// What it holds, as its tooltip in the list says.
    pub about: String,
    /// The pages under it in the list, as a language's under Code.
    pub pages: Vec<SettingsPage>,
    /// What stays above its sections as they scroll, as a search of its own. What it is given draws nothing: what puts the
    /// page back stands at the page's end.
    pub top: Option<Handler<RenderSlot>>,
    /// All of the page, for one with a layout of its own in place of sections.
    pub content: Option<Handler<Modifier>>,
    /// The settings of what is picked on it, while something is.
    pub aside: Option<SettingsAside>,
}

impl SettingsPage {
    /// A page of these sections.
    pub fn new(
        key: impl Into<String>,
        name: impl Into<String>,
        icon: Symbol,
        sections: Vec<SettingsSection>,
    ) -> Self {
        let mut settings = sections.iter().flat_map(|section| &section.settings);
        let changed = settings.any(|setting| setting.default.is_some());
        Self {
            key: key.into(),
            name: name.into(),
            icon,
            sections,
            on_reset: None,
            changed,
            about: String::new(),
            pages: Vec::new(),
            top: None,
            content: None,
            aside: None,
        }
    }

    /// Puts all of it back.
    pub fn on_reset(mut self, resets: impl Fn() + 'static) -> Self {
        self.on_reset = Some(Handler::new(move |()| resets()));
        self
    }

    /// Whether anything on it can be put back, where its settings don't say.
    pub fn changed(mut self, changed: bool) -> Self {
        self.changed = changed;
        self
    }

    /// What it holds.
    pub fn about(mut self, about: impl Into<String>) -> Self {
        self.about = about.into();
        self
    }

    /// The pages under it in the list.
    pub fn pages(mut self, pages: Vec<SettingsPage>) -> Self {
        self.pages = pages;
        self
    }

    /// What stays above its sections, given the button that puts the page back.
    pub fn top(mut self, draws: impl Fn(RenderSlot) + 'static) -> Self {
        self.top = Some(Handler::new(draws));
        self
    }

    /// All of the page, laid out by the modifier it is given.
    pub fn content(mut self, draws: impl Fn(Modifier) + 'static) -> Self {
        self.content = Some(Handler::new(draws));
        self
    }

    /// The settings of what is picked on it.
    pub fn aside(mut self, aside: Option<SettingsAside>) -> Self {
        self.aside = aside;
        self
    }

    /// It, then every page under it, as the list shows them.
    pub fn with_pages(&self) -> Vec<&SettingsPage> {
        let under = self.pages.iter().flat_map(SettingsPage::with_pages);
        std::iter::once(self).chain(under).collect()
    }
}

const COLUMN: Dp = Dp(640.0);
/// The column of commands and of a page with a top of its own, as the one of keys: its rows hold four columns.
const WIDE_COLUMN: Dp = Dp(760.0);

/// All on a page has the same left and right edge, so one section of commands widens the others.
fn column_of(sections: &[SettingsSection]) -> Dp {
    if sections.iter().any(|section| section.list) {
        WIDE_COLUMN
    } else {
        COLUMN
    }
}

/// How wide the settings of what is picked on a page stand beside it.
const ASIDE: Dp = Dp(288.0);
/// How wide help written out under a setting is at most.
const NOTE: Dp = Dp(492.0);
/// Less than this and there is room for the list or a page, not both.
const NARROW: Dp = Dp(600.0);

/// Beside a page's column.
fn side() -> Dp {
    Dp(if narrow() { 16.0 } else { 28.0 })
}

/// Makes a field as wide as those of settings are: [`SETTING_WIDTH`] beside its name, and all of the width below it, under
/// 600 wide.
pub fn as_setting_wide(under: Modifier) -> Modifier {
    if narrow() {
        under.fill_max_width()
    } else {
        under.width(SETTING_WIDTH)
    }
}

/// How wide a page's names stand.
const SETTING_NAME: Dp = Dp(214.0);
/// How far in the list a page under another stands.
const NEST: f64 = 16.0;
/// Beside the rows of the list of pages, as wide as a [`scrollbar`]'s lane, which stands there.
const LIST_SIDE: Dp = Dp(12.0);

/// How wide a setting's field is on a page, close behind its name: a choice, a number, a slider.
pub const SETTING_WIDTH: Dp = Dp(280.0);

/// # preferences
///
/// Every setting of a program, in a tab of its own: its pages at the left with a search over them, the sections of the
/// open one under its name and the pages under it, which fold as another opens, and the page itself, in one column.
///
/// Everything applies at once. The pages every program has come first, in the same order. The search shows the matching
/// settings of every page together, those with its words in their names first.
///
/// Under 600 wide the list comes first and fills it, and a page opens in its place with a way back.
///
/// ## Parameters
///
/// - `pages` — the pages, one at the least.
/// - `open` — the key of the one that shows.
/// - `on_open` — takes the key of the one to show instead.
/// - `modifier` — layout around it.
/// - `foot` — small print under the pages.
/// - `query` — what is searched for, where the program says so.
/// - `on_query` — hears what is searched for.
/// - `listed` — whether the list is what shows under 600 wide, for a program that has the system's Back return to it, or
///   opens a page at once; without, the list shows until a page is chosen in it or `open` becomes another.
/// - `on_listed` — hears that change.
#[compost]
pub fn preferences(
    pages: Vec<SettingsPage>,
    #[prop(into)] open: String,
    on_open: CallbackWith<String>,
    modifier: Option<Modifier>,
    #[prop(into)] foot: Option<String>,
    #[prop(into)] query: Option<String>,
    on_query: Option<CallbackWith<String>>,
    listed: Option<bool>,
    on_listed: Option<CallbackWith<bool>>,
) {
    let typed = remember(String::new);
    let sought = query.unwrap_or_else(|| typed.get());
    let seek = CallbackWith::new(move |words: String| {
        typed.set(words.clone());
        if let Some(on_query) = on_query {
            on_query.call(words);
        }
    });
    let lists = remember(|| true);
    let list = CallbackWith::new(move |shown: bool| {
        lists.set(shown);
        if let Some(on_listed) = on_listed {
            on_listed.call(shown);
        }
    });
    let shows_list = listed.unwrap_or_else(|| lists.get());
    // Another page asked for from elsewhere is what is to be seen.
    let asked = remember(|| open.clone());
    let opened = open.clone();
    launch(open.clone(), async move {
        if asked.with(|asked| *asked != opened) && shows_list {
            list.call(false);
        }
        asked.set_if_changed(opened);
    });
    let foot = foot.unwrap_or_default();
    let every = pages.iter().flat_map(SettingsPage::with_pages);
    let every: Vec<SettingsPage> = every.cloned().collect();
    let page = (every.iter().find(|page| page.key == open))
        .unwrap_or(&pages[0])
        .clone();
    let searches = !sought.is_empty();
    // By page, so that each starts at its own top.
    let view = key((page.key.clone(), searches), PageView::remember);
    let phone_list = remember_scroll_state();
    let goes = Goes {
        page: page.key.clone(),
        searches,
        view,
        seek,
        on_open,
    };
    box_with_constraints(move |given: Constraint| {
        let (pages, every, page) = (pages.clone(), every.clone(), page.clone());
        let (goes, sought, foot) = (goes.clone(), sought.clone(), foot.clone());
        if (given.width.max).is_some_and(|most| most < NARROW.to_px()) {
            provide_context(Narrow, move || {
                if !shows_list {
                    phone_page(page, view, move || list.call(true));
                    return;
                }
                let enter = move |key: String| {
                    seek.call(String::new());
                    asked.set(key.clone());
                    on_open.call(key);
                    list.call(false);
                };
                let seeks = move |to| seek.call(to);
                phone_pages(pages, every, sought, view, phone_list, foot, seeks, enter);
            });
            return;
        }
        row()
            .modifier(Modifier::new().fill_max_size())
            .children(move || {
                let place = Modifier::new().weight(1.0).fill_max_height();
                page_list(pages.clone(), goes.clone(), sought.clone(), foot.clone());
                if searches {
                    let opens = move |key: String| {
                        seek.call(String::new());
                        on_open.call(key);
                    };
                    found(every.clone(), sought.clone(), view, place, opens);
                } else {
                    key(page.key.clone(), || {
                        page_and_aside(page.clone(), view, place)
                    });
                }
            });
    })
    .modifier(modifier.unwrap_or_default().fill_max_size());
}

/// The list of pages where it has all the room.
#[compost]
fn phone_pages(
    pages: Vec<SettingsPage>,
    every: Vec<SettingsPage>,
    sought: String,
    view: PageView,
    list: ScrollState,
    foot: String,
    on_seek: CallbackWith<String>,
    on_enter: CallbackWith<String>,
) {
    column()
        .modifier(Modifier::new().fill_max_size())
        .children(move || {
            let search = Ditto::words().search_settings();
            let seek = move |to: String| on_seek.call(to);
            let round = Padding::new(Dp(16.0), Dp(8.0), Dp(16.0), Dp(8.0));
            search_field(sought.clone(), seek, search)
                .modifier(Modifier::new().fill_max_width().padding(round));
            let enter = move |key: String| on_enter.call(key);
            if !sought.is_empty() {
                let place = Modifier::new().weight(1.0).fill_max_width();
                found(every.clone(), sought.clone(), view, place, enter);
                return;
            }
            let (pages, foot) = (pages.clone(), foot.clone());
            boxed()
                .modifier(Modifier::new().weight(1.0))
                .children(move || {
                    let (pages, foot) = (pages.clone(), foot.clone());
                    column()
                        .modifier(
                            middle_scroll(Modifier::new().fill_max_size(), list)
                                .vertical_scroll(list.controller())
                                .padding_symmetric(Dp(8.0), Dp::ZERO),
                        )
                        .children(move || {
                            phone_page_names(&pages, 0, on_enter);
                            if !foot.is_empty() {
                                text(foot.clone())
                                    .modifier(Modifier::new().padding_symmetric(Dp(16.0), Dp(8.0)))
                                    .style(Ditto::types().caption)
                                    .color(Ditto::colors().on_surface_variant)
                                    .lines(3);
                            }
                        });
                    scrollbar(list).modifier(Modifier::new().align(Alignment::CenterEnd));
                });
        });
}

fn phone_page_names(pages: &[SettingsPage], depth: usize, on_enter: CallbackWith<String>) {
    for page in pages {
        key(page.key.clone(), || {
            let own = page.key.clone();
            phone_page_name(page.name.clone(), page.icon, depth, move || {
                on_enter.call(own.clone());
            });
            phone_page_names(&page.pages, depth + 1, on_enter);
        });
    }
}

#[compost]
fn phone_page_name(name: String, symbol: Symbol, depth: usize, on_open: Callback) {
    let start = Dp(16.0 + 24.0 * depth as f64);
    let stands = Modifier::new().fill_max_width().height(Dp(56.0));
    let look = Pressable::new(rounded(Dp(12.0)));
    row()
        .modifier(
            pressable(stands, look, move || on_open.call()).padding(Padding::new(
                start,
                Dp::ZERO,
                Dp(16.0),
                Dp::ZERO,
            )),
        )
        .item_spacing(Dp(16.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            icon(symbol).size(Dp(20.0));
            let mut style = Ditto::types().body;
            style.font_size = Dp(16.0);
            style.line_height = Some(Dp(24.0));
            text(name.clone())
                .modifier(Modifier::new().weight(1.0))
                .style(style)
                .color(Ditto::colors().on_surface);
        });
}

/// A page where it took the list's place, and what is picked on it where that took the page's.
#[compost]
fn phone_page(page: SettingsPage, view: PageView, on_back: Callback) {
    let whole = Modifier::new().fill_max_size();
    let Some(aside) = page.aside.clone() else {
        column().modifier(whole).children(move || {
            head(page.name.clone(), move || on_back.call(), || {});
            let place = Modifier::new().weight(1.0).fill_max_width();
            key(page.key.clone(), || {
                page_body(page.clone(), view, place).headed(true);
            });
        });
        return;
    };
    let close = aside.on_close.clone();
    looking(
        true,
        move || close.call(()),
        move || {
            let aside = aside.clone();
            column()
                .modifier(looked_at(Modifier::new().fill_max_size()))
                .children(move || {
                    let (close, acts) = (aside.on_close.clone(), aside.clone());
                    head(
                        aside.title.clone(),
                        move || close.call(()),
                        move || acts.act(),
                    );
                    let content = aside.content.clone();
                    scroll_column(move || {
                        let content = content.clone();
                        property_rows(move || content.call(())).modifier(
                            Modifier::new()
                                .fill_max_width()
                                .padding_symmetric(Dp(16.0), Dp(10.0)),
                        );
                    })
                    .modifier(Modifier::new().weight(1.0));
                });
        },
    )
    .modifier(whole);
}

/// What stands over a page that took the list's place: the way back to it, its name, and what is done with all of it.
#[compost]
fn head(name: String, on_back: Callback, end: RenderSlot) {
    row()
        .modifier(
            Modifier::new()
                .fill_max_width()
                .height(Dp(56.0))
                .padding_symmetric(Dp(4.0), Dp::ZERO),
        )
        .item_spacing(Dp(4.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            let back = Ditto::words().back();
            icon_button(DittoIcons::ARROW_BACK, back, move || on_back.call()).size(IconSize::Tool);
            let mut style = Ditto::types().title;
            style.line_height = Some(Dp(24.0));
            style.font_weight = MEDIUM;
            text(name.clone())
                .modifier(Modifier::new().weight(1.0).semantics(a_heading()))
                .style(style)
                .color(Ditto::colors().on_surface);
            end.render();
        });
}

fn a_heading() -> SemanticsArgs {
    SemanticsArgs {
        role: Some(Role::Heading),
        ..SemanticsArgs::default()
    }
}

/// # settings_page_body
///
/// One page of settings by itself, as [`preferences`] shows it beside its list.
///
/// ## Parameters
///
/// - `page` — the page.
/// - `modifier` — layout around it.
#[compost]
pub fn settings_page_body(page: SettingsPage, modifier: Option<Modifier>) {
    page_and_aside(page, PageView::remember(), modifier.unwrap_or_default());
}

/// A page, and beside it the settings of what is picked on it.
#[compost]
fn page_and_aside(page: SettingsPage, view: PageView, modifier: Modifier) {
    let closes = page.aside.as_ref().map(|aside| aside.on_close.clone());
    let close = move || {
        if let Some(close) = &closes {
            close.call(());
        }
    };
    looking(page.aside.is_some(), close, move || {
        let page = page.clone();
        // Over the page, which keeps all its room: nothing in it moves as this comes and goes, not even under a press that
        // ends it.
        boxed()
            .modifier(Modifier::new().fill_max_size())
            .children(move || {
                let covered = if page.aside.is_some() {
                    ASIDE
                } else {
                    Dp::ZERO
                };
                page_body(page.clone(), view, Modifier::new().fill_max_size()).covered(covered);
                let Some(aside) = page.aside.clone() else {
                    return;
                };
                let stands = Modifier::new()
                    .align(Alignment::CenterEnd)
                    .width(ASIDE)
                    .fill_max_height()
                    .background(Ditto::colors().surface);
                let content = aside.content.clone();
                panel(aside.title.clone(), move || content.call(()))
                    .modifier(looked_at(stands))
                    .icon_optional(aside.icon)
                    .docked(Edge::Right)
                    .actions(move || aside.act());
            });
    })
    .modifier(modifier);
}

/// Where a page of settings stands: how far it is scrolled, and which of its sections has the keyboard.
#[derive(Clone, Copy, PartialEq)]
struct PageView {
    scroll: ScrollState,
    /// How far down each section begins.
    tops: State<HashMap<usize, f32>>,
    /// The section the keys are in.
    focused: State<Option<usize>>,
}

impl PageView {
    fn remember() -> Self {
        Self {
            scroll: remember_scroll_state(),
            tops: remember(HashMap::new),
            focused: remember(|| None),
        }
    }

    /// Which of so many sections the list marks: the focused control's, else the one scrolled to.
    fn in_view(self, sections: usize) -> usize {
        if let Some(focused) = self.focused.get().filter(|at| *at < sections) {
            return focused;
        }
        let at = self.scroll.value();
        // At the very end the last one is in view, however short it is.
        if at > 0.0 && at == self.scroll.max_value() {
            return sections.saturating_sub(1);
        }
        let begun = |section: &usize| {
            self.tops
                .with(|tops| tops.get(section).is_some_and(|top| *top <= at + 24.0))
        };
        (0..sections).rev().find(begun).unwrap_or(0)
    }
}

/// What the names in the list do.
#[derive(Clone, PartialEq)]
struct Goes {
    /// The page that shows.
    page: String,
    /// Whether something is searched for, and shows in its place.
    searches: bool,
    view: PageView,
    seek: CallbackWith<String>,
    on_open: CallbackWith<String>,
}

#[compost]
fn page_list(pages: Vec<SettingsPage>, goes: Goes, sought: String, foot: String) {
    column()
        .modifier(
            Modifier::new()
                .width(Dp(220.0))
                .fill_max_height()
                .background(Ditto::colors().surface_low)
                .padding(Padding::new(LIST_SIDE, Dp(16.0), Dp::ZERO, Dp(16.0))),
        )
        .children(move || {
            let seek = goes.seek;
            let search = Ditto::words().search_settings();
            search_field(sought.clone(), move |to| seek.call(to), search).modifier(
                Modifier::new().fill_max_width().padding(Padding::new(
                    Dp::ZERO,
                    Dp::ZERO,
                    LIST_SIDE,
                    Dp(10.0),
                )),
            );
            let (pages, goes) = (pages.clone(), goes.clone());
            boxed()
                .modifier(Modifier::new().weight(1.0))
                .children(move || {
                    let list = remember_scroll_state();
                    let (pages, goes) = (pages.clone(), goes.clone());
                    // The bar's lane is the room beside the rows, never over the lit one.
                    let beside = Padding::new(Dp::ZERO, Dp::ZERO, LIST_SIDE, Dp::ZERO);
                    column()
                        .modifier(
                            middle_scroll(Modifier::new().fill_max_size(), list)
                                .vertical_scroll(list.controller())
                                .padding(beside),
                        )
                        .item_spacing(Dp(2.0))
                        .children(move || page_names(&pages, &goes, 0));
                    scrollbar(list).modifier(Modifier::new().align(Alignment::CenterEnd));
                });
            if !foot.is_empty() {
                text(foot.clone())
                    .modifier(Modifier::new().padding(Padding::new(
                        Dp(10.0),
                        Dp(8.0),
                        Dp(10.0) + LIST_SIDE,
                        Dp::ZERO,
                    )))
                    .style(Ditto::types().caption)
                    .color(Ditto::colors().on_surface_variant)
                    .lines(3);
            }
        });
}

/// The names of `pages`, `depth` pages in, and of the sections of the one that shows.
fn page_names(pages: &[SettingsPage], goes: &Goes, depth: usize) {
    for page in pages {
        key(page.key.clone(), || {
            let (view, own) = (goes.view, page.key.clone());
            let (seek, on_open) = (goes.seek, goes.on_open);
            let on = goes.page == page.key && !goes.searches;
            page_name(page.clone(), on, depth, move || {
                seek.call(String::new());
                on_open.call(own.clone());
            });
            let sections = page.sections.len();
            if on && sections > 1 {
                let in_view = view.in_view(sections);
                let named = (page.sections.iter().enumerate())
                    .filter(|(_, section)| !section.name.is_empty());
                // While settings without a name are in view, the section after them is the one lit.
                let lit = (named.clone().map(|(at, _)| at)).find(|at| *at >= in_view);
                for (at, section) in named {
                    key(at, || {
                        section_name(section.name.clone(), Some(at) == lit, depth, move || {
                            view.focused.set(None);
                            let top = view.tops.with(|tops| tops.get(&at).copied());
                            view.scroll.animate_scroll_to(top.unwrap_or(0.0));
                        });
                    });
                }
            }
            if page.with_pages().iter().any(|page| page.key == goes.page) {
                page_names(&page.pages, goes, depth + 1);
            }
        });
    }
}

#[compost]
fn page_body(
    page: SettingsPage,
    view: PageView,
    modifier: Modifier,
    headed: Option<bool>,
    covered: Option<Dp>,
) {
    let under_head = headed.unwrap_or(false);
    if let Some(content) = &page.content {
        content.call(modifier);
        return;
    }
    column().modifier(modifier).children(move || {
        let topped = page.top.is_some();
        if let Some(top) = page.top.clone() {
            let above = Dp(if under_head { 4.0 } else { 20.0 });
            column()
                .modifier(
                    Modifier::new()
                        .padding(Padding::new(side(), above, side(), Dp::ZERO))
                        .size_in(None, Some(WIDE_COLUMN), None, None)
                        .fill_max_width(),
                )
                .children(move || top.call(RenderSlot::empty()));
        }
        // A page without sections keeps its name.
        let alone = (page.sections.len() == 1).then(|| page.name.clone());
        let called = page.name.clone();
        let headed = move |section: SettingsSection| {
            let name = match &alone {
                Some(page) if section.name.is_empty() => page.clone(),
                _ => section.name,
            };
            if name.is_empty() || under_head && name == called {
                return;
            }
            let action = section.action;
            heading(name).end(move || {
                if let Some(action) = &action {
                    action.call(());
                }
            });
        };
        let place = Modifier::new().weight(1.0);
        let (on_reset, changed) = (page.on_reset.clone(), page.changed);
        // The last setting has a little room of its own below it.
        let below = (page.sections.last()).is_some_and(|section| {
            section.more.is_none() && !section.list && !section.settings.is_empty()
        });
        settings_sections(view, place, page.sections.clone(), headed)
            .under_top(topped)
            .covered_optional(covered)
            .after(move || {
                let Some(on_reset) = on_reset.clone().filter(|_| changed) else {
                    return;
                };
                let room = Dp(16.0 - if below { setting_room().0 } else { 0.0 });
                let above = Padding::new(Dp::ZERO, room, Dp::ZERO, Dp::ZERO);
                restore_button(move || on_reset.call(()), narrow())
                    .modifier(Modifier::new().padding(above));
            });
    });
}

/// Sections one under another in a page's column, which `view` follows, each under its `heading`, between what stands
/// `before` and `after` them and scrolls with them. `under_top`, they scroll out of sight a little below what stands still
/// over them, fading out there rather than cut off. `covered` is how much of its right something lies over.
#[compost]
fn settings_sections(
    view: PageView,
    modifier: Modifier,
    sections: Vec<SettingsSection>,
    heading: CallbackWith<SettingsSection>,
    under_top: Option<bool>,
    covered: Option<Dp>,
    before: Option<RenderSlot>,
    after: Option<RenderSlot>,
) {
    boxed().modifier(modifier).children(move || {
        let sections = sections.clone();
        let mut stands = Modifier::new().fill_max_size();
        let mut gap = Dp::ZERO;
        let under_top = under_top.unwrap_or(false);
        if under_top {
            gap = UNDER_TOP;
            stands = stands.padding(Padding::new(Dp::ZERO, gap, Dp::ZERO, Dp::ZERO));
            stands = fades_up(stands, move || view.scroll.value());
        }
        let above = Dp(if narrow() { 10.0 } else { 20.0 } - gap.0);
        column()
            .modifier(
                middle_scroll(stands, view.scroll)
                    .vertical_scroll(view.scroll.controller())
                    .padding(Padding::new(side(), above, side(), Dp(20.0))),
            )
            .children(move || {
                let sections = sections.clone();
                provide_context(LabelColumn::remember(SETTING_NAME), move || {
                    if let Some(before) = before {
                        before.render();
                    }
                    let width = if under_top {
                        WIDE_COLUMN
                    } else {
                        column_of(&sections)
                    };
                    for (at, section) in sections.into_iter().enumerate() {
                        key(at, || {
                            settings_section(view, at, section, heading, width);
                        });
                    }
                    if let Some(after) = after {
                        after.render();
                    }
                });
            });
        let clear = Padding::new(Dp::ZERO, Dp::ZERO, covered.unwrap_or(Dp::ZERO), Dp::ZERO);
        scrollbar(view.scroll).modifier(Modifier::new().align(Alignment::CenterEnd).padding(clear));
    });
}

#[compost]
fn settings_section(
    view: PageView,
    at: usize,
    section: SettingsSection,
    heading: CallbackWith<SettingsSection>,
    width: Dp,
) {
    let above = Dp(match (at, narrow()) {
        (0, _) => 0.0,
        (_, true) => 17.0,
        (_, false) => 22.0,
    });
    let placed = Modifier::new()
        .size_in(None, Some(width), None, None)
        .fill_max_width()
        .padding(Padding::new(Dp::ZERO, above, Dp::ZERO, Dp::ZERO))
        .on_layout_coordinates(move |here: LayoutCoordinates| {
            let parent = here.parent_layout_coordinates().unwrap_or(here);
            let top = parent.local_position_of(here, PxPosition::ZERO).y.trunc();
            if view.tops.with(|tops| tops.get(&at) != Some(&top)) {
                view.tops.with_mut(|tops| tops.insert(at, top));
            }
        })
        .on_focus_changed(move |now: FocusState| {
            if now.has_focus() {
                view.focused.set_if_changed(Some(at));
            } else if view.focused.get() == Some(at) {
                view.focused.set(None);
            }
        });
    column().modifier(placed).children(move || {
        heading.call(section.clone());
        if !section.note.is_empty() {
            text(section.note.clone())
                .modifier(Modifier::new().size_in(None, Some(NOTE), None, None))
                .style(Ditto::types().caption)
                .color(Ditto::colors().on_surface_variant)
                .lines(4);
        }
        settings_of(&section);
        if let Some(more) = &section.more {
            more.call(());
        }
    });
}

/// Between a page's top, which stands still, and what scrolls below it.
const UNDER_TOP: Dp = Dp(8.0);

fn settings_of(section: &SettingsSection) {
    let settings = &section.settings;
    let group = |at: Option<usize>| Some(&settings.get(at?)?.group);
    for (at, setting) in settings.iter().enumerate() {
        let own = Some(&setting.group);
        let first = group(at.checked_sub(1)) != own;
        let last = group(Some(at + 1)) != own;
        key(at, || {
            if first && !setting.group.is_empty() {
                group_name(setting.group.clone(), at == 0);
            }
            if section.list {
                setting_piece(setting.clone(), first, last);
            } else {
                setting_row(setting.clone());
            }
        });
    }
}

#[compost]
fn group_name(name: String, begins: bool) {
    let above = Dp(if begins { 2.0 } else { 12.0 });
    text(name)
        .modifier(
            Modifier::new()
                .padding(Padding::new(Dp::ZERO, above, Dp::ZERO, Dp(4.0)))
                .semantics(a_heading()),
        )
        .style(Ditto::types().small)
        .color(Ditto::colors().primary);
}

/// Over and under each setting that has no ground of its own.
fn setting_room() -> Dp {
    Dp(if narrow() { 7.0 } else { 2.0 })
}

/// A setting as it stands on a page.
#[compost]
fn setting_row(setting: Setting) {
    let round = setting_room();
    column()
        .modifier(Modifier::new().padding_symmetric(Dp::ZERO, round))
        .children(move || {
            if let Some(row) = setting.row.clone() {
                column()
                    .modifier(Modifier::new().fill_max_width())
                    .children(move || row.call(false));
            } else {
                setting_line(setting.clone());
            }
            setting_note(setting.note.clone());
        });
}

#[compost]
fn setting_note(note: String) {
    if note.is_empty() {
        return;
    }
    text(note)
        .modifier(
            Modifier::new()
                .padding(Padding::new(Dp::ZERO, Dp(2.0), Dp::ZERO, Dp(4.0)))
                .size_in(None, Some(NOTE), None, None),
        )
        .style(Ditto::types().small)
        .color(Ditto::colors().on_surface_variant)
        .lines(4);
}

#[compost]
fn setting_line(setting: Setting) {
    let (value, back) = (setting.value, setting.on_default);
    property_row(setting.name, move || value.call(()))
        .changed_optional(setting.default)
        .on_back(move || {
            if let Some(back) = &back {
                back.call(());
            }
        })
        .tip(setting.about)
        .on_page(true);
}

/// A setting on a ground of its own, 2 from the next, as an item list's piece.
#[compost]
fn setting_piece(setting: Setting, first: bool, last: bool) {
    let source = remember(InteractionState::new);
    let pointed = source.with(InteractionState::is_hovered);
    let ground = if pointed {
        Ditto::colors().surface_high
    } else {
        Ditto::raised()
    };
    let under = Dp(if last { 0.0 } else { 2.0 });
    column()
        .modifier(
            Modifier::new()
                .fill_max_width()
                .padding(Padding::new(Dp::ZERO, Dp::ZERO, Dp::ZERO, under))
                .hoverable(source, true)
                .background_with_shape(ground, piece_shape(first, last, false))
                .padding_symmetric(Dp(12.0), Dp(6.0)),
        )
        .children(move || {
            if let Some(row) = &setting.row {
                row.call(pointed);
            } else {
                setting_line(setting.clone());
            }
            setting_note(setting.note.clone());
        });
}

#[compost]
fn found(
    pages: Vec<SettingsPage>,
    query: String,
    view: PageView,
    modifier: Modifier,
    on_open: CallbackWith<String>,
) {
    let mut found: Vec<(SettingsSection, FoundBy)> = (pages.iter())
        .flat_map(|page| page.sections.iter().map(move |section| (page, section)))
        .filter_map(|(page, section)| {
            let hits = hits_in(section, &query);
            let called = if section.name.is_empty() {
                &page.name
            } else {
                &section.name
            };
            // A table of the person's own has no settings to match: its section's name finds it.
            let more = (section.more.clone())
                .filter(|_| section.settings.is_empty() && holds(called, &query));
            let name = if section.name.is_empty() || page.sections.len() == 1 {
                page.name.clone()
            } else {
                let mut letters = section.name.chars();
                let first = letters.next().into_iter().flat_map(char::to_lowercase);
                let section: String = first.chain(letters).collect();
                format!("{}, {section}", page.name)
            };
            if hits.is_none() && more.is_none() {
                return None;
            }
            let (settings, by) = hits.unwrap_or((Vec::new(), FoundBy::Inside));
            let section = SettingsSection {
                name,
                settings,
                list: section.list,
                action: None,
                note: section.note.clone(),
                more,
            };
            Some((section, by))
        })
        .collect();
    found.sort_by_key(|(_, by)| *by);
    let found: Vec<SettingsSection> = found.into_iter().map(|(section, _)| section).collect();
    // A page with a layout of its own is opened, as nothing of it can be shown here.
    let whole: Vec<SettingsPage> = (pages.into_iter())
        .filter(|page| {
            page.content.is_some() && (holds(&page.name, &query) || holds(&page.about, &query))
        })
        .collect();
    let none = found.is_empty() && whole.is_empty();
    settings_sections(view, modifier, found, |section: SettingsSection| {
        heading(section.name);
    })
    .before(move || {
        if none {
            text(Ditto::words().nothing_by_that_name()).color(Ditto::colors().on_surface_variant);
        }
        for (at, page) in whole.iter().enumerate() {
            let page = page.clone();
            let under = Dp(if at + 1 == whole.len() { 14.0 } else { 2.0 });
            let below = Padding::new(Dp::ZERO, Dp::ZERO, Dp::ZERO, under);
            row()
                .modifier(Modifier::new().padding(below))
                .children(move || {
                    let own = page.key.clone();
                    button(page.name.clone(), move || on_open.call(own.clone()))
                        .kind(ButtonKind::Text)
                        .icon(page.icon);
                });
        }
    });
}

/// The name of a page or of a part of one.
#[compost]
fn heading(name: String, end: Option<RenderSlot>) {
    let wide = Modifier::new().fill_max_width();
    let below = |below: f64| Padding::new(Dp::ZERO, Dp::ZERO, Dp::ZERO, Dp(below));
    row()
        .modifier(if narrow() {
            wide.padding(below(9.0))
        } else {
            (wide.padding(below(6.0))).size_in(None, None, Some(Dp(32.0)), None)
        })
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            text(name.clone())
                .modifier(Modifier::new().weight(1.0).semantics(a_heading()))
                .style(Ditto::types().headline)
                .color(Ditto::colors().on_surface);
            if let Some(end) = end {
                end.render();
            }
        });
}

#[compost]
fn page_name(page: SettingsPage, on: bool, depth: usize, on_open: Callback) {
    tooltip(page.about.clone(), move || {
        let look = Pressable::new(rounded(Dp(8.0))).ground(if on {
            Ditto::colors().secondary_container
        } else {
            Color::TRANSPARENT
        });
        let stands = Modifier::new().fill_max_width().height(Ditto::sizes().row);
        let left = Dp(10.0 + NEST * depth as f64);
        let (name, symbol) = (page.name.clone(), page.icon);
        row()
            .modifier(
                choosable(stands, look, on, move || on_open.call()).padding(Padding::new(
                    left,
                    Dp::ZERO,
                    Dp(10.0),
                    Dp::ZERO,
                )),
            )
            .item_spacing(Dp(10.0))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .children(move || {
                icon(symbol).size(Ditto::sizes().small_icon);
                text(name.clone())
                    .style(Ditto::types().label)
                    .color(Ditto::colors().on_surface);
            });
    })
    .side(Side::Right);
}

/// Greyer than a page's name, until it is the one in view.
#[compost]
fn section_name(name: String, in_view: bool, depth: usize, on_go: Callback) {
    let height = Dp(if Ditto::touch() { 40.0 } else { 26.0 });
    let look = Pressable::new(rounded(Dp(8.0)));
    let stands = Modifier::new().fill_max_width().height(height);
    row()
        .modifier(
            choosable(stands, look, in_view, on_go).padding(Padding::new(
                Dp(23.0 + NEST * depth as f64),
                Dp::ZERO,
                Dp(10.0),
                Dp::ZERO,
            )),
        )
        .item_spacing(Dp(10.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            let colors = Ditto::colors();
            let (mark, ink) = if in_view {
                (colors.primary, colors.on_surface)
            } else {
                (
                    Color::TRANSPARENT,
                    colors.on_surface_variant.with_alpha(0.72),
                )
            };
            spacer().modifier(
                Modifier::new()
                    .width(Dp(3.0))
                    .height(Dp(14.0))
                    .background_with_shape(mark, rounded(Dp(2.0))),
            );
            text(name.clone()).style(Ditto::types().small).color(ink);
        });
}
