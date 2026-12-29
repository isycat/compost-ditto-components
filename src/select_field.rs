//! One choice from a list.

use compost_foundation::modifier::ClickableArgs;
use compost_ui::{
    PointerEventPass,
    modifier::{CursorModifierExt as _, FocusModifierExt as _},
    winit::window::CursorIcon,
};

use crate::{
    Along, Handler, MenuEntry, MenuItem, Side,
    field::{match_score, search_field, with_reason},
    frame::{Ring, field_frame},
    kit::*,
    layers::layer,
    menu::{ALL_DRAWN, menu_body, widest_of},
    place::{Beside, PanelAround},
};

/// One of a [`select_field`]'s options.
#[derive(Clone, PartialEq)]
pub struct Pickable<T> {
    /// What it stands for.
    pub value: T,
    /// Its name.
    pub name: String,
    /// Its picture.
    pub icon: Option<Symbol>,
    /// More of it, at the right.
    pub detail: String,
    /// Heads those that share it, in the order they come.
    pub group: String,
    /// What it looks like, where that says more than an icon: a line's style, a swatch.
    pub picture: Option<Handler>,
    /// Its name in its own face, for a font.
    pub font: Option<&'static str>,
    /// Whether it can be chosen.
    pub enabled: bool,
    /// A line stands over it in the list: where a group without a name begins.
    pub line: bool,
    /// A colour the icon has of its own, as a kind of file's.
    pub icon_color: Option<Color>,
    /// Stands at its row's end in the list, as a cloud beside a font that is not on this computer yet, with what it means.
    pub end: Option<(Symbol, String)>,
    /// Heard as its row comes into view, so that a long list reads only what is seen of it: a font, for its name in its own
    /// face.
    pub on_shown: Option<Handler>,
    /// How many there are of it, straight after its name in the list.
    pub count: Option<usize>,
    /// What it is for, said as the pointer rests on its row.
    pub(crate) tip: String,
}

impl<T> Pickable<T> {
    /// `value`, by its `name`.
    pub fn new(value: T, name: impl Into<String>) -> Self {
        Self {
            value,
            name: name.into(),
            icon: None,
            detail: String::new(),
            group: String::new(),
            picture: None,
            font: None,
            enabled: true,
            line: false,
            icon_color: None,
            end: None,
            on_shown: None,
            count: None,
            tip: String::new(),
        }
    }

    /// Its picture.
    pub fn icon(mut self, icon: Symbol) -> Self {
        self.icon = Some(icon);
        self
    }

    /// More of it, at the right.
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = detail.into();
        self
    }

    /// What it stands under.
    pub fn group(mut self, group: impl Into<String>) -> Self {
        self.group = group.into();
        self
    }

    /// What it looks like.
    pub fn picture(mut self, draws: impl Fn() + 'static) -> Self {
        self.picture = Some(Handler::new(move |()| draws()));
        self
    }

    /// Its name in a face of its own.
    pub fn font(mut self, family: &'static str) -> Self {
        self.font = Some(family);
        self
    }

    /// Whether it can be chosen.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// With a line over it in the list, where a group without a name begins.
    pub fn line(mut self) -> Self {
        self.line = true;
        self
    }

    /// A colour the icon has of its own.
    pub fn icon_color(mut self, color: Color) -> Self {
        self.icon_color = Some(color);
        self
    }

    /// Stands at its row's end in the list, and `tip` says what it means.
    pub fn end(mut self, end: Symbol, tip: impl Into<String>) -> Self {
        self.end = Some((end, tip.into()));
        self
    }

    /// Heard as its row comes into view.
    pub fn on_shown(mut self, hears: impl Fn() + 'static) -> Self {
        self.on_shown = Some(Handler::new(move |()| hears()));
        self
    }

    /// How many there are of it.
    pub fn count(mut self, count: usize) -> Self {
        self.count = Some(count);
        self
    }
}

const MOST_UNSEARCHED: usize = 12;

