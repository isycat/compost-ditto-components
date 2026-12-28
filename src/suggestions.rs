//! What is offered while something is typed.

use std::{cell::RefCell, rc::Rc};

use compost_components::{
    canvas::{DrawScope, MeasuredText},
    md3::{
        modifier::ModifierExt as _,
        scrollable::{ScrollState, remember_scroll_state},
    },
    painter::Painter,
};
use compost_ui::{
    ComputedData, Constraint, FocusProperties, LayoutPolicy, LayoutResult, MOUSE_POINTER_ID,
    MeasurementError, PointerEventPass, PressKeyEventType, Px, PxPosition,
    layout::{MeasureScope, layout},
    modifier::{CursorModifierExt as _, FocusModifierExt as _},
    pointer_input::PointerInputScope,
    popup::PopupPositionPolicy,
    winit::window::CursorIcon,
};

use crate::{
    Along, DittoColors, Hinted, Side, field::found, floating_content, kit::*, layers::layer,
    lines::Lines, middle_scroll, place::Beside, scroll_hints, scroll_hints::FADE, theme::BOLD,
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
/// Only the offers in sight are read, so thousands cost what a few do.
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
    let rows = OfferRows::remember();
    let shown = Shown {
        offers,
        lit,
        row: Ditto::sizes().menu_row.to_px().0,
        most: most.unwrap_or(MOST),
        fade: FADE.to_px().0,
    };
    rows.typed.set_if_changed(typed.unwrap_or_default());
    rows.foot.set_if_changed(foot.unwrap_or_default());
    rows.kept
        .with(|kept| kept.borrow_mut().on_take = Some(on_take));
    show_offers(rows, shown);
    offer_box(
        rows,
        modifier.unwrap_or_default(),
        width.unwrap_or(WIDTH),
        code.unwrap_or(false),
    );
}

/// Puts what is offered now in its place, by itself: it looks at where the list is scrolled to.
#[compost]
fn show_offers(rows: OfferRows, shown: Shown) {
    rows.show(shown);
}

#[compost]
fn offer_box(rows: OfferRows, modifier: Modifier, width: Dp, code: bool) {
    let body = modifier
        .floating(Floating::Menu)
        .width(width)
        .padding_all(Dp(4.0))
        .focus_properties(FocusProperties::new().can_focus(false));
    floating_content(move || {
        column().modifier(body.clone()).children(move || {
            let count = rows.offers.with(|offers| offers.len());
            scroll_hints(Hinted::Rows(rows.scroll, count), move || {
                offer_places(rows, code)
            })
            .modifier(Modifier::new().weight_with_fill(1.0, false));
            offer_foot(rows);
        });
    });
}

/// The list itself, whose rows are drawn all at once.
#[compost]
fn offer_places(rows: OfferRows, code: bool) {
    let ink = OfferInk::of(code);
    let controller = rows.scroll.controller();
    let modifier = middle_scroll(Modifier::new().clip_to_bounds(), rows.scroll)
        .scrollable(controller, true, false)
        .hover_cursor_icon(CursorIcon::Pointer)
        .pointer_input_once(move |scope| rows.follow(scope))
        .draw_behind(move |scope: DrawScope| ink.draw_rows(&scope, rows));
    layout(OfferPlaces { rows })
        .modifier(modifier)
        .child(move || {
            for slot in 0..rows.slots.get() {
                offer_row(rows, slot);
            }
        });
}

/// Stands the places one under another, the first as far up as the list is scrolled into its row.
#[derive(Clone, Copy, PartialEq)]
struct OfferPlaces {
    rows: OfferRows,
}

impl LayoutPolicy for OfferPlaces {
    fn measure(&self, scope: &mut MeasureScope<'_>) -> Result<LayoutResult, MeasurementError> {
        let (rows, row) = (self.rows, self.rows.row.get());
        let (across, down) = (
            scope.parent_constraint().width(),
            scope.parent_constraint().height(),
        );
        let wide = across.max.unwrap_or(across.min);
        let high = down.clamp(Px(rows.natural()));
        scope.placement(|| rows.seen(high.0));
        let each = Constraint::exact(wide, Px(row));
        let mut result = LayoutResult::new(ComputedData {
            width: wide,
            height: high,
        });
        let (cut, filled) = (rows.cut(), rows.filled());
        for (at, slot) in scope.children().into_iter().enumerate() {
            slot.measure(scope, &each)?;
            if at < filled {
                result.place_child(slot, PxPosition::new(Px::ZERO, Px(at as i32 * row - cut)));
            }
        }
        Ok(result)
    }
}

