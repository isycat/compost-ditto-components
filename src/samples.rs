//! Every part with everything it takes, as a gallery shows it.

use std::rc::Rc;

use crate::kit::*;

mod actions;
pub(crate) mod canvas;
pub(crate) mod fields;
mod files;
mod frame;
mod lists;
pub(crate) mod memory_disk;
mod popups;
mod windows;

/// What a gallery draws of one part, on `width` by `height` dp.
#[derive(Clone)]
pub struct Sample {
    /// The part's name.
    pub name: &'static str,
    /// How wide it is drawn.
    pub width: u32,
    /// How high it is drawn.
    pub height: u32,
    /// Draws it.
    pub look: Rc<dyn Fn()>,
}

impl Sample {
    fn new(name: &'static str, height: u32, look: impl Fn() + 'static) -> Self {
        Self {
            name,
            width: 720,
            height,
            look: Rc::new(look),
        }
    }

    fn width(mut self, width: u32) -> Self {
        self.width = width;
        self
    }
}

/// Every sample there is.
pub fn samples() -> Vec<Sample> {
    [
        actions::samples(),
        fields::samples(),
        windows::samples(),
        popups::samples(),
        lists::samples(),
        frame::samples(),
        files::samples(),
        canvas::samples(),
    ]
    .concat()
}

/// Rows of a sample.
#[compost]
fn rows(content: RenderSlot, gap: Option<f64>) {
    column()
        .item_spacing(Dp(gap.unwrap_or(12.0)))
        .children_shared(content);
}

/// Parts of a sample on one line.
#[compost]
fn line(content: RenderSlot, gap: Option<f64>) {
    row()
        .item_spacing(Dp(gap.unwrap_or(12.0)))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children_shared(content);
}

/// Owned words.
fn words(words: &[&str]) -> Vec<String> {
    words.iter().map(|&word| word.to_owned()).collect()
}

/// Takes what a part tells, and does nothing with it.
fn heard<T>(_: T) {}

/// What a part does when pressed: nothing.
fn nothing() {}
