//! What names a thing while the pointer rests on it.

use std::{cell::Cell, time::Duration};

use compost_ui::{
    FloatRect, PointerEventPass, modifier::FocusModifierExt as _, runtime_resource, time::Instant,
};

use crate::{
    Along, DittoMotion, Side, floating_content, keycap::keys_at_end, keycaps, kit::*,
    layers::layer, place::Beside,
};

/// # tooltip
///
/// Names its content while the pointer rests on it or the keys are on it, in at most six words. No words show none. Any
/// press or key hides it, and the pointer never lands on it. A long value that a control cuts short breaks into lines.
/// Keys written in the words after it, “Reload (Ctrl+R)”, are drawn as keys too.
///
/// ## Parameters
///
/// - `words` — its name.
/// - `content` — what is named.
/// - `modifier` — layout around the content.
/// - `keys` — its shortcut.
/// - `side` — where it opens, below unless said otherwise.
#[compost]
pub fn tooltip(
    #[prop(into)] words: String,
    content: RenderSlot,
    modifier: Option<Modifier>,
    keys: Option<Vec<String>>,
    side: Option<Side>,
) {
    let keys = keys.unwrap_or_default();
    tipped(
        side.unwrap_or_default(),
        !words.is_empty(),
        move || {
            tooltip_body(words.clone(), keys.clone());
        },
        move || content.render(),
    )
    .modifier(modifier.unwrap_or_default());
}

/// # tooltip_of
///
/// A [`tooltip`] whose surface holds `tip`, as words with a picture beside them.
///
/// ## Parameters
///
/// - `tip` — what it says.
/// - `content` — what it is about.
/// - `modifier` — layout around the content.
/// - `side` — where it opens, below unless said otherwise.
/// - `shows` — false shows none.
/// - `wait` — how long the pointer rests first, in milliseconds, [`DittoMotion::TIP`] unless said otherwise.
#[compost]
pub fn tooltip_of(
    tip: RenderSlot,
    content: RenderSlot,
    modifier: Option<Modifier>,
    side: Option<Side>,
    shows: Option<bool>,
    wait: Option<u64>,
) {
    let wait = wait.unwrap_or(DittoMotion::TIP);
    tipped(
        side.unwrap_or_default(),
        shows.unwrap_or(true),
        move || {
            tooltip_surface(move || tip.render());
        },
        move || content.render(),
    )
    .warmed(wait == DittoMotion::TIP)
    .wait(wait)
    .modifier(modifier.unwrap_or_default());
}

/// # tooltip_surface
///
/// The surface a tooltip stands on, for words a view shows in its own place, as over a line of code.
///
/// ## Parameters
///
/// - `tip` — what stands on it.
/// - `modifier` — layout around it.
#[compost]
pub fn tooltip_surface(tip: RenderSlot, modifier: Option<Modifier>) {
    boxed()
        .modifier(
            modifier
                .unwrap_or_default()
                .floating(Floating::Tooltip)
                .padding_symmetric(Dp(8.0), Dp(5.0)),
        )
        .children(move || {
            floating_content(move || tip.render());
        });
}

/// # tooltip_words
///
/// A tooltip's words on their surface, broken into lines where they are long.
///
/// ## Parameters
///
/// - `words` — what it says.
#[compost]
pub fn tooltip_words(#[prop(into)] words: String) {
    tooltip_body(words, Vec::new());
}

/// How wide a tooltip's words run before they break.
const WIDEST: Dp = Dp(480.0);

/// What a [`tooltip`] draws.
#[compost]
pub(crate) fn tooltip_body(words: String, keys: Vec<String>) {
    let (words, keys) = match keys_at_end(&words) {
        (named, Some(own)) if keys.is_empty() => (named.to_owned(), vec![own.to_owned()]),
        _ => (words, keys),
    };
    row()
        .modifier(
            Modifier::new()
                .floating(Floating::Tooltip)
                .padding_symmetric(Dp(8.0), Dp(5.0)),
        )
        .item_spacing(Dp(8.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            let (words, keys) = (words.clone(), keys.clone());
            floating_content(move || {
                text(words.clone())
                    .modifier(Modifier::new().weight_with_fill(1.0, false).size_in(
                        None,
                        Some(WIDEST),
                        None,
                        None,
                    ))
                    .style(Ditto::types().small)
                    .lines(usize::MAX);
                if !keys.is_empty() {
                    keycaps(keys.clone());
                }
            });
        });
}

/// # rich_tooltip
///
/// A larger tooltip that explains: the plain one first, grown into this after 900 ms more.
///
/// ## Parameters
///
/// - `words` — the name.
/// - `about` — one or two sentences.
/// - `content` — what is explained.
/// - `modifier` — layout around the content.
/// - `keys` — its shortcut.
/// - `side` — where it opens, below unless said otherwise.
/// - `width` — how wide it is, 260 dp unless said otherwise.
/// - `picture` — stands above the words.
#[compost]
pub fn rich_tooltip(
    #[prop(into)] words: String,
    #[prop(into)] about: String,
    content: RenderSlot,
    modifier: Option<Modifier>,
    keys: Option<Vec<String>>,
    side: Option<Side>,
    width: Option<Dp>,
    picture: Option<RenderSlot>,
) {
    let explained = Explained {
        words,
        about,
        keys: keys.unwrap_or_default(),
        width: width.unwrap_or(Dp(260.0)),
        picture,
    };
    tipped(
        side.unwrap_or_default(),
        true,
        move || {
            growing_tooltip(explained.clone());
        },
        move || content.render(),
    )
    .modifier(modifier.unwrap_or_default());
}

