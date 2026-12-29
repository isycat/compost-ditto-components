//! The number of the current tool, beside what it changes.

use crate::{
    Elevation, Limits, Measure, Shared,
    kit::*,
    number_field::number_box,
    typed::{Chosen, Typing},
};

/// Lets digits pressed over the view go to its [`on_model_field`]: the view hands its keys to
/// [`keyed`](Self::keyed) first.
#[derive(Clone, Copy, PartialEq)]
pub struct OnModelKeys(State<Option<Typing>>);

impl OnModelKeys {
    /// Keeps them for as long as what calls this stands.
    pub fn remember() -> Self {
        Self(remember(|| None))
    }

    /// Types a digit, a point or a minus into the field, taking the keyboard there. False for any other key, or with
    /// no field.
    pub fn keyed(self, event: &KeyEvent) -> bool {
        let Some(field) = self.0.get() else {
            return false;
        };
        if !event.is_key_down()
            || (event.is_ctrl_pressed() || event.is_meta_pressed())
            || event.is_alt_pressed()
            || field.focused()
        {
            return false;
        }
        let Some(sign) = event
            .character()
            .filter(|sign| sign.is_ascii_digit() || ".,-(".contains(*sign))
        else {
            return false;
        };
        field.requester.request_focus();
        field.select(Chosen::All);
        field.put(&sign.to_string());
        true
    }
}

/// The field digits go to, for as long as it stands.
struct Heard(OnModelKeys, Typing);

impl Drop for Heard {
    fn drop(&mut self) {
        let keys = self.0.0;
        if keys.is_alive() && keys.get() == Some(self.1) {
            keys.set(None);
        }
    }
}

/// # on_model_field
///
/// The number of the current tool, beside what it changes: a [`number_field`](crate::number_field()) itself, on a
/// ground of its own with a shadow, and nothing round it. Place it 24 from the handle.
///
/// ## Parameters
///
/// - `value` — the number, or that the chosen things disagree.
/// - `on_set` — takes it once it is kept.
/// - `name` — what it is, for who cannot see it.
/// - `modifier` — layout around it.
/// - `unit` — what it is measured in.
/// - `on_live` — hears it while it changes.
/// - `on_apply` — Enter in it applies the tool.
/// - `limits` — where it goes from and to.
/// - `step` — what the arrows and 4 dp of dragging change it by, 1 unless said otherwise.
/// - `decimals` — the most digits shown after the point, 2 unless said otherwise.
/// - `sum` — the sum as it was typed.
/// - `on_sum` — keeps what was typed too.
/// - `written` — makes the unit a part of the text.
/// - `axis` — the colour of its axis, which says which it is.
/// - `word` — names what is no axis: Radius.
/// - `width` — how wide it is, 112 dp unless said otherwise.
/// - `dragged` — whether its handle is dragged: it fades to 40% meanwhile.
/// - `keys` — lets digits pressed over the view go to it.
/// - `focused` — takes the keyboard as it appears, its number chosen.
/// - `error` — what is wrong with the number that stands.
#[compost]
pub fn on_model_field(
    #[prop(into)] value: Shared<f64>,
    on_set: CallbackWith<f64>,
    #[prop(into)] name: String,
    modifier: Option<Modifier>,
    unit: Option<Measure>,
    on_live: Option<CallbackWith<f64>>,
    on_apply: Option<Callback>,
    limits: Option<Limits>,
    step: Option<f64>,
    decimals: Option<usize>,
    #[prop(into)] sum: Option<String>,
    on_sum: Option<CallbackWith<Option<String>>>,
    written: Option<bool>,
    axis: Option<Color>,
    #[prop(into)] word: Option<String>,
    width: Option<Dp>,
    dragged: Option<bool>,
    keys: Option<OnModelKeys>,
    focused: Option<bool>,
    #[prop(into)] error: Option<String>,
) {
    let typing = Typing::remember();
    if let Some(keys) = keys {
        remember(|| {
            keys.0.set(Some(typing));
            Heard(keys, typing)
        });
    }
    let focused = focused.unwrap_or(false);
    launch((), async move {
        if focused {
            typing.requester.request_focus();
            typing.select(Chosen::All);
        }
    });
    let faded = dragged.unwrap_or(false);
    let seen =
        animate_float_as_state(if faded { 0.4 } else { 1.0 }, AnimationSpec::default()).value();
    let shape = rounded(Ditto::sizes().field_radius);
    number_box(typing, value, on_set, name)
        .modifier(
            modifier
                .unwrap_or_default()
                .alpha(seen)
                .width(width.unwrap_or(Dp(112.0)))
                .outer_shadow(Elevation::Panel, shape),
        )
        .unit_optional(unit)
        .on_live_optional(on_live)
        .limits_optional(limits)
        .step_optional(step)
        .decimals_optional(decimals)
        .sum_optional(sum)
        .on_sum_optional(on_sum)
        .written_optional(written)
        .axis_optional(axis)
        .word_optional(word)
        .error_optional(error)
        .ground(Ditto::colors().surface_lowest)
        .leaves(false)
        .on_enter(move || {
            if let Some(on_apply) = on_apply {
                on_apply.call();
            }
            true
        });
}
