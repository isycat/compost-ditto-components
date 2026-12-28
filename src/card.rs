//! A page's panels.

use crate::{card_content, kit::*};

/// Which of a page's grounds a [`card`] is: their corners shrink as they nest.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CardKind {
    /// The main thing of a page.
    Stage,
    /// What a card is unless said otherwise.
    #[default]
    Card,
    /// One thing in a card.
    Item,
}

/// # card
///
/// A page's panel: things that belong together, on a ground of their own, 16 from the next. No line and no shadow. Over
/// a view use a [`panel`](crate::panel()).
///
/// ## Parameters
///
/// - `content` — what it holds.
/// - `modifier` — layout around it.
/// - `title` — its title.
/// - `kind` — which ground it is.
/// - `chosen` — gives it a ring.
/// - `on_click` — what a press anywhere on it does.
#[compost]
pub fn card(
    content: RenderSlot,
    modifier: Option<Modifier>,
    #[prop(into)] title: Option<String>,
    kind: Option<CardKind>,
    chosen: Option<bool>,
    on_click: Option<Callback>,
) {
    let kind = kind.unwrap_or_default();
    let title = title.unwrap_or_default();
    let colors = Ditto::colors();
    let shape = rounded(Dp(match kind {
        CardKind::Stage => 18.0,
        CardKind::Card => 16.0,
        CardKind::Item => 12.0,
    }));
    let ground = if kind == CardKind::Card {
        colors.card
    } else {
        colors.surface_container
    };
    let modifier = modifier.unwrap_or_default();
    let stands = match on_click {
        Some(on_click) => {
            let look = Pressable::new(shape).ground(ground);
            pressable(modifier, look, move || on_click.call())
        }
        None => modifier.background_with_shape(ground, shape),
    };
    let line = if chosen.unwrap_or(false) {
        colors.primary
    } else {
        Color::TRANSPARENT
    };
    boxed()
        .modifier(stands.inside_line(Dp(2.0), line, shape))
        .children(move || {
            let title = title.clone();
            card_content(move || {
                let title = title.clone();
                let whole = Modifier::new().fill_max_width();
                column()
                    .modifier(if kind == CardKind::Item {
                        whole.padding_symmetric(Dp(10.0), Dp(8.0))
                    } else {
                        whole.padding_all(Dp(20.0))
                    })
                    .item_spacing(Dp(8.0))
                    .children(move || {
                        if !title.is_empty() {
                            let types = Ditto::types();
                            text(title.clone())
                                .style(if kind == CardKind::Item {
                                    types.page
                                } else {
                                    types.title
                                })
                                .color(Ditto::colors().on_surface)
                                .lines(2);
                        }
                        content.render();
                    });
            });
        });
}