/// How wide a list with filters is at least, so that chips stand several to a line.
const FILTERED: Dp = Dp(344.0);

/// # select_field
///
/// One choice from a list, for three or more that don't fit side by side.
///
/// Up and Down change it without opening, letters jump to a match, and past twelve options a search stands over them.
///
/// ## Parameters
///
/// - `options` — what there is to choose.
/// - `chosen` — the one that stands; none where nothing is, or the things chosen disagree.
/// - `on_choose` — takes the one chosen.
/// - `name` — what it is called, for who cannot see its label.
/// - `modifier` — layout around it.
/// - `placeholder` — what shows where nothing is chosen.
/// - `enabled` — whether it can be opened.
/// - `error` — what is wrong with the one that stands.
/// - `on_preview` — hears the option lit while the list is open, to show it before it is chosen, and none as it closes
///   without a choice.
/// - `search` — what its search says is searched.
/// - `actions` — stand last, after a line: New, Load from file….
/// - `symbol` — stands before what is chosen, whichever it is, to say what it is a choice of.
/// - `filters` — stand between the search and the list, one under another, to narrow it by more than its words: chips for
///   the kinds of font, a switch for those on this computer.
/// - `passes` — which options the filters let into the list; the field knows them all.
/// - `warns` — stands on amber with a warning's icon, as where something has to be chosen before the work can go on.
#[compost]
pub fn select_field<T: Clone + PartialEq + 'static>(
    options: Vec<Pickable<T>>,
    #[prop(into)] chosen: crate::Shared<T>,
    on_choose: CallbackWith<T>,
    #[prop(into)] name: String,
    modifier: Option<Modifier>,
    #[prop(into)] placeholder: Option<String>,
    enabled: Option<bool>,
    #[prop(into)] error: Option<String>,
    on_preview: Option<CallbackWith<Option<T>>>,
    #[prop(into)] search: Option<String>,
    actions: Option<Vec<MenuItem>>,
    symbol: Option<Symbol>,
    filters: Option<RenderSlot>,
    passes: Option<CallbackWith<T, bool>>,
    warns: Option<bool>,
) {
    let warns = warns.unwrap_or(false);
    let chosen = chosen.same();
    let at = chosen
        .as_ref()
        .and_then(|chosen| options.iter().position(|option| option.value == *chosen));
    let now = at.map(|at| options[at].clone());
    let search = search.unwrap_or_else(|| Ditto::words().search());
    let actions = actions.unwrap_or_default();
    let listed = options.clone();
    let opened = Handler::new(move |opened: Opened| {
        select_menu(
            listed.clone(),
            on_choose,
            search.clone(),
            actions.clone(),
            opened,
        )
        .chosen_optional(chosen.clone())
        .on_preview_optional(on_preview)
        .filters_optional(filters)
        .passes_optional(passes);
    });
    let keyed = move |event: KeyEvent| {
        let count = options.len();
        let can = |&index: &usize| options[index].enabled;
        let to = match (event.named(), event.character()) {
            (Some(NamedKey::ArrowDown), _) => (at.map_or(0, |at| at + 1)..count).find(can),
            (Some(NamedKey::ArrowUp), _) => (0..at.unwrap_or(0)).rev().find(can),
            (None, Some(letter)) => {
                let letter = letter.to_lowercase().to_string();
                (0..count)
                    .map(|on| (at.map_or(0, |at| at + 1) + on) % count)
                    .filter(|&index| options[index].name.to_lowercase().starts_with(&letter))
                    .find(can)
            }
            _ => return false,
        };
        if let Some(to) = to {
            on_choose.call(options[to].value.clone());
        }
        true
    };
    let shown = now.as_ref().map(|now| now.name.clone()).unwrap_or_default();
    let colors = Ditto::colors();
    let ink = if warns {
        colors.on_warning_container
    } else if let Some(now) = &now {
        let own = now.icon_color.filter(|_| symbol.is_none());
        own.unwrap_or(colors.on_surface)
    } else {
        colors.on_surface_variant
    };
    let symbol = if warns {
        Some(DittoIcons::WARNING)
    } else {
        symbol.or(now.as_ref().and_then(|now| now.icon))
    };
    pressed_field(name, shown, opened)
        .modifier(modifier.unwrap_or_default())
        .enabled(enabled.unwrap_or(true))
        .error_optional(error)
        .symbol_optional(symbol)
        .symbol_ink(ink)
        .ground_optional(warns.then_some(colors.warning_container))
        .ground_ink(colors.on_warning_container)
        .picture_optional(now.as_ref().and_then(|now| now.picture.clone()))
        .font_optional(now.as_ref().and_then(|now| now.font))
        .placeholder(placeholder.unwrap_or_default())
        .on_key(keyed);
}

