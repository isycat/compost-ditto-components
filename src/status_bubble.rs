//! A word that says something worked.

use compost_ui::{accesskit::Live, popup::popup};

use crate::{Along, Side, floating_content, kit::*, motion::play, place::Beside};

/// What a [`status_bubble`] says: [`say`](Self::say) it as the thing happens.
#[derive(Clone, Copy, PartialEq)]
pub struct Status {
    word: State<Option<String>>,
    said: State<u64>,
}

impl Status {
    /// Keeps it for as long as what calls this stands.
    pub fn remember() -> Self {
        Self {
            word: remember(|| None),
            said: remember(|| 0),
        }
    }

    /// One to three words, in the place of any still showing: “Copied”.
    pub fn say(self, words: impl Into<String>) {
        self.said.with_mut(|said| *said += 1);
        self.word.set(Some(words.into()));
    }
}

const IN: u64 = 140;
const HOLDS: u64 = 900;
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
            popup(Beside {
                side: Side::Above,
                along: Along::Middle,
                gap: Dp(8.0),
                margin: Dp::ZERO,
            })
            .child(move || {
                let word = word.clone();
                key(status.said.get(), || {
                    passing_word(status, word);
                });
            });
        });
}

#[compost]
fn passing_word(status: Status, word: String) {
    let still = Ditto::motion().reduced;
    let shown = remember(|| 0.0_f64);
    let scale = remember(|| 0.85_f64);
    launch((), async move {
        let said = status.said.get();
        if still {
            shown.set(1.0);
            scale.set(1.0);
        } else {
            play(IN, |time| {
                shown.set(ease(time / IN as f64));
                let (rise, fall) = (IN as f64 * 2.0 / 3.0, IN as f64 / 3.0);
                scale.set(if time < rise {
                    0.85 + 0.21 * ease(time / rise)
                } else {
                    1.06 - 0.06 * ease((time - rise) / fall)
                });
            })
            .await;
        }
        delay(std::time::Duration::from_millis(HOLDS)).await;
        play(if still { 0 } else { OUT }, |time| {
            shown.set(1.0 - ease(time / OUT as f64));
        })
        .await;
        if status.said.get() == said {
            status.word.set(None);
        }
    });
    boxed()
        .modifier(Modifier::new().alpha(shown.get() as f32))
        .children(move || {
            let word = word.clone();
            compost_ui::scaled_box(scale.get() as f32).child(move || {
                status_word(word.clone());
            });
        });
}

fn ease(at: f64) -> f64 {
    crate::motion::cubic([0.4, 0.0, 0.2, 1.0], at.clamp(0.0, 1.0))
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
