//! What says there is more to scroll to.

use compost_components::md3::{
    modifier::ModifierExt as _,
    scrollable::{ScrollState, remember_scroll_state},
};
use compost_ui::{provide_context, use_context};

use crate::kit::*;

/// # scroll_hints
///
/// Says there is more above or below what `state` scrolls: the content itself fades out there into whatever lies behind
/// it, under an arrow that scrolls on when pressed. The hint paints no ground of its own.
///
/// ## Parameters
///
/// - `state` — what scrolls the content.
/// - `content` — what scrolls.
/// - `modifier` — layout around it.
#[compost]
pub fn scroll_hints(
    #[prop(into)] state: ScrollState,
    content: RenderSlot,
    modifier: Option<Modifier>,
) {
    let fast = AnimationSpec::tween(Ditto::motion().fast());
    let shown = |more: bool| if more { 1.0 } else { 0.0 };
    let above = animate_float_as_state(shown(state.can_scroll_backward()), fast);
    let below = animate_float_as_state(shown(state.can_scroll_forward()), fast);
    let step = Dp(240.0).to_pixels_f32();
    boxed()
        .modifier(modifier.unwrap_or_default())
        .children(move || {
            let fades = Modifier::new().vertical_alpha_gradient(move |height| {
                let fade = Dp(40.0).to_pixels_f32().min(height / 2.0) / height;
                let (above, below) = (above.value(), below.value());
                [
                    [0.0, 1.0 - above],
                    [fade / 2.0, 1.0 - 0.85 * above],
                    [fade, 1.0],
                    [1.0 - fade, 1.0],
                    [1.0 - fade / 2.0, 1.0 - 0.85 * below],
                    [1.0, 1.0 - below],
                ]
            });
            boxed().modifier(fades).children_shared(content);
            let arrow = |symbol, share: f32, place, by: f32| {
                if share > 0.0 {
                    boxed()
                        .modifier(pressable(
                            Modifier::new()
                                .align(place)
                                .alpha(share)
                                .padding_all(Dp(2.0))
                                .size(Dp(24.0), Dp(24.0)),
                            Pressable::new(Shape::CAPSULE),
                            move || state.animate_scroll_by(by),
                        ))
                        .alignment(Alignment::Center)
                        .children(move || {
                            icon(symbol)
                                .size(Dp(24.0))
                                .tint(Ditto::colors().on_surface_variant);
                        });
                }
            };
            arrow(
                DittoIcons::KEYBOARD_ARROW_UP,
                above.value(),
                Alignment::TopCenter,
                -step,
            );
            arrow(
                DittoIcons::KEYBOARD_ARROW_DOWN,
                below.value(),
                Alignment::BottomCenter,
                step,
            );
        });
}

/// # scroll_column
///
/// A column that scrolls with its [`scroll_hints`].
///
/// ## Parameters
///
/// - `content` — what scrolls.
/// - `modifier` — layout around it.
/// - `state` — what scrolls it, its own unless given one.
#[compost]
pub fn scroll_column(content: RenderSlot, modifier: Option<Modifier>, state: Option<ScrollState>) {
    let own = remember_scroll_state();
    let state = state.unwrap_or(own);
    provide_context(LocalScroll(state), move || {
        scroll_hints(state, move || {
            column()
                .modifier(Modifier::new().vertical_scroll(state.controller()))
                .children_shared(content);
        })
        .modifier(modifier.unwrap_or_default());
    });
}

/// What a list in a panel lies in and may scroll, as while something is dragged to its edge.
#[derive(Clone, Copy, PartialEq)]
struct LocalScroll(ScrollState);

pub(crate) fn local_scroll() -> Option<ScrollState> {
    use_context::<LocalScroll>().map(|scroll| scroll.get().0)
}