/// The line under the list, which tells which is lit.
#[compost]
fn offer_foot(rows: OfferRows) {
    let foot = rows.foot.get();
    if foot.is_empty() {
        return;
    }
    let around = Padding::new(Dp(12.0), Dp(6.0), Dp(12.0), Dp(4.0));
    text(foot)
        .modifier(Modifier::new().padding(around).fill_max_width())
        .style(Ditto::types().caption)
        .color(Ditto::colors().on_surface_variant);
}

/// What a list is to show.
#[derive(Clone, PartialEq)]
struct Shown {
    offers: Vec<Suggestion>,
    lit: Option<usize>,
    row: i32,
    most: usize,
    fade: i32,
}

/// The offers a list shows, where it is scrolled and what the pointer is on. The places its rows stand in take their
/// offers from here.
#[derive(Clone, Copy, PartialEq)]
struct OfferRows {
    scroll: ScrollState,
    offers: State<Rc<[Suggestion]>>,
    lit: State<Option<usize>>,
    typed: State<String>,
    foot: State<String>,
    /// One row's height, in pixels.
    row: State<i32>,
    most: State<usize>,
    /// How many places for rows there are, never fewer than there were: one more than show at once, as two may show in
    /// part.
    slots: State<usize>,
    /// How far down the list the pointer is, where it is over it, and whether it is pressed there.
    pointer: State<Option<f32>>,
    pressed: State<bool>,
    kept: State<Rc<RefCell<Kept>>>,
}

/// What was shown last, and in how many pixels.
#[derive(Default)]
struct Kept {
    shown: Option<Shown>,
    view: i32,
    on_take: Option<CallbackWith<usize>>,
}

impl OfferRows {
    fn remember() -> Self {
        Self {
            scroll: remember_scroll_state(),
            offers: remember(|| Rc::from([])),
            lit: remember(|| None),
            typed: remember(String::new),
            foot: remember(String::new),
            row: remember(|| 1),
            most: remember(|| 1),
            slots: remember(|| 0),
            pointer: remember(|| None),
            pressed: remember(|| false),
            kept: remember(Rc::default),
        }
    }

    fn count(self) -> usize {
        self.offers.with(|offers| offers.len())
    }

    /// As high as the list is where it has the room.
    fn natural(self) -> i32 {
        self.count().min(self.most.get()) as i32 * self.row.get()
    }

    fn scrolled(self) -> i32 {
        self.scroll.value().round() as i32
    }

    fn first(self) -> usize {
        (self.scrolled() / self.row.get()) as usize
    }

    /// How much of the first row in sight is scrolled away.
    fn cut(self) -> i32 {
        self.scrolled() % self.row.get()
    }

    /// How many places have an offer.
    fn filled(self) -> usize {
        let left = self.count().saturating_sub(self.first());
        self.slots.get().min(left)
    }

    fn show(self, shown: Shown) {
        let kept = self.kept.get();
        let count = shown.offers.len();
        let moved = {
            let mut kept = kept.borrow_mut();
            if kept.shown.as_ref() == Some(&shown) {
                return;
            }
            let high = |shown: &Shown| shown.offers.len().min(shown.most) as i32 * shown.row;
            let before = kept.shown.take();
            let sized = |shown: &Shown| (shown.offers.len(), shown.row, shown.most);
            if before.as_ref().map(sized) != Some(sized(&shown)) {
                kept.view = high(&shown);
            }
            let offers = before.as_ref().map(|before| &before.offers);
            if offers != Some(&shown.offers) {
                self.offers.set(shown.offers.as_slice().into());
            }
            self.lit.set_if_changed(shown.lit);
            self.row.set_if_changed(shown.row);
            self.most.set_if_changed(shown.most);
            let slots = count.min(shown.most) + 1;
            if slots > self.slots.get() {
                self.slots.set(slots);
            }
            kept.shown = Some(shown);
            true
        };
        if moved {
            self.reveal(&kept.borrow());
        }
    }

    /// The list is laid out `high`: less than it asked for in a small window.
    fn seen(self, high: i32) {
        let kept = self.kept.get();
        if kept.borrow().view == high {
            return;
        }
        kept.borrow_mut().view = high;
        self.reveal(&kept.borrow());
    }

