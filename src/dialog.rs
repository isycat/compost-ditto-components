//! What must be answered before going on.

use compost_foundation::pointer_gestures::{
    DragGestureConfig, TapHandlers, detect_double_tap_gestures, detect_drag_gestures,
};
use compost_ui::{
    FocusProperties, FocusTraversalPolicy, Px, PxPosition, modifier::FocusModifierExt as _,
    popup::popup_depth, provide_context,
};

use crate::{
    answer_row,
    drawing::{Backdrop, Shade},
    floating_content, icon_button,
    kit::*,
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
                .modifier(Modifier::new().match_parent_size().keep_backdrop())
                .children_shared(content);
            provide_context(Backdrop { within: None }, || dialogs.render());
        });
}

/// # behind_popups
///
/// Holds a window's `content` where its dialogs are popups that the same surface draws: opened from anywhere in it, they
/// blur it as those of a [`dialog_layer`] do. A dialog that is no popup would lie behind itself, and blurs nothing.
///
/// ## Parameters
///
/// - `content` — the window's, which draws its own ground.
/// - `modifier` — layout around it.
#[compost]
pub fn behind_popups(content: RenderSlot, modifier: Option<Modifier>) {
    let backdrop = Backdrop {
        within: Some(popup_depth()),
    };
    boxed()
        .modifier(modifier.unwrap_or_default().keep_backdrop())
        .propagate_min_constraints(true)
        .children(move || provide_context(backdrop, || content.render()));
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
                            .modifier(Modifier::new().fill_max_width().padding(Padding::new(
                                Dp(24.0),
                                Dp(2.0),
                                Dp(24.0),
                                Dp(4.0),
                            )))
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
/// - `mark` — stands before the title, as the mark of what failed.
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
    mark: Option<RenderSlot>,
    foot: Option<RenderSlot>,
) {
    let touch = Ditto::touch();
    let keys = remember(FocusRequester::new).get();
    let opened = remember_animatable(0.0_f32);
    let slow = Ditto::motion().standard();
    launch((), async move {
        keys.request_focus();
        opened.animate_to(1.0, AnimationSpec::tween(slow)).await;
    });
    let by = remember(|| PxPosition::ZERO);
    let size = remember(|| PxSize::ZERO);
    let room = remember(|| PxSize::ZERO);
    let modifier = modifier.unwrap_or_default();
    let under = under.unwrap_or_default();
    let closes = closes.unwrap_or(false);
    let window = Modifier::new()
        .fill_max_size()
        .on_layout_size_changed(move |now: PxSize| {
            room.set_if_changed(now);
        })
        .alpha(opened.value())
        .background(Ditto::colors().scrim)
        .pointer_input_once(|mut scope| async move {
            detect_double_tap_gestures(&mut scope, TapHandlers::default()).await;
        })
        .padding_all(if touch { Dp::ZERO } else { Dp(16.0) });
    let stands = if touch {
        Alignment::BottomCenter
    } else {
        Alignment::Center
    };
    boxed()
        .modifier(window)
        .alignment(stands)
        .children(move || {
            let (title, under) = (title.clone(), under.clone());
            let shape = if touch {
                corners([18.0, 18.0, 0.0, 0.0].map(Dp))
            } else {
                rounded(Dp(18.0))
            };
            provide_context(Shade(Ditto::colors().scrim), || {
                let grounded = Modifier::new()
                    .offset(
                        Dp::from_pixels_f32(by.get().x.round()),
                        Dp::from_pixels_f32(by.get().y.round()),
                    )
                    .on_layout_size_changed(move |now: PxSize| {
                        size.set_if_changed(now);
                    })
                    .scale(0.96 + 0.04 * opened.value())
                    .on_key_event(move |event| {
                        if !event.is_key_down() {
                            return false;
                        }
                        match event.named() {
                            Some(NamedKey::Enter) => {
                                if let Some(on_enter) = on_enter {
                                    on_enter.call();
                                }
                            }
                            Some(NamedKey::Escape) => on_close.call(),
                            _ => return false,
                        }
                        true
                    })
                    // Tab goes round in it, and a field that lets go of the keyboard leaves it to the dialog.
                    .focus_properties(FocusProperties::new().exit(keys).keeps_focus(true))
                    .focus_traversal_policy(
                        FocusTraversalPolicy::linear()
                            .wrap(true)
                            .tab_navigation(true),
                    )
                    .focus_group(None)
                    .focus_requester(keys)
                    .focus_target()
                    .floating_in(Floating::Dialog, shape);
                let sized = if touch {
                    grounded.fill_max_width()
                } else {
                    grounded
                        .then(modifier.clone())
                        .size_in(None, Some(Dp(1400.0)), None, None)
                };
                boxed().modifier(sized).children(move || {
                    let (title, under) = (title.clone(), under.clone());
                    floating_content(move || {
                        let (title, under) = (title.clone(), under.clone());
                        // With no title, what it holds begins at its top, under the cross.
                        if title.is_empty() {
                            boxed().children(move || {
                                column().children_shared(content);
                                if closes {
                                    let corner = Modifier::new().align(Alignment::TopEnd);
                                    boxed().modifier(corner.padding_all(Dp(14.0))).children(
                                        move || {
                                            let close = Ditto::words().close();
                                            icon_button(DittoIcons::CLOSE, close, move || {
                                                on_close.call()
                                            });
                                        },
                                    );
                                }
                            });
                            return;
                        }
                        column().children(move || {
                            let (title, under) = (title.clone(), under.clone());
                            let mut head = Modifier::new().fill_max_width().size_in(
                                None,
                                None,
                                Some(Dp(56.0)),
                                None,
                            );
                            if !touch {
                                head = head.pointer_input_once(move |mut scope| async move {
                                    detect_drag_gestures(
                                        &mut scope,
                                        DragGestureConfig::default(),
                                        |_| {},
                                        |_, _, moved| {
                                            // Its heading stays where it can be taken hold of again.
                                            let far = |room: Px, size: Px| {
                                                ((room.to_f32() - size.to_f32()) / 2.0).max(0.0)
                                            };
                                            let across = far(room.get().width, size.get().width);
                                            let down = far(room.get().height, size.get().height);
                                            by.set(PxPosition::from_f32_xy(
                                                (by.get().x + moved.x).clamp(-across, across),
                                                (by.get().y + moved.y).clamp(-down, down),
                                            ));
                                        },
                                        |_, _| {},
                                        || {},
                                    )
                                    .await;
                                });
                            }
                            row()
                                .modifier(head.padding(Padding::new(
                                    Dp(24.0),
                                    Dp(12.0),
                                    Dp(14.0),
                                    Dp(8.0),
                                )))
                                .item_spacing(Dp(8.0))
                                .cross_axis_alignment(CrossAxisAlignment::Center)
                                .children(move || {
                                    let (title, under) = (title.clone(), under.clone());
                                    if let Some(mark) = mark {
                                        let beside =
                                            Padding::new(Dp::ZERO, Dp::ZERO, Dp(4.0), Dp::ZERO);
                                        boxed()
                                            .modifier(Modifier::new().padding(beside))
                                            .children_shared(mark);
                                    }
                                    column().modifier(Modifier::new().weight(1.0)).children(
                                        move || {
                                            text(title.clone())
                                                .style(Ditto::types().headline)
                                                .color(Ditto::colors().on_surface)
                                                .lines(3);
                                            if !under.is_empty() {
                                                text(under.clone())
                                                    .color(Ditto::colors().on_surface_variant);
                                            }
                                        },
                                    );
                                    if let Some(heading) = heading {
                                        heading.render();
                                    }
                                    if closes {
                                        let close = Ditto::words().close();
                                        icon_button(DittoIcons::CLOSE, close, move || {
                                            on_close.call()
                                        });
                                    }
                                });
                            content.render();
                            if let Some(foot) = foot {
                                let edges = Padding::new(Dp(24.0), Dp(12.0), Dp(20.0), Dp(20.0));
                                boxed()
                                    .modifier(Modifier::new().fill_max_width().padding(edges))
                                    .children_shared(foot);
                            }
                        });
                    });
                });
            });
        });
}
