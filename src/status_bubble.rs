//! A word that says something worked.

use std::{rc::Rc, time::Duration};

use compost_ui::{accesskit::Live, spawn_local};

use crate::{Along, Side, floating_content, kit::*, layers::layer, place::Beside};

/// What a [`status_bubble`] says: [`say`](Self::say) it as the thing happens.
#[derive(Clone, Copy, PartialEq)]
pub struct Status {
    word: State<Option<Word>>,
}

/// What was said, and no other time the same was said.
#[derive(Clone)]
struct Word(Rc<str>);

impl PartialEq for Word {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Status {
    /// Keeps it for as long as what calls this stands.
    pub fn remember() -> Self {
        Self {
            word: remember(|| None),
        }
    }

    /// One to three words, in the place of any still showing: “Copied”.
    pub fn say(self, words: impl Into<String>) {
        self.word.set(Some(Word(words.into().into())));
    }
}

const IN: u64 = 140;
const HOLDS: Duration = Duration::from_millis(900);
const OUT: u64 = 450;

/// # status_bubble
///
/// Its content, with a word 8 above it that says something worked, then goes: for what has nothing else to see, as a
/// copy.
///
/// Round the button that was pressed, or round the action bar for what came from a key. It never takes a press, and
/// never says that something failed, since it goes away.
///
/// ## Parameters
///
/// - `status` — what it says.
/// - `content` — what it stands over.
/// - `modifier` — layout around it.
#[compost]
pub fn status_bubble(status: Status, content: RenderSlot, modifier: Option<Modifier>) {
    boxed()
        .modifier(modifier.unwrap_or_default())
        .children(move || {
            content.render();
            let Some(word) = status.word.get() else {
                return;
            };
            layer(
                Beside::new(Side::Above, Along::Middle, Dp(8.0).into()),
                move || {
                    let word = word.clone();
                    key(Rc::as_ptr(&word.0).addr(), || {
                        passing_word(status, word);
                    });
                },
            );
        });
}

#[compost]
fn passing_word(status: Status, word: Word) {
    let shown = remember_animatable(0.0_f32);
    let scale = remember_animatable(0.85_f32);
    let still = Ditto::motion().reduced;
    let said = word.clone();
    launch((), async move {
        if still {
            shown.snap_to(1.0);
            scale.snap_to(1.0);
        } else {
            spawn_local(shown.animate_to(1.0, AnimationSpec::tween(IN))).detach();
            scale
                .animate_to(1.06, AnimationSpec::tween(IN * 2 / 3))
                .await;
            scale.animate_to(1.0, AnimationSpec::tween(IN / 3)).await;
        }
        delay(HOLDS).await;
        let goes = AnimationSpec::tween(if still { 0 } else { OUT });
        shown.animate_to(0.0, goes).await;
        if status.word.get().as_ref() == Some(&said) {
            status.word.set(None);
        }
    });
    status_word(word.0.to_string())
        .modifier(Modifier::new().alpha(shown.value()).scale(scale.value()));
}

#[compost]
pub(crate) fn status_word(word: String, modifier: Option<Modifier>) {
    let spoken = modifier.unwrap_or_default().semantics(SemanticsArgs {
        live: Some(Live::Polite),
        ..SemanticsArgs::default()
    });
    boxed()
        .modifier(spoken.floating_in(Floating::Tooltip, Shape::CAPSULE))
        .children(move || {
            let word = word.clone();
            floating_content(move || {
                text(word.clone())
                    .modifier(Modifier::new().padding_symmetric(Dp(12.0), Dp(5.0)))
                    .style(Ditto::types().small)
                    .color(Ditto::colors().on_surface);
            });
        });
}
