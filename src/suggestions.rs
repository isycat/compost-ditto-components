//! What is offered while something is typed.

use std::{cell::RefCell, rc::Rc};

use compost_components::{
    canvas::{DrawScope, MeasuredText},
    md3::{
        lazy_list::{LazyListState, lazy_column, remember_lazy_list_state},
        scrollable::{ScrollBarBehavior, ScrollState},
    },
    painter::Painter,
};
use compost_ui::{
    DownRequirement, FocusProperties, PointerEventPass, modifier::FocusModifierExt as _,
    pointer_input::PointerInputScope, popup::PopupPositionPolicy,
};

use crate::{
    Along, Side, field::found, floating_content, kit::*, layers::layer, lines::Lines,
    place::Beside, scroll_hints, scroll_hints::FADE, theme::BOLD,
};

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
    /// In code, in place of a picture: a letter on a tile of the picture's colour.
    pub mark: String,
}

impl Suggestion {
    /// `text`.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            detail: String::new(),
            icon: None,
            icon_color: None,
            mark: String::new(),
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

    /// In code, in place of a picture: a letter on a tile of the picture's colour.
    pub fn mark(mut self, mark: impl Into<String>) -> Self {
        self.mark = mark.into();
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
    let place = Beside::new(Side::Below, Along::Start, Dp(4.0).into());
    suggestion_popup_at(suggestions, place)
        .width_optional(width)
        .most_optional(most);
}

/// # suggestion_popup_at
///
/// A [`suggestion_popup`] where `place` says, as under a caret.
///
/// ## Parameters
///
/// - `suggestions` — what is offered.
/// - `place` — where it opens.
/// - `width` — how wide it is, 280 unless said otherwise.
/// - `most` — how many rows show before it scrolls, 8 unless said otherwise.
#[compost]
pub fn suggestion_popup_at<P: PopupPositionPolicy + Clone + PartialEq + 'static>(
    suggestions: Suggestions,
    place: P,
    width: Option<Dp>,
    most: Option<usize>,
) {
    if !suggestions.is_open() {
        return;
    }
    layer(place, move || {
        suggestion_body(suggestions, width.unwrap_or(WIDTH), most.unwrap_or(MOST));
    });
}

const WIDTH: Dp = Dp(280.0);
const MOST: usize = 8;

#[compost]
pub(crate) fn suggestion_body(suggestions: Suggestions, width: Dp, most: usize) {
    suggestion_list(suggestions.shown.get(), move |at: usize| {
        suggestions.take(at)
    })
    .lit_optional(suggestions.lit.get())
    .width(width)
    .most(most)
    .typed(suggestions.typed.get());
}

