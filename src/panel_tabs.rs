//! The heading of docked panels that share a place.

use compost_components::{
    bring_into_view::{BringIntoViewModifierExt as _, BringIntoViewRequester},
    md3::{modifier::ModifierExt as _, scrollable::remember_scroll_state},
};

use crate::{
    IconSize, MenuEntry, MenuItem, context_menu, icon_button,
    kit::*,
    lit_word::line_under,
    middle::middle_pressed,
    press::choosable,
    theme::{MEDIUM, SEMI_BOLD},
    tooltip,
};

/// One of several docked panels that share a place, or a thing one of them holds.
#[derive(Clone, PartialEq)]
pub struct PanelTab {
    /// What tells it apart.
    pub key: Key,
    /// The thing it shows, or else what it is.
    pub name: String,
    /// Its picture.
    pub icon: Option<Symbol>,
    /// Its tooltip.
    pub about: String,
    /// The most room its name has with its icon; without one it is never cut.
    pub most: Option<Dp>,
    /// What a right press on it offers, after Close where it closes.
    pub menu: Option<Handler<(), Vec<MenuEntry>>>,
    /// By its cross, a middle press, or its menu. None of the three where it stays.
    pub on_close: Option<Handler>,
}

impl PanelTab {
    /// A tab by its name.
    pub fn new(key: impl Into<Key>, name: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            name: name.into(),
            icon: None,
            about: String::new(),
            most: None,
            menu: None,
            on_close: None,
        }
    }

    /// Its picture.
    pub fn icon(mut self, icon: Symbol) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Its tooltip.
    pub fn about(mut self, about: impl Into<String>) -> Self {
        self.about = about.into();
        self
    }

    /// The most room its name has with its icon.
    pub fn most(mut self, most: Dp) -> Self {
        self.most = Some(most);
        self
    }

    /// What a right press on it offers, after Close where it closes.
    pub fn menu(mut self, menu: impl Fn() -> Vec<MenuEntry> + 'static) -> Self {
        self.menu = Some(Handler::new(move |()| menu()));
        self
    }

    /// Closes it.
    pub fn on_close(mut self, closes: impl Fn() + 'static) -> Self {
        self.on_close = Some(Handler::new(move |()| closes()));
        self
    }

    fn entries(&self) -> Vec<MenuEntry> {
        let own = self.menu.as_ref().map(|menu| menu.call(()));
        let mut entries = Vec::new();
        if let Some(on_close) = self.on_close.clone() {
            let close = MenuItem::new(Ditto::words().close(), move || on_close.call(()));
            entries.extend([close.into(), MenuEntry::Line]);
        }
        entries.extend(own.into_iter().flatten());
        entries
    }
}

/// # panel_tabs
///
/// The heading of docked panels that share a place: their names, of which the chosen one is lit with a line under it.
///
/// ## Parameters
///
/// - `tabs` — the panels.
/// - `chosen` — the one that shows.
/// - `on_choose` — takes the one pressed.
/// - `modifier` — layout around it.
/// - `word` — what kind of thing that one shows.
/// - `end` — its few small buttons.
#[compost]
pub fn panel_tabs(
    tabs: Vec<PanelTab>,
    chosen: Option<Key>,
    on_choose: CallbackWith<Key>,
    modifier: Option<Modifier>,
    #[prop(into)] word: Option<String>,
    end: Option<RenderSlot>,
) {
    panel_strip(move || {
        for tab in &tabs {
            let lit = chosen.as_ref() == Some(&tab.key);
            let (tab, listed) = (tab.clone(), tab.clone());
            key(tab.key.clone(), || {
                context_menu(
                    move || listed.entries(),
                    move || {
                        let own = tab.key.clone();
                        let closes = tab.on_close.clone();
                        let closes = closes.map(|closes| Callback::new(move || closes.call(())));
                        let look = Pressable::new(Shape::RECTANGLE).role(Role::Tab);
                        let heard = middle_pressed(Modifier::new(), closes);
                        let heard =
                            choosable(heard, look, lit, move || on_choose.call(own.clone()));
                        face(tab.name.clone(), lit, heard, false)
                            .symbol_optional(tab.icon)
                            .about(tab.about.clone())
                            .most_optional(tab.most)
                            .on_close_optional(closes);
                    },
                )
                .modifier(Modifier::new().fill_max_height());
            });
        }
    })
    .modifier_optional(modifier)
    .word_optional(word)
    .end_optional(end);
}

