//! A menu that is typed into.

use compost_ui::popup::PopupPositionPolicy;

use crate::{
    Along, MenuEntry, MenuItem, Side, kit::*, layers::layer, menu::menu_body, place::Beside,
    search_field,
};

/// # search_menu
///
/// A [`menu`](crate::menu()) with a search over its entries, for a long list that is typed into rather than read, as the
/// nodes a graph can have.
///
/// The search has the keyboard as it opens, and the first entry is lit: arrows and Enter act on the entries under it, and
/// Escape clears it, then closes the menu. The program does the finding. A list longer than `most` rows scrolls, and of a
/// very long one only the rows in sight are built.
///
/// ## Parameters
///
/// - `placeholder` — says what is searched.
/// - `on_close` — closes it.
/// - `width` — how wide every row is.
/// - `entries` — those for what is typed, all of them for nothing, with a [`MenuEntry::Note`] where there are none.
/// - `most` — the most rows shown at once, 12 unless said otherwise.
/// - `tag` — marks its rows for tests, the first `[tag]:0`.
#[compost]
pub fn search_menu(
    #[prop(into)] placeholder: String,
    on_close: Callback,
    width: Dp,
    entries: CallbackWith<String, Vec<MenuEntry>>,
    most: Option<usize>,
    tag: Option<String>,
) {
    let under = Beside::new(Side::Below, Along::Start, Dp(4.0).into());
    search_menu_at(placeholder, on_close, under, width, entries)
        .most_optional(most)
        .tag_optional(tag);
}

/// # search_menu_at
///
/// A [`search_menu`] where `place` says, as at the pointer.
///
/// ## Parameters
///
/// - `placeholder` — says what is searched.
/// - `on_close` — closes it.
/// - `place` — where it stands.
/// - `width` — how wide every row is.
/// - `entries` — those for what is typed, as in [`search_menu`].
/// - `most` — the most rows shown at once, 12 unless said otherwise.
/// - `tag` — marks its rows for tests, the first `[tag]:0`.
#[compost]
pub fn search_menu_at<P: PopupPositionPolicy + Copy + PartialEq + 'static>(
    #[prop(into)] placeholder: String,
    on_close: Callback,
    place: P,
    width: Dp,
    entries: CallbackWith<String, Vec<MenuEntry>>,
    most: Option<usize>,
    tag: Option<String>,
) {
    layer(place, move || {
        found_menu(placeholder.clone(), on_close, width, entries)
            .most_optional(most)
            .tag_optional(tag.clone());
    })
    .on_close(move || on_close.call())
    .focusable(true);
}

/// The first entry that Enter runs.
fn first_of(entries: &[MenuEntry]) -> Option<(usize, &MenuItem)> {
    entries
        .iter()
        .enumerate()
        .find_map(|(at, entry)| match entry {
            MenuEntry::Item(item) if item.enabled => Some((at, item)),
            _ => None,
        })
}

#[compost]
fn found_menu(
    placeholder: String,
    on_close: Callback,
    width: Dp,
    entries: CallbackWith<String, Vec<MenuEntry>>,
    most: Option<usize>,
    tag: Option<String>,
) {
    let typed = remember(String::new);
    let asked = typed.get();
    let found = entries.call(asked.clone());
    let lit = first_of(&found).map(|(at, _)| at);
    menu_body(found, on_close)
        .modifier(Modifier::new().width(width))
        .least(width)
        .most(most.unwrap_or(12))
        .lit_optional(lit)
        .on_leave(move || on_close.call())
        .tag_optional(tag)
        .asked(asked.clone())
        .head(move |taken: CallbackWith<KeyEvent, bool>| {
            let asked = asked.clone();
            let hears = move |event: KeyEvent| {
                if !event.is_key_down() {
                    return false;
                }
                // The field clears itself first.
                if event.is(NamedKey::Escape) && typed.with(|typed| !typed.is_empty()) {
                    return false;
                }
                if !event.is(NamedKey::Enter) || typed.with(|typed| *typed == asked) {
                    return taken.call(event);
                }
                // Enter may come before what was typed is drawn: it takes what the words find now.
                let found = entries.call(typed.get());
                if let Some((_, item)) = first_of(&found).filter(|(_, item)| item.submenu.is_none())
                {
                    on_close.call();
                    item.on_click.call(());
                }
                true
            };
            let edges = Padding::new(Dp::ZERO, Dp::ZERO, Dp::ZERO, Dp(4.0));
            search_field(typed.get(), move |now| typed.set(now), placeholder.clone())
                .modifier(Modifier::new().fill_max_width().padding(edges))
                .on_key(hears)
                .focused(true);
        });
}