/// # suggestion_list
///
/// What a [`suggestion_popup`] shows, for a program that keeps the offers, the one lit and the keys itself, and has a
/// popup of its own for it, as a code editor. The lit one is kept in sight; a press takes one, and never the keyboard.
/// Only the rows in sight are made, so thousands of offers cost what a few do.
///
/// ## Parameters
///
/// - `offers` — what is offered.
/// - `lit` — the one lit.
/// - `on_take` — takes the one pressed.
/// - `modifier` — layout and drawing around it.
/// - `width` — how wide it is, 280 unless said otherwise.
/// - `most` — how many rows show before it scrolls, 8 unless said otherwise.
/// - `typed` — what is typed so far, whose letters are marked in each offer.
/// - `code` — whether the offers are code, in its font.
/// - `foot` — a line under the list, as which of how many is lit.
#[compost]
pub fn suggestion_list(
    offers: Vec<Suggestion>,
    lit: Option<usize>,
    on_take: CallbackWith<usize>,
    modifier: Option<Modifier>,
    width: Option<Dp>,
    most: Option<usize>,
    #[prop(into)] typed: Option<String>,
    code: Option<bool>,
    #[prop(into)] foot: Option<String>,
) {
    let state = remember_lazy_list_state();
    let row_height = Ditto::sizes().menu_row;
    let most = most.unwrap_or(MOST);
    let typed = typed.unwrap_or_default();
    let code = code.unwrap_or(false);
    let foot = foot.unwrap_or_default();
    let shown = remember(|| None::<(Rc<[Suggestion]>, Option<usize>)>);
    let changed = !shown.with(|shown| {
        shown
            .as_ref()
            .is_some_and(|(before, at)| **before == *offers && *at == lit)
    });
    // Before the list is laid out, so new offers and a newly lit one never show a frame at the old place.
    if changed {
        keep_in_sight(state, lit.unwrap_or(0), offers.len(), row_height, most);
        let same = shown.with(|shown| {
            let (before, _) = shown.as_ref()?;
            (**before == *offers).then(|| before.clone())
        });
        shown.set(Some((same.unwrap_or_else(|| offers.into()), lit)));
    }
    let offers = shown.with(|shown| shown.as_ref().map(|(offers, _)| offers.clone()));
    let offers = offers.unwrap_or_default();
    let press = remember(OfferPress::default).get();
    press.0.borrow_mut().offers = offers.clone();
    let body = modifier
        .unwrap_or_default()
        .floating(Floating::Menu)
        .width(width.unwrap_or(WIDTH))
        .padding_all(Dp(4.0));
    floating_content(move || {
        let (offers, press, typed, foot) =
            (offers.clone(), press.clone(), typed.clone(), foot.clone());
        column().modifier(body.clone()).children(move || {
            let (offers, press, typed) = (offers.clone(), press.clone(), typed.clone());
            scroll_hints(state, move || {
                let (offers, press, typed) = (offers.clone(), press.clone(), typed.clone());
                let follows = press.clone();
                lazy_column()
                    .modifier(Modifier::new().pointer_input_once(move |mut scope| {
                        let press = follows.clone();
                        async move {
                            scope
                                .await_each_gesture(|scope| press.clone().follow(scope))
                                .await;
                        }
                    }))
                    .state(state)
                    .scrollbar_behavior(ScrollBarBehavior::Hidden)
                    .max_viewport_main(Dp(row_height.0 * most as f64).to_px())
                    .items(offers.len(), move |at| {
                        let press = press.clone();
                        suggestion_row(
                            offers[at].clone(),
                            lit == Some(at),
                            typed.clone(),
                            code,
                            move || {
                                if press.still_on(at) {
                                    on_take.call(at);
                                }
                            },
                        );
                    });
            })
            .modifier(Modifier::new().weight_with_fill(1.0, false));
            if !foot.is_empty() {
                text(foot.clone())
                    .modifier(Modifier::new().padding(Padding::new(
                        Dp(12.0),
                        Dp(6.0),
                        Dp(12.0),
                        Dp(4.0),
                    )))
                    .style(Ditto::types().caption)
                    .color(Ditto::colors().on_surface_variant);
            }
        });
    });
}

/// Which offers a press began on: rows are used again for new offers, and a press takes only what it began on.
#[derive(Clone, Default)]
struct OfferPress(Rc<RefCell<Pressed>>);

#[derive(Default)]
struct Pressed {
    offers: Rc<[Suggestion]>,
    begun: Option<Rc<[Suggestion]>>,
}

impl OfferPress {
    async fn follow(self, mut scope: PointerInputScope) {
        let (pass, any) = (PointerEventPass::Initial, DownRequirement::Any);
        if scope.await_first_down(pass, None, any).await.is_none() {
            return;
        }
        let offers = self.0.borrow().offers.clone();
        self.0.borrow_mut().begun = Some(offers);
        loop {
            let event = scope.await_pointer_event(PointerEventPass::Final).await;
            if event.is_cancelled() || event.is_release() {
                break;
            }
        }
        self.0.borrow_mut().begun = None;
    }

    fn still_on(&self, at: usize) -> bool {
        let press = self.0.borrow();
        let named = |offers: &Rc<[Suggestion]>| offers.get(at).map(|offer| offer.text.clone());
        press
            .begun
            .as_ref()
            .is_none_or(|begun| named(begun) == named(&press.offers))
    }
}

