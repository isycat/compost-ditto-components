//! What must be answered before going on.

use compost_ui::{FocusTraversalPolicy, modifier::FocusModifierExt as _, provide_context};

use crate::{
    answer_row,
    drags::{Dragging, Step, on_drag},
    drawing::{Backdrop, blurs, over_backdrop},
    floating_content, icon_button,
    kit::*,
    motion::{STANDARD, cubic, play},
    scroll_column,
};

/// How wide a [`dialog`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DialogWidth;

impl DialogWidth {
    /// One that asks a question.
    pub const QUESTION: Dp = Dp(440.0);
    /// One with fields.
    pub const FORM: Dp = Dp(600.0);
}

/// # dialog_layer
///
/// Holds a window's content and, over it, its dialogs, which blur what they lie on. Where a window shows its dialogs
/// otherwise nothing is blurred and they take the panels' ground.
///
/// ## Parameters
///
/// - `dialogs` — those that are open.
/// - `content` — the window's, which draws its own ground.
/// - `modifier` — layout around it.
#[compost]
pub fn dialog_layer(dialogs: RenderSlot, content: RenderSlot, modifier: Option<Modifier>) {
    boxed()
        .modifier(modifier.unwrap_or_default())
        .children(move || {
            boxed()
                .modifier(Modifier::new().match_parent_size())
                .children_shared(content);
            provide_context(Backdrop, || dialogs.render());
        });
}

/// # dialog
///
/// A question that must be answered before going on: its title asks it by the thing's name, and its buttons are named
/// after what comes of them.
///
/// Enter runs the main one and Escape cancels. Show it in a [`dialog_layer`], one at a time. Try a prompt, a
/// [`panel`](crate::panel()) or undo first.
///
/// ## Parameters
///
/// - `title` — the question.
/// - `main` — what the main button says.
/// - `on_main` — does it.
/// - `on_cancel` — closes it with nothing done.
/// - `modifier` — layout around it.
/// - `about` — what depends on it.
/// - `width` — one of [`DialogWidth`].
/// - `cancel` — what the other button says.
/// - `deletes` — whether the main button deletes something.
/// - `enabled` — whether it can be done now.
/// - `busy` — its work runs.
/// - `aside` — another way out, at the left and never the default.
/// - `content` — what else it holds.
#[compost]
pub fn dialog(
    #[prop(into)] title: String,
    #[prop(into)] main: String,
    on_main: Callback,
    on_cancel: Callback,
    modifier: Option<Modifier>,
    #[prop(into)] about: Option<String>,
    width: Option<Dp>,
    #[prop(into)] cancel: Option<String>,
    deletes: Option<bool>,
    enabled: Option<bool>,
    busy: Option<bool>,
    aside: Option<RenderSlot>,
    content: Option<RenderSlot>,
) {
    let about = about.unwrap_or_default();
    let enabled = enabled.unwrap_or(true);
    let busy = busy.unwrap_or(false);
    let width = width.unwrap_or(DialogWidth::QUESTION);
    dialog_frame(
        title,
        move || on_cancel.call(),
        move || {
            let about = about.clone();
            // Leaves room for the focus ring of what stands at its edge.
            column()
                .modifier(Modifier::new().weight_with_fill(1.0, false))
                .children(move || {
                    let about = about.clone();
                    scroll_column(move || {
                        let about = about.clone();
                        column()
                            .modifier(
                                Modifier::new()
                                    .fill_max_width()
                                    .padding(room(24.0, 2.0, 24.0, 4.0)),
                            )
                            .item_spacing(Dp(8.0))
                            .children(move || {
                                if !about.is_empty() {
                                    text(about.clone())
                                        .color(Ditto::colors().on_surface_variant)
                                        .lines(8);
                                }
                                if let Some(content) = content {
                                    content.render();
                                }
                            });
                    })
                    .modifier(Modifier::new().fill_max_width());
                });
        },
    )
    .modifier(modifier.unwrap_or_default().width(width))
    .on_enter(move || {
        if enabled && !busy {
            on_main.call();
        }
    })
    .foot(move || {
        answer_row(main.clone(), move || on_main.call())
            .on_cancel(move || on_cancel.call())
            .cancel_optional(cancel.clone())
            .enabled(enabled)
            .busy(busy)
            .gap(Dp(8.0))
            .deletes(deletes.unwrap_or(false))
            .aside_shared(aside.unwrap_or_else(RenderSlot::empty));
    });
}