#[compost]
fn select_menu<T: Clone + PartialEq + 'static>(
    options: Vec<Pickable<T>>,
    on_choose: CallbackWith<T>,
    search: String,
    actions: Vec<MenuItem>,
    opened: Opened,
    chosen: Option<T>,
    on_preview: Option<CallbackWith<Option<T>>>,
    filters: Option<RenderSlot>,
    passes: Option<CallbackWith<T, bool>>,
) {
    let close = opened.close;
    let query = remember(String::new);
    let asked = query.get();
    let blank = asked.trim().is_empty();
    let searched = filters.is_some() || options.len() > MOST_UNSEARCHED;
    let matching = {
        let options = options.clone();
        move || {
            let mut all = options.clone();
            all.retain(|option| passes.is_none_or(|passes| passes.call(option.value.clone())));
            ranked(&all, &query.get(), |option| &option.name)
        }
    };
    let shown = matching();
    let mut entries = Vec::new();
    let mut group = String::new();
    for option in &shown {
        if option.line && blank {
            entries.push(MenuEntry::Line);
        }
        if blank && option.group != group {
            group.clone_from(&option.group);
            if !group.is_empty() {
                entries.push(MenuEntry::Heading(group.clone().into()));
            }
        }
        let value = option.value.clone();
        let mut item = MenuItem::new(option.name.clone(), move || on_choose.call(value.clone()))
            .keys(option.detail.clone())
            .checked(chosen.as_ref() == Some(&option.value))
            .enabled(option.enabled)
            .detail(
                option
                    .count
                    .map(|count| count.to_string())
                    .unwrap_or_default(),
            )
            .about(option.tip.clone());
        item.icon_color = option.icon_color;
        item.end.clone_from(&option.end);
        item.on_shown.clone_from(&option.on_shown);
        item.icon = option.icon;
        item.picture.clone_from(&option.picture);
        item.font = option.font;
        if let Some(on_preview) = on_preview {
            let value = option.value.clone();
            item = item.on_lit(move || on_preview.call(Some(value.clone())));
        }
        entries.push(item.into());
    }
    if shown.is_empty() {
        entries.push(MenuEntry::Heading(
            Ditto::words().nothing_by_that_name().into(),
        ));
    }
    if !actions.is_empty() {
        entries.push(MenuEntry::Line);
        entries.extend(actions.into_iter().map(MenuEntry::from));
    }
    let at = entries
        .iter()
        .position(|entry| matches!(entry, MenuEntry::Item(item) if item.checked));
    let focus = remember(FocusRequester::new).get();
    launch((), async move {
        if !searched {
            focus.request_focus();
        }
    });
    let finder = remember(FocusRequester::new).get();
    // As wide as all of them ask for, whatever is found among them.
    let widest = remember(|| {
        if entries.len() > ALL_DRAWN {
            widest_of(&entries).0
        } else {
            0.0
        }
    })
    .get();
    let filtered = if filters.is_some() { FILTERED.0 } else { 0.0 };
    let least = Dp(opened.width.0.max(widest).max(filtered));
    let body = menu_body(entries, close)
        .modifier(Modifier::new().focus_requester(focus))
        .least(least)
        .most(12)
        .lit_optional(if blank { at } else { Some(0) })
        .asked(asked.clone())
        .on_leave(move || {
            if let Some(on_preview) = on_preview {
                on_preview.call(None);
            }
            close.call();
        });
    if searched {
        body.head(move |taken: CallbackWith<KeyEvent, bool>| {
            let (asked, matching) = (asked.clone(), matching.clone());
            let keyed = move |event: KeyEvent| {
                // Enter may come before what was typed is drawn: it takes what the words find now, not what the last
                // frame listed.
                if !event.is_key_down()
                    || !event.is(NamedKey::Enter)
                    || query.with(|now| *now == asked)
                {
                    return taken.call(event);
                }
                if let Some(first) = matching().first().filter(|first| first.enabled) {
                    close.call();
                    on_choose.call(first.value.clone());
                }
                true
            };
            search_field(query.get(), move |asked| query.set(asked), search.clone())
                .modifier(
                    Modifier::new()
                        .fill_max_width()
                        .padding(Padding::new(Dp::ZERO, Dp::ZERO, Dp::ZERO, Dp(4.0)))
                        .focus_requester(finder),
                )
                .on_key(keyed)
                .focused(true);
            if let Some(filters) = filters {
                column()
                    .modifier(
                        Modifier::new()
                            .fill_max_width()
                            .padding_symmetric(Dp(8.0), Dp(4.0))
                            .pointer_input_once(move |mut scope| async move {
                                // A press on one leaves the keys with the search.
                                loop {
                                    let event =
                                        scope.await_pointer_event(PointerEventPass::Final).await;
                                    if event.is_cancelled() {
                                        return;
                                    }
                                    if event.is_release() {
                                        finder.request_focus();
                                    }
                                }
                            }),
                    )
                    .item_spacing(Dp(6.0))
                    .children_shared(filters);
            }
        });
    }
}