/// Scrolls as little as shows row `at` of `count`, each `row` high, clear of the fades at both ends.
fn keep_in_sight(list: LazyListState, at: usize, count: usize, row: Dp, most: usize) {
    let (row, fade) = (row.to_px().0, FADE.to_px().0);
    let view = ScrollState::from(list).viewport_size() as i32;
    let view = if view > 0 && list.total_items_count() == count {
        view
    } else {
        count.min(most) as i32 * row
    };
    let now = (list.first_visible_item_index() as f32 * row as f32
        + list.first_visible_item_scroll_offset()) as i32;
    let (at, count) = (at as i32, count as i32);
    let least = (at + 1) * row + fade - view;
    let to = now
        .max(least)
        .min(at * row - fade)
        .clamp(0, (count * row - view).max(0));
    if to != now {
        list.scroll_to_item_offset((to / row) as usize, (to % row) as f32);
    }
}

/// An offer drawn as one element, its lines laid out once however often it is offered: all of them change with a letter
/// typed.
#[compost]
fn suggestion_row(offer: Suggestion, lit: bool, typed: String, code: bool, on_take: Callback) {
    const ROW: Shape = rounded(Dp(12.0));
    let colors = Ditto::colors();
    let ink = if lit {
        colors.on_primary_container
    } else {
        colors.on_surface
    };
    let quiet = if lit { ink } else { colors.on_surface_variant };
    let tint = offer.icon_color.unwrap_or(quiet);
    let ground = if lit {
        colors.primary_container
    } else {
        Color::TRANSPARENT
    };
    let types = Ditto::types();
    let lines = Lines::current();
    let marked = found(&offer.text, &typed, if lit { ink } else { colors.primary });
    let name_style = if code {
        TextStyle {
            font_size: Dp(12.0),
            ..types.code
        }
    } else {
        types.body
    };
    let mark_style = TextStyle {
        font_size: Dp(10.0),
        line_height: Some(Dp(12.0)),
        font_weight: BOLD,
        ..types.caption
    };
    let picture = offer
        .icon
        .filter(|_| offer.mark.is_empty())
        .map(Painter::from);
    let icon_size = Ditto::sizes().small_icon;
    let said = if offer.detail.is_empty() {
        offer.text.clone()
    } else {
        format!("{} {}", offer.text, offer.detail)
    };
    let place = Modifier::new()
        .fill_max_width()
        .height(Ditto::sizes().menu_row)
        .background_with_shape(ground, ROW)
        .focus_properties(FocusProperties::new().can_focus(false));
    let pressed = pressable(place, Pressable::new(ROW), move || on_take.call())
        .semantics(SemanticsArgs::labelled(said))
        .padding_symmetric(Dp(12.0), Dp::ZERO);
    spacer().modifier(pressed.draw_behind(move |scope: DrawScope| {
        let px = |dp: f64| Dp(dp).to_pixels_f32();
        let [across, high] = [scope.width, scope.height];
        let gap = px(12.0);
        let middle = |tall: f32| ((high - tall) / 2.0).round();
        let line = |laid: &MeasuredText, ink: Color, from: f32| {
            scope.draw_text(laid, [from, middle(laid.metrics().size[1] as f32)], ink);
        };
        let wide = |laid: &MeasuredText| laid.metrics().size[0] as f32;
        let mut from = 0.0;
        if !offer.mark.is_empty() {
            let tile = px(16.0);
            let ground = tint.with_alpha(0.22);
            scope.draw_round_rect([0.0, middle(tile)], [tile; 2], px(4.0), ground);
            let mark = lines.of(&offer.mark, &[], mark_style, None);
            line(&mark, tint, ((tile - wide(&mark)) / 2.0).round());
            from = tile + gap;
        } else if let Some(picture) = &picture {
            let side = icon_size.to_pixels_f32();
            scope.draw_painter(picture, [0.0, middle(side)], [side; 2], tint);
            from = side + gap;
        }
        // The name has the room it asks for, and the detail what is left.
        let named = lines.within((across - from).trunc(), &offer.text, &marked, name_style);
        line(&named, ink, from);
        let room = (across - from - wide(&named) - gap).trunc();
        if !offer.detail.is_empty() && room > 0.0 {
            let detail = lines.within(room, &offer.detail, &[], types.small);
            line(&detail, quiet, across - wide(&detail));
        }
    }));
}