/// # dialog_frame
///
/// What every dialog is: its ground, heading and foot, over a shaded window.
///
/// It is dragged by its heading, keeps the focus inside, and by touch it is a sheet from the bottom.
///
/// ## Parameters
///
/// - `title` — its title.
/// - `on_close` — what Escape does.
/// - `content` — what it holds, one under the other.
/// - `modifier` — its size.
/// - `under` — more words under its title.
/// - `closes` — puts a cross in the heading, where the foot has no Cancel.
/// - `on_enter` — what Enter does, where what has the keys doesn't use it.
/// - `heading` — what stands at the right of its title.
/// - `foot` — its answers.
#[compost]
pub fn dialog_frame(
    #[prop(into)] title: String,
    on_close: Callback,
    content: RenderSlot,
    modifier: Option<Modifier>,
    #[prop(into)] under: Option<String>,
    closes: Option<bool>,
    on_enter: Option<Callback>,
    heading: Option<RenderSlot>,
    foot: Option<RenderSlot>,
) {
    let touch = Ditto::touch();
    let keys = remember(FocusRequester::new).get();
    let opened = remember(|| 0.0_f64);
    let length = Ditto::motion().standard();
    launch((), async move {
        keys.request_focus();
        play(length, |gone| {
            opened.set_if_changed(cubic(STANDARD, gone));
        })
        .await;
    });
    let by = remember(|| [0.0_f32; 2]);
    let size = remember(|| [0.0_f32; 2]);
    let place = remember(|| [0.0_f32; 2]);
    let scrim = Ditto::colors().scrim;
    let blurs = blurs();

    let mut shaded = on_size(Modifier::new().fill_max_size(), move |across, tall| {
        place.set_if_changed([across, tall]);
    });
    let opening = opened.get() as f32;
    if opening < 1.0 {
        shaded = shaded.alpha(opening);
    }
    if !blurs {
        shaded = shaded.background(scrim);
    }
    let edge = if touch { Dp::ZERO } else { Dp(16.0) };
    let stands = if touch {
        Alignment::BottomCenter
    } else {
        Alignment::Center
    };
    let modifier = modifier.unwrap_or_default();
    let title = title.clone();
    let under = under.unwrap_or_default();
    let closes = closes.unwrap_or(false);
    let shape = if touch {
        corners([18.0, 18.0, 0.0, 0.0].map(Dp))
    } else {
        Floating::Dialog.shape()
    };
    let scale = move || 1.0 - 0.04 * (1.0 - opened.get() as f32);
    let dialog = RenderSlot::new(move || {
        let heard = on_keys(Modifier::new(), move |stroke| {
            if !stroke.down() {
                return false;
            }
            match stroke.named() {
                Some(NamedKey::Enter) => {
                    if let Some(on_enter) = on_enter {
                        on_enter.call();
                    }
                }
                Some(NamedKey::Escape) => on_close.call(),
                _ => return false,
            }
            true
        });
        let keyed = heard
            .on_focus_changed(move |now: compost_ui::FocusState| {
                // A field that lets go of the keyboard leaves it to the dialog.
                if !now.has_focus() && opened.get() > 0.0 {
                    keys.request_focus();
                }
            })
            .focus_group(None)
            .focus_traversal_policy(
                FocusTraversalPolicy::linear()
                    .wrap(true)
                    .tab_navigation(true),
            );
        // Itself has the keys at first, and none of its buttons.
        let itself = Modifier::new().focus_requester(keys).focusable();
        let grounded = if blurs {
            over_backdrop(itself, shape, true)
        } else {
            itself.floating_in(Floating::Dialog, shape)
        };
        let sized = if touch {
            grounded.fill_max_width()
        } else {
            grounded
                .then(modifier.clone())
                .size_in(None, Some(Dp(1400.0)), None, None)
        };
        let [across, down] = by.get().map(|by| Dp::from_pixels_f32(by.round()));
        let moved = on_size(keyed.offset(across, down), move |across, tall| {
            size.set_if_changed([across, tall]);
        });
        let (title, under) = (title.clone(), under.clone());
        let drawn = RenderSlot::new(move || {
            let (title, under) = (title.clone(), under.clone());
            boxed().modifier(sized.clone()).children(move || {
                let (title, under) = (title.clone(), under.clone());
                floating_content(move || {
                    let (title, under) = (title.clone(), under.clone());
                    column().children(move || {
                        dialog_heading(title.clone(), under.clone(), by, size, place)
                            .on_close_optional(closes.then_some(on_close))
                            .heading_shared(heading.unwrap_or_else(RenderSlot::empty));
                        content.render();
                        if let Some(foot) = foot {
                            boxed()
                                .modifier(
                                    Modifier::new()
                                        .fill_max_width()
                                        .padding(room(24.0, 12.0, 20.0, 20.0)),
                                )
                                .children_shared(foot);
                        }
                    });
                });
            });
        });
        boxed()
            .modifier(moved)
            .propagate_min_constraints(true)
            .children(move || {
                compost_ui::scaled_box(scale()).child(move || drawn.render());
            });
    });
    boxed()
        .modifier(shaded.block_touch_propagation())
        .children(move || {
            let edges = Modifier::new().padding_all(edge);
            boxed()
                .modifier(Modifier::new().fill_max_size().then(edges.clone()))
                .alignment(stands)
                .children_shared(dialog);
            if blurs {
                shade_round(size.get(), shape, scrim, stands, edges)
                    .by(by.get())
                    .scale(scale());
            }
        });
}