/// Those of `all` whose name has the letters of `query`, best first, or all without a query.
pub(crate) fn ranked<T: Clone>(all: &[T], query: &str, name: impl Fn(&T) -> &str) -> Vec<T> {
    if query.trim().is_empty() {
        return all.to_vec();
    }
    let mut found: Vec<(i32, &T)> = all
        .iter()
        .filter_map(|one| Some((match_score(name(one), query)?, one)))
        .collect();
    found.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    found.into_iter().map(|(_, one)| one.clone()).collect()
}

/// What a [`pressed_field`] opens, told how wide the field is and what closes it.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Opened {
    pub width: Dp,
    pub close: Callback,
}

/// A field that is pressed rather than typed in, with what it opens under it: it has the arrow, and the ring while that
/// is open. `ground` fills the whole field, its text then in `ground_ink`, or black or white on it, whichever reads.
/// `symbol_ink` is the icon's, where it is of the value chosen: then as small as the arrow. `on_press` hears a press in place
/// of opening something.
#[compost]
pub(crate) fn pressed_field(
    name: String,
    value: String,
    opened: Handler<Opened>,
    modifier: Option<Modifier>,
    enabled: Option<bool>,
    error: Option<String>,
    symbol: Option<Symbol>,
    picture: Option<Handler>,
    font: Option<&'static str>,
    placeholder: Option<String>,
    arrow: Option<bool>,
    on_key: Option<CallbackWith<KeyEvent, bool>>,
    trail: Option<RenderSlot>,
    ground: Option<Color>,
    side: Option<Side>,
    gap: Option<Dp>,
    symbol_ink: Option<Color>,
    ground_ink: Option<Color>,
    on_press: Option<Callback>,
) {
    let enabled = enabled.unwrap_or(true);
    let arrow = arrow.unwrap_or(true);
    let open = remember(|| false);
    let width = remember(|| 0.0_f32);
    let source = remember(InteractionState::new);
    let focus = remember(FocusRequester::new).get();
    let wrong = error.is_some();
    let ink = ground.map(|ground| {
        let reads = if ground.luminance() > 0.35 {
            Color::BLACK
        } else {
            Color::WHITE
        };
        ground_ink.unwrap_or(reads)
    });
    let close = Callback::new(move || {
        open.set_if_changed(false);
    });
    let side = side.unwrap_or(Side::Below);
    let place = Beside::new(side, Along::Start, gap.unwrap_or(Dp(4.0)).into())
        .clear(PanelAround::here().filter(|_| side == Side::Left));
    let said = placeholder.unwrap_or_default();
    with_reason(move || {
        let (name, value, said) = (name.clone(), value.clone(), said.clone());
        let (on_key, opened, picture) = (on_key, opened.clone(), picture.clone());
        boxed().children(move || {
            let on_key = on_key;
            let mut heard = Modifier::new()
                .fill_max_width()
                .on_layout_size_changed(move |size: PxSize| {
                    let across = size.width.to_f32();
                    width.set_if_changed(across);
                })
                .semantics(SemanticsArgs {
                    label: Some(name.clone()),
                    state_description: Some(value.clone()),
                    ..SemanticsArgs::default()
                })
                .on_key_event(move |event| {
                    event.is_key_down()
                        && !open.get()
                        && on_key
                            .as_ref()
                            .is_some_and(|on_key| on_key.call(event.clone()))
                });
            if enabled {
                heard = heard.hover_cursor_icon(CursorIcon::Pointer);
                if on_press.is_none() {
                    heard = menu_trigger(heard, open.get());
                }
            }
            let heard = heard.clickable(ClickableArgs {
                on_click: Callback::new(move || {
                    if let Some(on_press) = on_press {
                        on_press.call();
                    } else if open.get() {
                        close.call();
                    } else {
                        open.set(true);
                    }
                }),
                enabled,
                role: Some(if on_press.is_some() {
                    Role::Button
                } else {
                    Role::ComboBox
                }),
                interaction_state: Some(source),
                focus_requester: Some(focus),
                ..ClickableArgs::default()
            });
            let quiet = Ditto::colors().on_surface_variant;
            let ring = Ring::of(
                wrong,
                open.get() || focus.is_focus_visible(),
                source.with(InteractionState::is_hovered),
            );
            let (value, said, picture) = (value.clone(), said.clone(), picture.clone());
            field_frame(ring, move || {
                let empty = value.is_empty();
                let words = if !empty {
                    value.clone()
                } else if !said.is_empty() {
                    said.clone()
                } else {
                    Ditto::words().mixed()
                };
                let mut style = Ditto::field_text();
                if font.is_some() {
                    style.font_family = font;
                }
                text(words)
                    .modifier(Modifier::new().weight(1.0))
                    .style(style)
                    .color(ink.unwrap_or(if empty {
                        quiet
                    } else {
                        Ditto::colors().on_surface
                    }));
            })
            .modifier(heard)
            .enabled(enabled)
            .ground(ground.unwrap_or(Ditto::colors().well))
            .lead(move || {
                if let Some(picture) = &picture {
                    picture.call(());
                }
                if let Some(symbol) = symbol {
                    let size = if symbol_ink.is_some() {
                        Ditto::field_icon()
                    } else {
                        Ditto::control_icon()
                    };
                    icon(symbol).size(size).tint(symbol_ink.unwrap_or(quiet));
                }
            })
            .trail(move || {
                if let Some(trail) = trail {
                    trail.render();
                }
                if arrow {
                    icon(DittoIcons::KEYBOARD_ARROW_DOWN)
                        .size(Ditto::field_icon())
                        .tint(ink.unwrap_or(quiet));
                }
            });
            if open.get() {
                let opened = opened.clone();
                layer(place, move || {
                    opened.call(Opened {
                        width: Dp::from_pixels_f32(width.get()),
                        close,
                    });
                })
                .on_close(move || close.call())
                .focusable(true);
            }
        });
    })
    .reason_optional(error)
    .modifier(modifier.unwrap_or_default());
}
