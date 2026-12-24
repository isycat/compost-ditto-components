//! Every setting of a program.

use std::collections::HashMap;

use compost_components::md3::{
    modifier::ModifierExt as _,
    scrollable::{ScrollState, remember_scroll_state},
};
use compost_ui::{
    FocusState, LayoutCoordinates, PxPosition, modifier::FocusModifierExt as _, provide_context,
};

use crate::{
    ButtonKind, Handler, LabelColumn, button, field::match_score, kit::*, press::choosable,
    property_row, scrollbar, search_field,
};

/// One setting: its name, a line of help, and the control that applies it at once.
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
            value: Handler::new(move |()| value()),
        }
    }

    /// A line of help.
    pub fn about(mut self, about: impl Into<String>) -> Self {
        self.about = about.into();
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

    fn is_found(&self, query: &str) -> bool {
        let query = query.trim_end();
        let holds = |text: &String| text.to_lowercase().contains(&query.to_lowercase());
        match_score(&self.name, query).is_some()
            || self.others.iter().any(holds)
            || holds(&self.about)
    }
}

/// Settings that belong together, and below them, where it has any, a list or table of the person's own.
#[derive(Clone, PartialEq)]
pub struct SettingsSection {
    /// Its name.
    pub name: String,
    /// Its settings.
    pub settings: Vec<Setting>,
    /// The person's own list or table.
    pub more: Option<Handler>,
}

impl SettingsSection {
    /// These settings under a name of their own.
    pub fn new(name: impl Into<String>, settings: Vec<Setting>) -> Self {
        Self {
            name: name.into(),
            settings,
            more: None,
        }
    }

    /// The person's own list or table.
    pub fn more(mut self, draws: impl Fn() + 'static) -> Self {
        self.more = Some(Handler::new(move |()| draws()));
        self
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
    /// Puts all of it back; a list the person made has none.
    pub on_reset: Option<Handler>,
}

impl SettingsPage {
    /// A page of these sections.
    pub fn new(
        key: impl Into<String>,
        name: impl Into<String>,
        icon: Symbol,
        sections: Vec<SettingsSection>,
    ) -> Self {
        Self {
            key: key.into(),
            name: name.into(),
            icon,
            sections,
            on_reset: None,
        }
    }

