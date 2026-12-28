//! Several short words in one field.

use std::time::Duration;

use compost_components::flow_row::flow_row;

use crate::{
    Suggestion,
    chip::{CHIP, ChipLook, chip_face},
    field::match_score,
    frame::{Ring, field_frame},
    kit::*,
    suggestion_popup,
    typed::{Chosen, Typing, remember_suggestions, typed_text},
};

const BLINK: Duration = Duration::from_millis(240);

fn alike(one: &str, other: &str) -> bool {
    one.to_lowercase() == other.to_lowercase()
}

/// # tag_field
///
/// Several short words in one field, which grows by rows.
///
/// Enter or a comma adds the word typed; those used before are offered, and adding a new one stands last. Backspace in
/// the empty text chooses the last tag and again removes it.
///
/// ## Parameters
///
/// - `tags` — the words.
/// - `on_tags` — takes them as they are changed.
/// - `name` — what they are called, for who cannot see its label.
/// - `modifier` — layout around it.
/// - `used` — those used before.
/// - `placeholder` — what stands where the next is typed.
/// - `enabled` — whether they can be changed.
#[compost]
pub fn tag_field(
    tags: Vec<String>,
    on_tags: CallbackWith<Vec<String>>,
    #[prop(into)] name: String,
    modifier: Option<Modifier>,
    used: Option<Vec<String>>,
    #[prop(into)] placeholder: Option<String>,
    enabled: Option<bool>,
) {
    let typing = Typing::remember();
    let placeholder = placeholder.unwrap_or_else(|| Ditto::words().add_tag());
    let enabled = enabled.unwrap_or(true);
    let source = remember(InteractionState::new);
    let chosen = remember(|| None::<usize>);
    // One added a second time blinks where it stands.
    let twice = remember(|| None::<String>);
    launch(twice.get(), async move {
        if twice.get().is_some() {
            delay(BLINK).await;
            twice.set(None);
        }
    });
    let there = tags.clone();
    let add = CallbackWith::new(move |typed: String| {
        let mut new: Vec<String> = Vec::new();
        let mut blinks = None;
        for word in typed.split([',', '\n']).map(str::trim) {
            if word.is_empty() || new.iter().any(|one| alike(one, word)) {
                continue;
            }
            match there.iter().find(|tag| alike(tag, word)) {
                Some(tag) => blinks = blinks.or_else(|| Some(tag.clone())),
                None => new.push(word.to_owned()),
            }
        }
        twice.set_if_changed(blinks);
        if !new.is_empty() {
            on_tags.call([there.clone(), new].concat());
        }
        typing.clear();
    });
    let (there, adds) = (tags.clone(), Ditto::words().add());
    let used = used.unwrap_or_default();
    let suggest = CallbackWith::new(move |typed: String| {
        let mut known: Vec<(i32, &String)> = used
            .iter()
            .filter(|word| !there.contains(word))
            .filter_map(|word| Some((match_score(word, &typed)?, word)))
            .collect();
        known.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
        let mut offers: Vec<Suggestion> = known
            .into_iter()
            .map(|(_, word)| Suggestion::new(word.clone()))
            .collect();
        let typed = typed.trim();
        if !typed.is_empty() && !offers.iter().any(|offer| alike(&offer.text, typed)) {
            offers.push(
                Suggestion::new(typed)
                    .detail(adds.clone())
                    .icon(DittoIcons::ADD),
            );
        }
        offers
    });
    let offered = remember_suggestions(typing, Some(suggest), true, move |taken| {
        add.call(taken.text)
    });
    let ring = Ring::of(
        false,
        typing.focused(),
        source.with(InteractionState::is_hovered),
    );
    let without = {
        let tags = tags.clone();
        CallbackWith::new(move |tag: String| {
            let mut left = tags.clone();
            if let Some(at) = left.iter().position(|one| *one == tag) {
                left.remove(at);
            }
            on_tags.call(left);
        })
    };
    let (there, count) = (tags.clone(), tags.len());
    let on_key = move |event: KeyEvent| {
        if offered.keyed(&event) {
            return true;
        }
        if !typing.text().is_empty() {
            return false;
        }
        let last = count.checked_sub(1);
        let to = match (event.named(), chosen.get(), last) {
            (Some(NamedKey::Backspace), Some(at), _) => {
                without.call(there[at].clone());
                None
            }
            (Some(NamedKey::Backspace), None, Some(last)) => Some(last),
            (Some(NamedKey::ArrowLeft), at, Some(last)) => {
                Some(at.map_or(last, |at| at.saturating_sub(1)))
            }
            (Some(NamedKey::ArrowRight), Some(at), last) => (Some(at) != last).then_some(at + 1),
            _ => return false,
        };
        chosen.set_if_changed(to);
        true
    };
    boxed()
        .modifier(modifier.unwrap_or_default())
        .children(move || {
            let (tags, name, placeholder) = (tags.clone(), name.clone(), placeholder.clone());
            let on_key = on_key.clone();
            field_frame(ring, move || {
                let height = Dp(Ditto::sizes().control.0 - 8.0);
                let (tags, name, placeholder) = (tags.clone(), name.clone(), placeholder.clone());
                let on_key = on_key.clone();
                flow_row()
                    .modifier(
                        Modifier::new()
                            .weight(1.0)
                            .padding_symmetric(Dp::ZERO, Dp(4.0)),
                    )
                    .item_spacing(Dp(6.0))
                    .line_spacing(Dp(4.0))
                    .children(move || {
                        let colors = Ditto::colors();
                        for (at, tag) in tags.iter().enumerate() {
                            let blinks = twice.with(|twice| twice.as_ref() == Some(tag));
                            let line = if chosen.get() == Some(at) {
                                colors.primary
                            } else {
                                Color::TRANSPARENT
                            };
                            let look = Modifier::new()
                                .alpha(if blinks { 0.4 } else { 1.0 })
                                .height(height)
                                .background_with_shape(colors.track, CHIP)
                                .inside_line(Dp(1.0), line, CHIP);
                            let own = tag.clone();
                            key(at, || {
                                let look_of = ChipLook {
                                    icon: Ditto::sizes().small_icon,
                                    ..ChipLook::new(height, Dp(6.0))
                                };
                                chip_face(tag.clone(), true, look_of, look)
                                    .on_remove(move || without.call(own.clone()));
                            });
                        }
                        let (name, placeholder) = (name.clone(), placeholder.clone());
                        let on_key = on_key.clone();
                        boxed()
                            .modifier(
                                Modifier::new()
                                    .size_in(Some(Dp(72.0)), None, None, None)
                                    .height(height)
                                    .weight(1.0),
                            )
                            .alignment(Alignment::CenterStart)
                            .children(move || {
                                typed_text(typing, String::new(), name.clone(), add)
                                    .modifier(Modifier::new().fill_max_width())
                                    .placeholder(placeholder.clone())
                                    .enabled(enabled)
                                    .source(source)
                                    .chosen(Chosen::None)
                                    .on_draft(move |typed: Option<String>| {
                                        chosen.set_if_changed(None);
                                        if let Some(typed) =
                                            typed.filter(|typed| typed.contains([',', '\n']))
                                        {
                                            add.call(typed);
                                        }
                                    })
                                    .on_key(on_key.clone());
                            });
                    });
            })
            .modifier(Modifier::new().fill_max_width())
            .enabled(enabled)
            .lines(true)
            .side(Dp(4.0))
            .end(Dp(4.0));
            suggestion_popup(offered);
        });
}