    /// Scrolls as little as shows the lit row, the first where none is, clear of the fades at both ends.
    fn reveal(self, kept: &Kept) {
        let Some(shown) = &kept.shown else { return };
        let (row, view, fade) = (shown.row, kept.view, shown.fade);
        let at = shown.lit.unwrap_or(0) as i32;
        let whole = shown.offers.len() as i32 * row;
        let end = (whole - view).max(0);
        let now = self.scroll.value();
        let to = now
            .max(((at + 1) * row + fade - view) as f32)
            .min((at * row - fade) as f32)
            .clamp(0.0, end as f32);
        self.scroll.controller().with_mut(|scroll| {
            scroll.override_child_size(ComputedData {
                width: Px::ZERO,
                height: Px(whole),
            });
            if to != now {
                scroll.set_scroll_position(PxPosition::from_f32_xy(0.0, -to));
            }
        });
    }

    /// The offer in the `slot`th place from the top.
    fn offer_in(self, slot: usize) -> Option<Suggestion> {
        let at = self.first() + slot;
        self.offers.with(|offers| offers.get(at).cloned())
    }

    /// The step of tone the pointer lays over the row in the `slot`th place.
    fn state_in(self, slot: usize, colors: &DittoColors) -> Option<Color> {
        let under = self.pointer.get().and_then(|down| self.under(down));
        (under == Some(self.first() + slot)).then(|| {
            if self.pressed.get() {
                colors.state_pressed
            } else {
                colors.state_hover
            }
        })
    }

    fn take(self, at: usize) {
        let on_take = self.kept.with(|kept| kept.borrow().on_take);
        if let Some(on_take) = on_take {
            on_take.call(at);
        }
    }

    /// The offer under `down` in the list: another as the list scrolls, though the pointer rests.
    fn under(self, down: f32) -> Option<usize> {
        let at = (down + self.scrolled() as f32) / self.row.get() as f32;
        (at >= 0.0 && (at as usize) < self.count()).then_some(at as usize)
    }

    fn named(self, at: usize) -> Option<String> {
        self.offers
            .with(|offers| offers.get(at).map(|offer| offer.text.clone()))
    }

    /// What the pointer is on, and the offer it is pressed and let go on: rows show new offers as one types, and a press
    /// takes only the one it began on.
    async fn follow(self, mut scope: PointerInputScope) {
        let mut begun: Option<(usize, Option<String>)> = None;
        loop {
            let mut event = scope.await_pointer_event(PointerEventPass::Main).await;
            if event.is_cancelled() {
                return;
            }
            let Some(change) = event.changes.first() else {
                continue;
            };
            let mouse = change.pointer_id == MOUSE_POINTER_ID;
            let down = event
                .cursor_position
                .filter(|_| event.is_pointer_inside() && !event.is_exit())
                .map(|at| at.y);
            let at = down.and_then(|down| self.under(down));
            // The list's own scrolling hears a movement after this: a finger that scrolls has come for no offer.
            if begun.is_some() && event.is_move() {
                scope.await_pointer_event(PointerEventPass::Final).await;
            }
            if event.is_press() && !event.is_consumed() {
                if let Some(at) = at
                    && (!mouse || event.is_pressed(PressKeyEventType::Left))
                {
                    begun = Some((at, self.named(at)));
                    event.consume();
                }
            } else if event.is_release() && !event.is_consumed() {
                if let Some((was, name)) = begun.take() {
                    event.consume();
                    if at == Some(was) && self.named(was) == name {
                        self.take(was);
                    }
                }
            } else if begun
                .as_ref()
                .is_some_and(|(was, _)| at != Some(*was) || event.is_consumed())
            {
                // Dragged off it, or taken by the list's scrolling.
                begun = None;
            }
            let shown = down.filter(|_| at.is_some() && (mouse || begun.is_some()));
            self.pointer.set_if_changed(shown);
            self.pressed.set_if_changed(begun.is_some());
        }
    }
}

