//! What a list says where it has nothing.

use compost_components::md3::text::TextAlign;

use crate::{button, kit::*, theme::SEMI_BOLD};

/// # empty_state
///
/// What a list says where it has nothing.
///
/// Nothing yet offers to add, nothing found to widen the search, and nothing to do offers nothing.
///
/// ## Parameters
///
/// - `words` — what would be here.
/// - `modifier` — layout around it.
/// - `about` — the first step.
/// - `action` — what the button that takes it says; without it there is none.
/// - `icon` — a picture before the button's words.
/// - `on_action` — takes it.
/// - `picture` — stands over it, on a page.
#[compost]
pub fn empty_state(
    #[prop(into)] words: String,
    modifier: Option<Modifier>,
    #[prop(into)] about: Option<String>,
    #[prop(into)] action: Option<String>,
    icon: Option<Symbol>,
    on_action: Option<Callback>,
    picture: Option<RenderSlot>,
) {
    let about = about.unwrap_or_default();
    let action = action.unwrap_or_default();
    boxed()
        .modifier(
            modifier
                .unwrap_or_default()
                .fill_max_width()
                .padding_all(Dp(20.0)),
        )
        .alignment(Alignment::Center)
        .children(move || {
            let (words, about, action) = (words.clone(), about.clone(), action.clone());
            column()
                .modifier(Modifier::new().size_in(None, Some(Dp(280.0)), None, None))
                .item_spacing(Dp(8.0))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    if let Some(picture) = picture {
                        boxed()
                            .modifier(
                                Modifier::new()
                                    .padding(Padding::new(Dp::ZERO, Dp::ZERO, Dp::ZERO, Dp(8.0)))
                                    .size(Dp(96.0), Dp(72.0)),
                            )
                            .children_shared(picture);
                    }
                    let (body, colors) = (Ditto::types().body, Ditto::colors());
                    let mut heavy = body;
                    heavy.font_weight = SEMI_BOLD;
                    text(words.clone())
                        .style(heavy)
                        .align(TextAlign::Center)
                        .color(colors.on_surface)
                        .lines(2);
                    if !about.is_empty() {
                        text(about.clone())
                            .style(body)
                            .align(TextAlign::Center)
                            .color(colors.on_surface_variant)
                            .lines(4);
                    }
                    if !action.is_empty() {
                        button(action.clone(), move || {
                            if let Some(on_action) = on_action {
                                on_action.call();
                            }
                        })
                        .icon_optional(icon);
                    }
                });
        });
}
