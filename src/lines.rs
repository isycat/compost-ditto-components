//! Lines of text that are drawn by hand.

use std::rc::Rc;

use compost_components::{
    canvas::{MeasuredText, TextMeasurer},
    md3::text::TextSpan,
};
use compost_ui::use_context;

use crate::kit::*;

/// Single lines of text, each laid out once for all that show the same: a panel of numbers that change as time goes on
/// shows few that were not there a moment ago. The colour is given as they are drawn, except for a part with its own.
#[derive(Clone)]
pub(crate) struct Lines(Rc<TextMeasurer>);

impl PartialEq for Lines {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

const MOST: usize = 1024;

impl Lines {
    pub(crate) fn new() -> Self {
        Self(Rc::new(TextMeasurer::keeping(MOST)))
    }

    /// The lines a [`ditto_theme`](crate::ditto_theme) keeps, for the fonts it draws with.
    pub(crate) fn current() -> Self {
        use_context::<Self>().map_or_else(|| remember(Self::new).get(), |lines| lines.get())
    }

    /// `words` on one line, ended by an ellipsis where it is wider than `room`.
    pub(crate) fn of(
        &self,
        words: &str,
        spans: &[TextSpan],
        style: TextStyle,
        room: Option<f32>,
    ) -> Rc<MeasuredText> {
        self.0.measure_spans(words, spans, style, room)
    }

    /// `words` as wide as they are, or cut to `room`: asked for by themselves first, so that another room is seldom
    /// another line.
    pub(crate) fn within(
        &self,
        room: f32,
        words: &str,
        spans: &[TextSpan],
        style: TextStyle,
    ) -> Rc<MeasuredText> {
        let line = self.of(words, spans, style, None);
        if line.metrics().size[0] as f32 <= room {
            line
        } else {
            self.of(words, spans, style, Some(room.max(0.0)))
        }
    }
}
