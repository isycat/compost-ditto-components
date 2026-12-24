//! What names a thing while the pointer rests on it.

use std::{cell::Cell, time::Duration};

use compost_ui::{
    PointerEventPass, modifier::FocusModifierExt as _, popup::popup, runtime_resource,
    time::Instant,
};

use crate::{Along, DittoMotion, Side, floating_content, keycaps, kit::*, place::Beside};

/// # tooltip
///
/// Names its content while the pointer rests on it or the keys are on it, in at most six words. No words show none. Any
/// press or key hides it, and the pointer never lands on it.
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

/// What a [`tooltip`] draws.
#[compost]
pub(crate) fn tooltip_body(words: String, keys: Vec<String>) {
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
                text(words.clone()).style(Ditto::types().small);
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
) {
    let source = remember(InteractionState::new);
    let focus = remember(FocusRequester::new).get();
    let put = remember(|| false);
    let open = remember(|| false);
    let hovered = source.with(InteractionState::is_hovered);
    let wanted = shows && !put.get() && (hovered || focus.is_focus_visible_within());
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
        let warm = runtime_resource::<LastClosed>()
            .0
            .get()
            .is_some_and(|closed| {
                closed.elapsed() < Duration::from_millis(DittoMotion::TIP_WARM_FOR)
            });
        let wait = if warm {
            DittoMotion::TIP_WARM
        } else {
            DittoMotion::TIP
        };
        delay(Duration::from_millis(wait)).await;
        open.set(true);
    });
    let heard = modifier
        .unwrap_or_default()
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
    popup(Beside::new(side, Along::Middle, Dp(8.0).into()).margin(Dp(8.0).into())).child(tip);
}