/// Shades the room round a dialog of `shape` and `size` that stands in it by `alignment` and `under`, and is moved
/// by `by` and drawn at `scale`. It is drawn after the dialog, for what the dialog blurs is not shaded.
#[compost]
pub(crate) fn shade_round(
    size: [f32; 2],
    shape: Shape,
    scrim: Color,
    alignment: Alignment,
    under: Modifier,
    by: Option<[f32; 2]>,
    scale: Option<f32>,
) {
    let [across, tall] = size.map(Dp::from_pixels_f32);
    let [right, down] = by
        .unwrap_or_default()
        .map(|by| Dp::from_pixels_f32(by.round()));
    let clipped = Modifier::new().match_parent_size().clip_to_bounds();
    boxed()
        .modifier(clipped.then(under))
        .alignment(alignment)
        .children(move || {
            boxed()
                .modifier(Modifier::new().offset(right, down))
                .children(move || {
                    compost_ui::scaled_box(scale.unwrap_or(1.0)).child(move || {
                        spacer().modifier(
                            Modifier::new()
                                .required_size(across, tall)
                                .outside_line(shape, Dp(10_000.0), scrim)
                                .outside_line(shape, Dp(1.0), Ditto::colors().line),
                        );
                    });
                });
        });
}

#[compost]
fn dialog_heading(
    title: String,
    under: String,
    by: State<[f32; 2]>,
    size: State<[f32; 2]>,
    place: State<[f32; 2]>,
    on_close: Option<Callback>,
    heading: Option<RenderSlot>,
) {
    let mut stands = Modifier::new()
        .fill_max_width()
        .size_in(None, None, Some(Dp(56.0)), None);
    let hears = CallbackWith::new(move |now: Dragging| {
        match now.step {
            Step::Move => {
                let (size, place) = (size.get(), place.get());
                by.set_if_changed(std::array::from_fn(|i| {
                    // Its heading stays where it can be taken hold of again.
                    let far = ((place[i] - size[i]) / 2.0).max(0.0);
                    (by.get()[i] + now.by[i]).clamp(-far, far)
                }));
            }
            _ => {}
        }
        true
    });
    if !Ditto::touch() {
        stands = on_drag(stands, hears, None);
    }
    row()
        .modifier(stands.padding(room(24.0, 12.0, 14.0, 8.0)))
        .item_spacing(Dp(8.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            let (title, under) = (title.clone(), under.clone());
            column()
                .modifier(Modifier::new().weight(1.0))
                .children(move || {
                    text(title.clone())
                        .style(Ditto::types().headline)
                        .color(Ditto::colors().on_surface)
                        .lines(3);
                    if !under.is_empty() {
                        text(under.clone()).color(Ditto::colors().on_surface_variant);
                    }
                });
            if let Some(heading) = heading {
                heading.render();
            }
            if let Some(on_close) = on_close {
                icon_button(DittoIcons::CLOSE, Ditto::words().close(), move || {
                    on_close.call();
                });
            }
        });
}
