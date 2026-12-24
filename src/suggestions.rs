//! What is offered while something is typed.

use compost_components::md3::{modifier::ModifierExt as _, scrollable::remember_scroll_state};
use compost_ui::popup::popup;

use crate::{field::found, floating_content, kit::*, place::Beside, scroll_hints};

/// One way to finish what is typed.
#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
    /// What it would say.
    pub text: String,
    /// More of it, at the right.
    pub detail: String,
    /// Its kind's picture.
    pub icon: Option<Symbol>,
    /// The colour of that picture, where it has one of its own.
    pub icon_color: Option<Color>,
}

impl Suggestion {
    /// `text`.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            detail: String::new(),
            icon: None,
            icon_color: None,
        }
    }

    /// More of it, at the right.
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = detail.into();
        self
    }

    /// Its kind's picture.
    pub fn icon(mut self, icon: Symbol) -> Self {
        self.icon = Some(icon);
        self
    }

    /// The colour of its picture.
    pub fn icon_color(mut self, color: Color) -> Self {
        self.icon_color = Some(color);
        self
    }
}

/// What is offered while something is typed, which never takes the keyboard: the field hands its keys to
/// [`keyed`](Self::keyed). In a plain field nothing is lit until Down, so Enter still keeps what was typed; where the
/// first is lit, as in tags and code, Enter takes it. Tab takes the lit one or the first, Escape closes them.
#[derive(Clone, Copy, PartialEq)]
pub struct Suggestions {
    shown: State<Vec<Suggestion>>,
    typed: State<String>,
    lit: State<Option<usize>>,
    first_lit: bool,
    on_take: CallbackWith<Suggestion>,
}

impl Suggestions {
    /// Keeps what is offered for as long as what calls this stands; `on_take` puts the one taken in its place.
    pub fn remember(first_lit: bool, on_take: impl Into<CallbackWith<Suggestion>>) -> Self {
        Self {
            shown: remember(Vec::new),
            typed: remember(String::new),
            lit: remember(|| None),
            first_lit,
            on_take: on_take.into(),
        }
    }

    /// Whether any are offered.
    pub fn is_open(self) -> bool {
        self.shown.with(|shown| !shown.is_empty())
    }

    /// Offers `these` for `typed`; none where the only one is what is typed already.
    pub fn offer(self, typed: &str, these: Vec<Suggestion>) {
        let same = self.typed.with(|now| now == typed)
            && self.shown.with(|shown| {
                shown.len() == these.len()
                    && shown
                        .iter()
                        .zip(&these)
                        .all(|(one, other)| one.text == other.text)
            });
        if same {
            return;
        }
        self.typed.set(typed.to_owned());
        let done = matches!(these.as_slice(), [only] if only.text == typed);
        let shown = if done { Vec::new() } else { these };
        self.lit
            .set((self.first_lit && !shown.is_empty()).then_some(0));
        self.shown.set(shown);
    }

    /// Offers none.
    pub fn close(self) {
        if self.is_open() {
            self.shown.set(Vec::new());
        }
        self.lit.set_if_changed(None);
    }

    fn take(self, at: usize) {
        let taken = self.shown.with(|shown| shown.get(at).cloned());
        self.close();
        if let Some(taken) = taken {
            self.on_take.call(taken);
        }
    }

    /// Takes a key pressed in the field, or leaves it to the field and says so with `false`.
    pub fn keyed(self, event: &KeyEvent) -> bool {
        let count = self.shown.with(Vec::len);
        if count == 0 || !event.is_key_down() {
            return false;
        }
        let lit = self.lit.get();
        match event.named() {
            Some(NamedKey::ArrowDown) => {
                self.lit.set(Some(lit.map_or(0, |lit| (lit + 1) % count)));
            }
            Some(NamedKey::ArrowUp) => {
                let Some(lit) = lit else { return false };
                self.lit.set(Some((lit + count - 1) % count));
            }
            Some(NamedKey::Enter) => {
                let Some(lit) = lit else { return false };
                self.take(lit);
            }
            Some(NamedKey::Tab) => self.take(lit.unwrap_or(0)),
            Some(NamedKey::Escape) => self.close(),
            _ => return false,
        }
        true
    }
}

/// # suggestion_popup
///
/// Shows what is offered under what it is called in, while there is any.
///
/// ## Parameters
///
/// - `suggestions` — what is offered.
/// - `width` — how wide it is, 280 unless said otherwise.
/// - `most` — how many rows show before it scrolls, 8 unless said otherwise.
#[compost]
pub fn suggestion_popup(suggestions: Suggestions, width: Option<Dp>, most: Option<usize>) {
    if !suggestions.is_open() {
        return;
    }
    popup(Beside::new(
        crate::Side::Below,
        crate::Along::Start,
        Dp(4.0).into(),
    ))
    .preserve_focus_on_pointer_press(true)
    .child(move || {
        suggestion_body(suggestions, width.unwrap_or(Dp(280.0)), most.unwrap_or(8));
    });
}

#[compost]
pub(crate) fn suggestion_body(suggestions: Suggestions, width: Dp, most: usize) {
    let scroll = remember_scroll_state();
    let row_height = Ditto::sizes().menu_row;
    let lit = suggestions.lit.get();
    launch(lit, async move {
        let Some(lit) = lit else { return };
        let height = row_height.to_pixels_f32();
        let from = lit as f32 * height;
        if from < scroll.value() {
            scroll.scroll_to(from);
        } else if from + height > scroll.value() + scroll.viewport_size() {
            scroll.scroll_to(from + height - scroll.viewport_size());
        }
    });
    floating_content(move || {
        scroll_hints(scroll, move || {
            column()
                .modifier(
                    Modifier::new()
                        .size_in(None, None, None, Some(row_height * most as f64))
                        .vertical_scroll(scroll.controller()),
                )
                .children(move || {
                    for (at, suggestion) in suggestions.shown.get().into_iter().enumerate() {
                        key(at, || suggestion_row(suggestions, at, suggestion));
                    }
                });
        })
        .modifier(
            Modifier::new()
                .floating(Floating::Menu)
                .width(width)
                .padding_all(Dp(4.0)),
        );
    });
}

#[compost]
fn suggestion_row(suggestions: Suggestions, at: usize, suggestion: Suggestion) {
    const ROW: Shape = rounded(Dp(12.0));
    let colors = Ditto::colors();
    let lit = suggestions.lit.get() == Some(at);
    let (ground, ink, quiet) = if lit {
        (
            colors.primary_container,
            colors.on_primary_container,
            colors.on_primary_container,
        )
    } else {
        (
            Color::TRANSPARENT,
            colors.on_surface,
            colors.on_surface_variant,
        )
    };
    let typed = suggestions.typed.get();
    row()
        .modifier(
            pressable(
                Modifier::new()
                    .fill_max_width()
                    .height(Ditto::sizes().menu_row)
                    .background_with_shape(ground, ROW),
                Pressable::new(ROW),
                move || suggestions.take(at),
            )
            .padding_symmetric(Dp(12.0), Dp::ZERO),
        )
        .item_spacing(Dp(12.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            if let Some(symbol) = suggestion.icon {
                icon(symbol)
                    .size(Ditto::sizes().small_icon)
                    .tint(suggestion.icon_color.unwrap_or(quiet));
            }
            text(suggestion.text.clone())
                .spans(found(&suggestion.text, &typed))
                .modifier(Modifier::new().weight(1.0))
                .color(ink);
            if !suggestion.detail.is_empty() {
                text(suggestion.detail.clone())
                    .style(Ditto::types().small)
                    .color(quiet);
            }
        });
}