/// # panel_strip
///
/// The strip [`panel_tabs`] stands on, for a program whose tabs do more, as being dragged from dock to dock. It has no
/// ground of its own, and the tabs scroll where they have no room.
///
/// ## Parameters
///
/// - `tabs` — its [`panel_tab_face`]s.
/// - `modifier` — layout around it.
/// - `word` — what kind of thing the lit one shows.
/// - `end` — its few small buttons.
#[compost]
pub fn panel_strip(
    tabs: RenderSlot,
    modifier: Option<Modifier>,
    #[prop(into)] word: Option<String>,
    end: Option<RenderSlot>,
) {
    let word = word.unwrap_or_default();
    let tall = Dp(if Ditto::touch() { 48.0 } else { 34.0 });
    row()
        .modifier(
            modifier
                .unwrap_or_default()
                .height(tall)
                .padding(Padding::new(Dp(2.0), Dp::ZERO, Dp(6.0), Dp::ZERO)),
        )
        .item_spacing(Dp(2.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            let scroll = remember_scroll_state();
            row()
                .modifier(
                    Modifier::new()
                        .weight(1.0)
                        .horizontal_scroll(scroll.controller())
                        .semantics(SemanticsArgs {
                            role: Some(Role::TabList),
                            ..SemanticsArgs::default()
                        }),
                )
                .children_shared(tabs);
            if !word.is_empty() {
                text(word.clone())
                    .modifier(
                        Modifier::new()
                            .padding_symmetric(Dp(8.0), Dp::ZERO)
                            .size_in(None, Some(Dp(120.0)), None, None),
                    )
                    .style(Ditto::types().caption)
                    .color(Ditto::colors().on_surface_variant);
            }
            if let Some(end) = end {
                end.render();
            }
        });
}

/// # panel_tab_face
///
/// A panel's tab as it is drawn, for a [`panel_strip`]. It listens for no press but that of its cross: `modifier` does, and
/// it tells a screen reader which one is lit. As wide lit as not, so that choosing another moves nothing.
///
/// ## Parameters
///
/// - `name` — what it shows.
/// - `lit` — whether it is the one that shows.
/// - `modifier` — hears its presses.
/// - `icon` — its picture.
/// - `about` — its tooltip.
/// - `most` — the most room its name has with its icon.
/// - `on_close` — closes it, by its cross.
#[compost]
pub fn panel_tab_face(
    #[prop(into)] name: String,
    lit: bool,
    modifier: Option<Modifier>,
    icon: Option<Symbol>,
    #[prop(into)] about: Option<String>,
    most: Option<Dp>,
    on_close: Option<Callback>,
) {
    let heard = modifier.unwrap_or_default().semantics(SemanticsArgs {
        role: Some(Role::Tab),
        selected: Some(lit),
        ..SemanticsArgs::default()
    });
    face(name, lit, heard, true)
        .symbol_optional(icon)
        .about(about.unwrap_or_default())
        .most_optional(most)
        .on_close_optional(on_close);
}

/// One name of a heading's tabs, by itself: nothing but chosen.
#[compost]
pub(crate) fn panel_tab_item(name: String, lit: bool, on_choose: Callback) {
    let look = Pressable::new(Shape::RECTANGLE).role(Role::Tab);
    face(
        name,
        lit,
        choosable(Modifier::new(), look, lit, on_choose),
        false,
    );
}