/// The `slot`th place from the top, for a screen reader; the list draws them all at once.
#[compost]
fn offer_row(rows: OfferRows, slot: usize) {
    let said = rows.offer_in(slot).map(|offer| {
        if offer.detail.is_empty() {
            offer.text
        } else {
            format!("{} {}", offer.text, offer.detail)
        }
    });
    let modifier = match said {
        Some(said) => Modifier::new().semantics(SemanticsArgs {
            role: Some(Role::Button),
            on_click: Some(Callback::new(move || rows.take(rows.first() + slot))),
            ..SemanticsArgs::labelled(said)
        }),
        None => Modifier::new(),
    };
    spacer().modifier(modifier);
}

/// What the rows are drawn with.
#[derive(Clone, PartialEq)]
struct OfferInk {
    colors: DittoColors,
    name: TextStyle,
    detail: TextStyle,
    mark: TextStyle,
    icon: Dp,
    lines: Lines,
}

impl OfferInk {
    fn of(code: bool) -> Self {
        let types = Ditto::types();
        let name = if code {
            TextStyle {
                font_size: Dp(12.0),
                ..types.code
            }
        } else {
            types.body
        };
        let mark = TextStyle {
            font_size: Dp(10.0),
            line_height: Some(Dp(12.0)),
            font_weight: BOLD,
            ..types.caption
        };
        Self {
            colors: Ditto::colors(),
            name,
            detail: types.small,
            mark,
            icon: Ditto::sizes().small_icon,
            lines: Lines::current(),
        }
    }

    fn draw_rows(&self, scope: &DrawScope, rows: OfferRows) {
        let (row, cut) = (rows.row.get(), rows.cut());
        for slot in 0..rows.filled() {
            let top = (slot as i32 * row - cut) as f32;
            let Some(offer) = rows.offer_in(slot).filter(|_| top < scope.height) else {
                break;
            };
            let mut place = scope.translated(0.0, top);
            place.height = row as f32;
            let lit = rows.lit.get() == Some(rows.first() + slot);
            let state = rows.state_in(slot, &self.colors);
            rows.typed
                .with(|typed| self.draw(&place, &offer, typed, lit, state));
        }
    }

    fn draw(
        &self,
        scope: &DrawScope,
        offer: &Suggestion,
        typed: &str,
        lit: bool,
        state: Option<Color>,
    ) {
        let colors = &self.colors;
        let main = if lit {
            colors.on_primary_container
        } else {
            colors.on_surface
        };
        let quiet = if lit { main } else { colors.on_surface_variant };
        let tint = offer.icon_color.unwrap_or(quiet);
        let px = |dp: f64| Dp(dp).to_pixels_f32();
        let size = [scope.width, scope.height];
        let corner = px(12.0);
        if lit {
            scope.draw_round_rect([0.0; 2], size, corner, colors.primary_container);
        }
        if let Some(state) = state {
            scope.draw_round_rect([0.0; 2], size, corner, state);
        }
        let (pad, gap) = (px(12.0), px(12.0));
        let across = scope.width - pad * 2.0;
        let middle = |tall: f32| ((scope.height - tall) / 2.0).round();
        let line = |laid: &MeasuredText, ink: Color, from: f32| {
            let top = middle(laid.metrics().size[1] as f32);
            scope.draw_text(laid, [pad + from, top], ink);
        };
        let wide = |laid: &MeasuredText| laid.metrics().size[0] as f32;
        let mut from = 0.0;
        if !offer.mark.is_empty() {
            let tile = px(16.0);
            let ground = tint.with_alpha(0.22);
            scope.draw_round_rect([pad, middle(tile)], [tile; 2], px(4.0), ground);
            let mark = self.lines.of(&offer.mark, &[], self.mark, None);
            line(&mark, tint, ((tile - wide(&mark)) / 2.0).round());
            from = tile + gap;
        } else if let Some(symbol) = offer.icon {
            let side = self.icon.to_pixels_f32();
            let picture = Painter::from(symbol);
            scope.draw_painter(&picture, [pad, middle(side)], [side; 2], tint);
            from = side + gap;
        }
        // The name has the room it asks for, and the detail what is left.
        let marked = found(&offer.text, typed, if lit { main } else { colors.primary });
        let most = (across - from).trunc();
        let named = self.lines.within(most, &offer.text, &marked, self.name);
        line(&named, main, from);
        let room = (across - from - wide(&named) - gap).trunc();
        if !offer.detail.is_empty() && room > 0.0 {
            let detail = self.lines.within(room, &offer.detail, &[], self.detail);
            line(&detail, quiet, across - wide(&detail));
        }
    }
}
