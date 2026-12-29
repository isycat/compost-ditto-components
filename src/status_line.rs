//! Quiet facts at the foot of the window.

use crate::{Handler, MenuEntry, Side, Tone, badge::dot, kit::*, menu, tooltip};

/// One thing a [`status_line`] says: what is chosen, where the pointer is, the zoom.
#[derive(Clone, PartialEq)]
pub struct Fact {
    /// What it says.
    pub text: String,
    /// The least room it takes, so that a number that changes moves nothing.
    pub slot: Dp,
    /// What it is, where the text alone does not say.
    pub tip: String,
    /// A state, whose dot stands before its word.
    pub state: Option<Tone>,
    /// What it can be changed to: units, zoom, encoding, language, branch.
    pub menu: Option<Handler<(), Vec<MenuEntry>>>,
    /// Goes to what it counts, as problems.
    pub on_click: Option<Handler>,
}

impl Fact {
    /// Says `text`.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            slot: Dp::ZERO,
            tip: String::new(),
            state: None,
            menu: None,
            on_click: None,
        }
    }

    /// The least room it takes.
    pub fn slot(mut self, slot: Dp) -> Self {
        self.slot = slot;
        self
    }

    /// What it is.
    pub fn tip(mut self, tip: impl Into<String>) -> Self {
        self.tip = tip.into();
        self
    }

    /// The state it tells of.
    pub fn state(mut self, state: Tone) -> Self {
        self.state = Some(state);
        self
    }

    /// What it can be changed to.
    pub fn menu(mut self, menu: impl Fn() -> Vec<MenuEntry> + 'static) -> Self {
        self.menu = Some(Handler::new(move |()| menu()));
        self
    }

    /// Goes to what it counts.
    pub fn on_click(mut self, goes: impl Fn() + 'static) -> Self {
        self.on_click = Some(Handler::new(move |()| goes()));
        self
    }
}

/// # status_line
///
/// Quiet facts at the foot of the window: at the left the state with its dot, the jobs that run, and what is chosen; at
/// the right where the pointer is, what the document is, and the zoom last. Docked programs have it as a strip.
///
/// ## Parameters
///
/// - `left` — what stands at the left.
/// - `right` — what stands at the right.
/// - `modifier` — layout around it.
/// - `on_view` — for a program with a view: flat text on that view, 16 from its bottom left corner, with nothing behind
///   it.
/// - `jobs` — the jobs that run, after what stands at the left.
#[compost]
pub fn status_line(
    left: Vec<Fact>,
    right: Vec<Fact>,
    modifier: Option<Modifier>,
    on_view: Option<bool>,
    jobs: Option<RenderSlot>,
) {
    let on_view = on_view.unwrap_or(false);
    let modifier = modifier.unwrap_or_default();
    let stands = if on_view {
        modifier.padding(Padding::new(Dp(16.0), Dp::ZERO, Dp::ZERO, Dp(16.0)))
    } else {
        modifier
            .fill_max_width()
            .size_in(None, None, Some(Dp(24.0)), None)
            .background(Ditto::colors().surface_container)
            .padding_symmetric(Dp(12.0), Dp::ZERO)
    };
    row()
        .modifier(stands)
        .item_spacing(Dp(14.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            for (at, fact) in left.iter().enumerate() {
                key((false, at), || {
                    said(fact.clone());
                });
            }
            if let Some(jobs) = jobs {
                jobs.render();
            }
            if !on_view {
                spacer().modifier(Modifier::new().weight(1.0));
            }
            for (at, fact) in right.iter().enumerate() {
                key((true, at), || {
                    said(fact.clone());
                });
            }
        });
}

#[compost]
fn said(fact: Fact) {
    let open = remember(|| false);
    tooltip(fact.tip.clone(), move || {
        let presses = fact.on_click.is_some() || fact.menu.is_some();
        let height = if Ditto::touch() && presses {
            48.0
        } else {
            24.0
        };
        let mut stands = Modifier::new().height(Dp(height));
        if presses {
            if fact.on_click.is_none() {
                stands = menu_trigger(stands, open.get());
            }
            let on_click = fact.on_click.clone();
            let look = Pressable::new(rounded(Dp(4.0)));
            stands = pressable(stands, look, move || match &on_click {
                Some(on_click) => on_click.call(()),
                None => open.set(!open.get()),
            });
        }
        let fact = fact.clone();
        row()
            .modifier(stands)
            .item_spacing(Dp(6.0))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .children(move || {
                if let Some(state) = fact.state {
                    dot(state);
                }
                text(fact.text.clone())
                    .modifier(Modifier::new().size_in(Some(fact.slot), None, None, None))
                    .style(TextStyle {
                        font_features: Some("tnum"),
                        ..Ditto::types().caption
                    })
                    .color(Ditto::colors().on_surface_variant);
                if let Some(entries) = fact.menu.clone().filter(|_| open.get()) {
                    menu(move || open.set(false), move || entries.call(())).side(Side::Above);
                }
            });
    })
    .side(Side::Above);
}