/// Beside a tab's name.
pub(crate) const TAB_SIDE: Dp = Dp(10.0);

/// `watches` lights it under the pointer by itself, as nothing else does.
#[compost]
fn face(
    name: String,
    lit: bool,
    modifier: Modifier,
    watches: bool,
    symbol: Option<Symbol>,
    about: Option<String>,
    most: Option<Dp>,
    on_close: Option<Callback>,
) {
    let seen = remember(BringIntoViewRequester::new).get();
    let asks = seen.clone();
    launch(lit, async move {
        if lit {
            asks.bring_into_view().await;
        }
    });
    let source = remember(InteractionState::new);
    let mut stands = modifier.fill_max_height().bring_into_view_requester(seen);
    if watches && !lit {
        stands = stands.hoverable(source, true);
        if source.with(InteractionState::is_hovered) {
            stands = stands.background(Ditto::colors().state_hover);
        }
    }
    let stands = stands.padding_symmetric(TAB_SIDE, Dp::ZERO);
    tooltip(about.unwrap_or_default(), move || {
        let name = name.clone();
        boxed().modifier(stands.clone()).children(move || {
            let colors = Ditto::colors();
            let ink = if lit {
                colors.accent_text
            } else {
                colors.on_surface_variant
            };
            let label = TextStyle {
                font_weight: SEMI_BOLD,
                ..Ditto::types().label
            };
            let named = if Ditto::touch() {
                label
            } else {
                TextStyle {
                    font_size: Dp(12.0),
                    line_height: Some(Dp(16.0)),
                    ..label
                }
            };
            let name = name.clone();
            row()
                .modifier(
                    Modifier::new()
                        .align(Alignment::Center)
                        .size_in(None, most, None, None),
                )
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    if let Some(symbol) = symbol {
                        let end = Padding::new(Dp::ZERO, Dp::ZERO, Dp(6.0), Dp::ZERO);
                        icon(symbol)
                            .modifier(Modifier::new().padding(end))
                            .size(Ditto::sizes().small_icon)
                            .tint(ink);
                    }
                    // Cut only where there is a most: a share of the strip's endless room is none.
                    let room = if most.is_some() {
                        Modifier::new().weight_with_fill(1.0, false)
                    } else {
                        Modifier::new()
                    };
                    let shown = name.clone();
                    boxed().modifier(room).children(move || {
                        if !lit {
                            let unseen = Modifier::new()
                                .alpha(0.0)
                                .clear_and_set_semantics(SemanticsArgs::default());
                            text(shown.clone()).modifier(unseen).style(named);
                        }
                        let style = if lit {
                            named
                        } else {
                            TextStyle {
                                font_weight: MEDIUM,
                                ..named
                            }
                        };
                        text(shown.clone()).style(style).color(ink);
                    });
                    // Drawn 12 wide, and pressed in the room of a small button.
                    if let Some(on_close) = on_close {
                        let start = Padding::new(Dp(8.0), Dp::ZERO, Dp::ZERO, Dp::ZERO);
                        let side = Dp(12.0);
                        let says = Ditto::words().close_named(&name);
                        boxed()
                            .modifier(Modifier::new().padding(start).size(side, side))
                            .alignment(Alignment::Center)
                            .children(move || {
                                icon_button(DittoIcons::CLOSE, says.clone(), move || {
                                    on_close.call();
                                })
                                .modifier(Modifier::new().required_size(Dp(20.0), Dp(20.0)))
                                .size(IconSize::Small);
                            });
                    }
                });
            if lit {
                boxed()
                    .modifier(Modifier::new().match_parent_size())
                    .alignment(Alignment::BottomCenter)
                    .children(|| {
                        spacer().modifier(line_under(
                            Modifier::new(),
                            Ditto::colors().primary,
                            Dp::ZERO,
                        ));
                    });
            }
        });
    });
}