#[derive(Clone, PartialEq)]
pub(crate) struct Explained {
    pub words: String,
    pub about: String,
    pub keys: Vec<String>,
    pub width: Dp,
    pub picture: Option<RenderSlot>,
}

/// How long a plain tooltip stands before it explains.
const EXPLAIN_AFTER: Duration = Duration::from_millis(900);

#[compost]
fn growing_tooltip(explained: Explained) {
    let grown = remember(|| false);
    launch((), async move {
        delay(EXPLAIN_AFTER).await;
        grown.set(true);
    });
    if grown.get() {
        rich_tooltip_body(explained);
    } else {
        tooltip_body(explained.words, explained.keys);
    }
}

/// What a grown [`rich_tooltip`] draws.
#[compost]
pub(crate) fn rich_tooltip_body(explained: Explained) {
    column()
        .modifier(
            Modifier::new()
                .floating(Floating::Panel)
                .width(explained.width)
                .padding_all(Dp(12.0)),
        )
        .item_spacing(Dp(8.0))
        .children(move || {
            let explained = explained.clone();
            floating_content(move || {
                if let Some(picture) = explained.picture {
                    boxed()
                        .modifier(Modifier::new().fill_max_width().height(Dp(64.0)))
                        .alignment(Alignment::Center)
                        .children_shared(picture);
                }
                let (words, keys) = (explained.words.clone(), explained.keys.clone());
                row()
                    .item_spacing(Dp(8.0))
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .children(move || {
                        text(words.clone())
                            .modifier(Modifier::new().weight_with_fill(1.0, false))
                            .style(Ditto::types().heading);
                        if !keys.is_empty() {
                            keycaps(keys.clone());
                        }
                    });
                text(explained.about.clone())
                    .style(Ditto::types().small)
                    .color(Ditto::quiet_ink())
                    .lines(8);
            });
        });
}

/// When a tooltip last closed: another shows sooner while the pointer goes from one thing to the next.
#[derive(Default)]
struct LastClosed(Cell<Option<Instant>>);

/// Tells when what is shown goes.
struct Standing;

impl Drop for Standing {
    fn drop(&mut self) {
        runtime_resource::<LastClosed>().0.set(Some(Instant::now()));
    }
}

/// `content` with `tip` beside it while the pointer rests on it or the keys are on it, where it `shows` one.
#[compost]
pub(crate) fn tipped(
    side: Side,
    shows: bool,
    tip: RenderSlot,
    content: RenderSlot,
    modifier: Option<Modifier>,
    /// Whether it comes sooner where another closed a moment ago.
    warmed: Option<bool>,
    wait: Option<u64>,
    /// Opens it without the pointer or the keyboard on its content, as a row lit by the keys of the search over it.
    told: Option<bool>,
) {
    let told = told.unwrap_or(false);
    let warmed = warmed.unwrap_or(true);
    let wait = wait.unwrap_or(DittoMotion::TIP);
    let source = remember(InteractionState::new);
    let focus = remember(FocusRequester::new).get();
    let put = remember(|| false);
    let open = remember(|| false);
    // No longer placed, as in a document behind another: it then hears nothing of the pointer going.
    let gone = remember(|| false);
    let hovered = source.with(InteractionState::is_hovered);
    let wanted = shows
        && !gone.get()
        && (told || !put.get() && (hovered || focus.is_focus_visible_within()));
    launch(hovered, async move {
        if !hovered {
            put.set_if_changed(false);
        }
    });
    launch(wanted, async move {
        if !wanted {
            open.set_if_changed(false);
            return;
        }
        let warm = warmed
            && runtime_resource::<LastClosed>()
                .0
                .get()
                .is_some_and(|closed| {
                    closed.elapsed() < Duration::from_millis(DittoMotion::TIP_WARM_FOR)
                });
        let wait = if warm { DittoMotion::TIP_WARM } else { wait };
        delay(Duration::from_millis(wait)).await;
        open.set(true);
    });
    let heard = modifier
        .unwrap_or_default()
        .on_visible_window_bounds(move |seen: Option<FloatRect>| {
            if seen.is_none() {
                gone.set_if_changed(true);
            }
        })
        .hoverable(source, true)
        .focus_requester(focus)
        .focus_group(None)
        .on_preview_key_event(move |_| {
            put.set_if_changed(true);
            false
        })
        .pointer_input_once(move |mut scope| async move {
            loop {
                let event = scope.await_pointer_event(PointerEventPass::Initial).await;
                if event.is_cancelled() {
                    return;
                }
                if event.is_press() && event.is_pointer_inside() {
                    put.set_if_changed(true);
                } else if event.is_pointer_inside() {
                    gone.set_if_changed(false);
                }
            }
        });
    boxed()
        .modifier(heard)
        .propagate_min_constraints(true)
        .children(move || {
            content.render();
            if open.get() {
                standing_tip(side, tip);
            }
        });
}

#[compost]
fn standing_tip(side: Side, tip: RenderSlot) {
    remember(|| Standing);
    let place = Beside::new(side, Along::Middle, Dp(8.0).into()).margin(Dp(8.0).into());
    layer(place, move || tip.render());
}