    /// Puts all of it back.
    pub fn on_reset(mut self, resets: impl Fn() + 'static) -> Self {
        self.on_reset = Some(Handler::new(move |()| resets()));
        self
    }
}

const COLUMN: Dp = Dp(760.0);

/// # preferences
///
/// Every setting of a program, in a tab of its own: its pages at the left with a search over them, the sections of the
/// open one under its name, and the page itself, in one column.
///
/// Everything applies at once. The pages every program has come first, in the same order. The search shows the matching
/// settings of every page together.
///
/// ## Parameters
///
/// - `pages` — the pages, one at the least.
/// - `open` — the key of the one that shows.
/// - `on_open` — takes the key of the one to show instead.
/// - `modifier` — layout around it.
/// - `foot` — small print under the pages.
#[compost]
pub fn preferences(
    pages: Vec<SettingsPage>,
    #[prop(into)] open: String,
    on_open: CallbackWith<String>,
    modifier: Option<Modifier>,
    #[prop(into)] foot: Option<String>,
) {
    let query = remember(String::new);
    let at = pages.iter().position(|page| page.key == open).unwrap_or(0);
    let page = pages[at].clone();
    let foot = foot.unwrap_or_default();
    row()
        .modifier(modifier.unwrap_or_default().fill_max_size())
        .children(move || {
            // By page, so that each starts at its own top.
            let (pages, page, foot) = (pages.clone(), page.clone(), foot.clone());
            let searches = query.with(|query| !query.is_empty());
            let view = PageView {
                scroll: key((page.key.clone(), searches), remember_scroll_state),
                tops: remember_with_key(page.key.clone(), HashMap::new),
                focused: remember_with_key(page.key.clone(), || None),
                last: page.sections.len().saturating_sub(1),
            };
            page_names(pages.clone(), at, query, foot, view, on_open);
            boxed()
                .modifier(Modifier::new().weight(1.0).fill_max_height())
                .children(move || {
                    let (pages, page) = (pages.clone(), page.clone());
                    column()
                        .modifier(
                            Modifier::new()
                                .fill_max_size()
                                .vertical_scroll(view.scroll.controller())
                                .padding_symmetric(Dp(28.0), Dp(20.0)),
                        )
                        .children(move || {
                            let (pages, page) = (pages.clone(), page.clone());
                            let names = LabelColumn::remember(Dp(200.0));
                            provide_context(names, move || {
                                if searches {
                                    found(pages.clone(), query.get());
                                } else {
                                    whole_page(page.clone(), view);
                                }
                            });
                        });
                    scrollbar(view.scroll).modifier(Modifier::new().align(Alignment::CenterEnd));
                });
        });
}

/// What is seen of a page.
#[derive(Clone, Copy, PartialEq)]
struct PageView {
    scroll: ScrollState,
    /// How far down each section begins.
    tops: State<HashMap<usize, f32>>,
    /// The section the keys are in.
    focused: State<Option<usize>>,
    last: usize,
}

impl PageView {
    fn in_view(self) -> usize {
        let at = self.scroll.value();
        self.focused.get().unwrap_or_else(|| {
            // At the very end the last one is in view, however short it is.
            if at > 0.0 && at == self.scroll.max_value() {
                return self.last;
            }
            let begun = |section: &usize| {
                self.tops
                    .with(|tops| tops.get(section).is_some_and(|top| *top <= at + 24.0))
            };
            (0..=self.last).rev().find(begun).unwrap_or(0)
        })
    }
}

#[compost]
fn page_names(
    pages: Vec<SettingsPage>,
    at: usize,
    query: State<String>,
    foot: String,
    view: PageView,
    on_open: CallbackWith<String>,
) {
    let names = remember_scroll_state();
    column()
        .modifier(
            Modifier::new()
                .width(Dp(220.0))
                .fill_max_height()
                .background(Ditto::colors().surface_low)
                .padding_symmetric(Dp(12.0), Dp(16.0)),
        )
        .children(move || {
            search_field(
                query.get(),
                move |typed| query.set(typed),
                Ditto::words().search_settings(),
            )
            .modifier(Modifier::new().fill_max_width().padding(Padding::new(
                Dp::ZERO,
                Dp::ZERO,
                Dp::ZERO,
                Dp(10.0),
            )));
            let pages = pages.clone();
            column()
                .modifier(
                    Modifier::new()
                        .weight(1.0)
                        .vertical_scroll(names.controller()),
                )
                .item_spacing(Dp(2.0))
                .children(move || {
                    for (index, page) in pages.iter().enumerate() {
                        let on = index == at && query.with(String::is_empty);
                        let own = page.key.clone();
                        key(page.key.clone(), || {
                            page_name(page.name.clone(), page.icon, on, move || {
                                query.set(String::new());
                                on_open.call(own.clone());
                            });
                            if on && page.sections.len() > 1 {
                                let in_view = view.in_view();
                                for (at, section) in page.sections.iter().enumerate() {
                                    key(at, || {
                                        section_name(
                                            section.name.clone(),
                                            at == in_view,
                                            move || {
                                                view.focused.set(None);
                                                let top =
                                                    view.tops.with(|tops| tops.get(&at).copied());
                                                view.scroll.animate_scroll_to(top.unwrap_or(0.0));
                                            },
                                        );
                                    });
                                }
                            }
                        });
                    }
                });
            if !foot.is_empty() {
                text(foot.clone())
                    .modifier(Modifier::new().padding(Padding::new(
                        Dp(10.0),
                        Dp(8.0),
                        Dp(10.0),
                        Dp::ZERO,
                    )))
                    .style(Ditto::types().caption)
                    .color(Ditto::colors().on_surface_variant)
                    .lines(3);
            }
        });
}

#[compost]
fn whole_page(page: SettingsPage, view: PageView) {
    let alone = page.sections.len() == 1;
    for (at, section) in page.sections.iter().enumerate() {
        let resets = page.on_reset.clone().filter(|_| at == 0);
        let changed = (page.sections.iter())
            .flat_map(|section| &section.settings)
            .any(|setting| setting.default.is_some());
        let name = if alone && section.name.is_empty() {
            page.name.clone()
        } else {
            section.name.clone()
        };
        let section = section.clone();
        let top = if at == 0 { 0.0 } else { 22.0 };
        let placed = Modifier::new()
            .size_in(None, Some(COLUMN), None, None)
            .fill_max_width()
            .padding(Padding::new(Dp::ZERO, Dp(top), Dp::ZERO, Dp::ZERO))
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
        key(at, || {
            column().modifier(placed).children(move || {
                let resets = resets.clone();
                heading(name.clone()).end(move || {
                    if let Some(on_reset) = resets.clone() {
                        button(Ditto::words().reset_page(), move || on_reset.call(()))
                            .kind(ButtonKind::Text)
                            .icon(DittoIcons::UNDO)
                            .enabled(changed);
                    }
                });
                for (at, setting) in section.settings.iter().enumerate() {
                    key(at, || {
                        setting_row(setting.clone());
                    });
                }
                if let Some(more) = &section.more {
                    more.call(());
                }
            });
        });
    }
}

#[compost]
fn found(pages: Vec<SettingsPage>, query: String) {
    let found: Vec<(String, Vec<Setting>)> = (pages.iter())
        .flat_map(|page| page.sections.iter().map(move |section| (page, section)))
        .filter_map(|(page, section)| {
            let hits: Vec<_> = (section.settings.iter())
                .filter(|setting| setting.is_found(&query))
                .cloned()
                .collect();
            let name = if section.name.is_empty() || page.sections.len() == 1 {
                page.name.clone()
            } else {
                let mut letters = section.name.chars();
                let first = letters.next().into_iter().flat_map(char::to_lowercase);
                let section: String = first.chain(letters).collect();
                format!("{}, {section}", page.name)
            };
            (!hits.is_empty()).then_some((name, hits))
        })
        .collect();
    if found.is_empty() {
        text(Ditto::words().nothing_by_that_name()).color(Ditto::colors().on_surface_variant);
    }
    for (at, (name, settings)) in found.into_iter().enumerate() {
        let top = if at == 0 { 0.0 } else { 22.0 };
        key(name.clone(), || {
            column()
                .modifier(
                    Modifier::new()
                        .size_in(None, Some(COLUMN), None, None)
                        .fill_max_width()
                        .padding(Padding::new(Dp::ZERO, Dp(top), Dp::ZERO, Dp::ZERO)),
                )
                .children(move || {
                    heading(name.clone());
                    for setting in &settings {
                        key(setting.name.clone(), || {
                            setting_row(setting.clone());
                        });
                    }
                });
        });
    }
}

#[compost]
fn setting_row(setting: Setting) {
    boxed()
        .modifier(Modifier::new().padding_symmetric(Dp::ZERO, Dp(4.0)))
        .children(move || {
            let (value, back) = (setting.value.clone(), setting.on_default.clone());
            property_row(setting.name.clone(), move || value.call(()))
                .changed_optional(setting.default.clone())
                .on_back(move || {
                    if let Some(back) = &back {
                        back.call(());
                    }
                })
                .about(setting.about.clone());
        });
}

/// The name of a page or of a part of one.
#[compost]
fn heading(name: String, end: Option<RenderSlot>) {
    row()
        .modifier(
            Modifier::new()
                .fill_max_width()
                .padding(Padding::new(Dp::ZERO, Dp::ZERO, Dp::ZERO, Dp(6.0)))
                .height(Dp(32.0)),
        )
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            text(name.clone())
                .modifier(Modifier::new().weight(1.0).semantics(SemanticsArgs {
                    role: Some(Role::Heading),
                    ..SemanticsArgs::default()
                }))
                .style(Ditto::types().headline)
                .color(Ditto::colors().on_surface);
            if let Some(end) = end {
                end.render();
            }
        });
}

#[compost]
fn page_name(name: String, symbol: Symbol, on: bool, on_open: Callback) {
    let look = Pressable::new(rounded(Dp(8.0))).ground(if on {
        Ditto::colors().secondary_container
    } else {
        Color::TRANSPARENT
    });
    let stands = Modifier::new().fill_max_width().height(Ditto::sizes().row);
    row()
        .modifier(choosable(stands, look, on, on_open).padding_symmetric(Dp(10.0), Dp::ZERO))
        .item_spacing(Dp(10.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            icon(symbol).size(Ditto::sizes().small_icon);
            text(name.clone())
                .style(Ditto::types().label)
                .color(Ditto::colors().on_surface);
        });
}

/// Greyer than a page's name, until it is the one in view.
#[compost]
fn section_name(name: String, in_view: bool, on_go: Callback) {
    let height = Dp(if Ditto::touch() { 40.0 } else { 26.0 });
    let look = Pressable::new(rounded(Dp(8.0)));
    let stands = Modifier::new().fill_max_width().height(height);
    row()
        .modifier(
            choosable(stands, look, in_view, on_go).padding(Padding::new(
                Dp(23.0),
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
