//! What must be answered before going on.

use compost_foundation::pointer_gestures::{
    DragGestureConfig, TapHandlers, detect_double_tap_gestures, detect_drag_gestures,
};
use compost_ui::{
    FocusProperties, FocusState, FocusTraversalPolicy, Px, PxPosition,
    focus::{is_window_focused, save_focus},
    modifier::FocusModifierExt as _,
    popup::popup_depth,
    provide_context, with_frame_time,
};

use crate::{
    DittoSizes, answer_row, ditto_sized,
    drawing::{Backdrop, Shade, floating_bare},
    floating_content, icon_button,
    kit::*,
    property_row::row_name,
    scroll_column,
    theme::with_lifted,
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
    .closes(true)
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
/// What it holds has the standard size, 40: its own fields, choices, chips and buttons, a field with a name before it
/// standing in a [`dialog_row`]. Settings in a [`property_row`](crate::property_row) are compact, 28, and so are notices
/// and all that opens over it.
///
/// ## Parameters
///
/// - `title` — its title.
/// - `on_close` — what Escape does.
/// - `content` — what it holds, one under the other.
/// - `modifier` — its size.
/// - `under` — more words under its title.
/// - `closes` — puts a cross in the heading.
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
    let under = under.unwrap_or_default();
    let closes = closes.unwrap_or(false);
    dialog_shell(on_close, move |head: Modifier| {
        let (title, under) = (title.clone(), under.clone());
        // With no title, what it holds begins at its top, under the cross.
        if title.is_empty() {
            boxed().children(move || {
                column().children_shared(content);
                if closes {
                    let corner = Modifier::new().align(Alignment::TopEnd);
                    boxed()
                        .modifier(corner.padding_all(Dp(8.0)))
                        .children(move || {
                            icon_button(DittoIcons::CLOSE, Ditto::words().close(), move || {
                                on_close.call()
                            });
                        });
                }
            });
            return;
        }
        column().children(move || {
            dialog_head(title.clone(), on_close, head.clone())
                .under(under.clone())
                .closes(closes)
                .heading_shared(heading.unwrap_or_else(RenderSlot::empty))
                .mark_optional(mark);
            content.render();
            if let Some(foot) = foot {
                let edges = Padding::new(Dp(24.0), Dp(12.0), Dp(20.0), Dp(20.0));
                boxed()
                    .modifier(Modifier::new().fill_max_width().padding(edges))
                    .children_shared(foot);
            }
        });
    })
    .modifier_optional(modifier)
    .on_enter_optional(on_enter);
}

/// # list_dialog_frame
///
/// A dialog with a list at its left, as Open, Save and Export are: places, or what to export.
///
/// Head and foot, the list and the work at its right each have a ground of their own, from the lightest to the darkest,
/// edge to edge. The rest is as in a [`dialog_frame`].
///
/// ## Parameters
///
/// - `title` — its title.
/// - `on_close` — what Escape does.
/// - `answers` — stand in the foot, mostly an [`answer_row`].
/// - `list` — what stands at its left, which pads itself.
/// - `content` — the work at the right of the list, which pads itself too.
/// - `modifier` — its size.
/// - `list_width` — how wide the list is.
/// - `on_enter` — what Enter does, where what has the keys doesn't use it.
/// - `heading` — what stands at the right of its title.
/// - `tools` — stand under the title, on its ground.
/// - `above` — what else belongs in the foot, above the answers, as a file's name.
#[compost]
pub fn list_dialog_frame(
    #[prop(into)] title: String,
    on_close: Callback,
    answers: RenderSlot,
    list: RenderSlot,
    content: RenderSlot,
    modifier: Option<Modifier>,
    list_width: Option<Dp>,
    on_enter: Option<Callback>,
    heading: Option<RenderSlot>,
    tools: Option<RenderSlot>,
    above: Option<RenderSlot>,
) {
    list_dialog(title, on_close, answers, list, content)
        .modifier_optional(modifier)
        .list_width_optional(list_width)
        .on_enter_optional(on_enter)
        .heading_shared(heading.unwrap_or_else(RenderSlot::empty))
        .tools_optional(tools)
        .above_optional(above);
}

/// [`list_dialog_frame`] with something `around` its list and its work together, as what takes files dropped on them, and
/// its answers `apart` from what is above them.
#[compost]
pub(crate) fn list_dialog(
    title: String,
    on_close: Callback,
    answers: RenderSlot,
    list: RenderSlot,
    content: RenderSlot,
    modifier: Option<Modifier>,
    list_width: Option<Dp>,
    on_enter: Option<Callback>,
    heading: Option<RenderSlot>,
    tools: Option<RenderSlot>,
    above: Option<RenderSlot>,
    apart: Option<Dp>,
    around: Option<CallbackWith<RenderSlot>>,
) {
    let list_width = list_width.unwrap_or(Dp(204.0));
    let apart = apart.unwrap_or(Dp(16.0));
    dialog_shell(on_close, move |head: Modifier| {
        let title = title.clone();
        column().children(move || {
            let colors = Ditto::colors();
            let lit = region(colors.surface_high);
            let (title, head) = (title.clone(), head.clone());
            column()
                .modifier(Modifier::new().background(lit))
                .children(move || {
                    with_lifted(true, || {
                        dialog_head(title.clone(), on_close, head.clone())
                            .closes(true)
                            .heading_shared(heading.unwrap_or_else(RenderSlot::empty));
                        if let Some(tools) = tools {
                            tools.render();
                        }
                    });
                });
            boxed()
                .modifier(Modifier::new().weight(1.0))
                .propagate_min_constraints(true)
                .children(move || {
                    let inner = RenderSlot::new(move || regions(list, content, list_width));
                    match around {
                        Some(around) => around.call(inner),
                        None => inner.render(),
                    }
                });
            column()
                .modifier(Modifier::new().fill_max_width().background(lit))
                .children(move || {
                    with_lifted(true, || {
                        if let Some(above) = above {
                            let edges = Padding::new(Dp(24.0), Dp(16.0), Dp(20.0), Dp::ZERO);
                            column()
                                .modifier(Modifier::new().fill_max_width().padding(edges))
                                .item_spacing(Dp(14.0))
                                .children_shared(above);
                        }
                        let top = if above.is_none() { Dp(22.0) } else { apart };
                        let edges = Padding::new(Dp(24.0), top, Dp(20.0), Dp(20.0));
                        boxed()
                            .modifier(Modifier::new().fill_max_width().padding(edges))
                            .children_shared(answers);
                    });
                });
        });
    })
    .modifier_optional(modifier)
    .bare(true)
    .on_enter_optional(on_enter);
}

/// A dialog's list and its work beside each other, with a line between.
#[compost]
fn regions(list: RenderSlot, content: RenderSlot, list_width: Dp) {
    let colors = Ditto::colors();
    let line = colors.outline_variant.with_alpha(0.76);
    let (places, work) = (region(colors.surface_container), region(colors.surface));
    boxed()
        .modifier(Modifier::new().fill_max_size())
        .children(move || {
            row()
                .modifier(Modifier::new().fill_max_size())
                .children(move || {
                    let beside = Modifier::new().width(list_width).fill_max_height();
                    boxed()
                        .modifier(beside.background(places))
                        .children(move || {
                            list.render();
                            spacer().modifier(
                                Modifier::new()
                                    .align(Alignment::CenterEnd)
                                    .width(Dp(1.0))
                                    .fill_max_height()
                                    .background(line),
                            );
                        });
                    let rest = Modifier::new().weight(1.0).fill_max_height();
                    boxed()
                        .modifier(rest.background(work))
                        .children_shared(content);
                });
            // Hardly there above and below, where the grounds differ enough by themselves.
            for (at, edge) in [Alignment::TopStart, Alignment::BottomStart]
                .into_iter()
                .enumerate()
            {
                key(at, || {
                    spacer().modifier(
                        Modifier::new()
                            .align(edge)
                            .fill_max_width()
                            .height(Dp(1.0))
                            .background(line.with_alpha(0.08)),
                    );
                });
            }
        });
}

/// How solid each ground of a dialog with a list is, where the dialogs blur what they lie on.
fn region(color: Color) -> Color {
    if Ditto::colors().dialog.a < 1.0 {
        color.with_alpha(0.88)
    } else {
        color
    }
}

/// Where every dialog stands, how it opens, moves and keeps the keys. `content` is given what makes a part of it the one
/// it is dragged by.
#[compost]
fn dialog_shell(
    on_close: Callback,
    content: CallbackWith<Modifier>,
    modifier: Option<Modifier>,
    bare: Option<bool>,
    on_enter: Option<Callback>,
) {
    let touch = Ditto::touch();
    let bare = bare.unwrap_or(false);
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
                    );
                let grounded = keeps_keyboard(grounded, true, move || keys.request_focus());
                let grounded = grounded
                    .focus_group(None)
                    .focus_requester(keys)
                    .focus_target();
                let grounded = if bare {
                    floating_bare(grounded, Floating::Dialog, shape)
                } else {
                    grounded.floating_in(Floating::Dialog, shape)
                };
                let sized = if touch {
                    grounded.fill_max_width()
                } else {
                    grounded
                        .then(modifier.clone())
                        .size_in(None, Some(Dp(1400.0)), None, None)
                };
                boxed().modifier(sized).children(move || {
                    let mut head = Modifier::new();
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
                    floating_content(move || {
                        ditto_sized(DittoSizes::STANDARD, || content.call(head.clone()));
                    });
                });
            });
        });
}

/// Has `take` take the keyboard where nothing in this has it any longer, as once a button that had it is gone or turned
/// off: no key would arrive at all. `itself` says whether it is enough that this has it and nothing in it. A menu opened
/// from here may have it.
pub(crate) fn keeps_keyboard(under: Modifier, itself: bool, take: impl Fn() + 'static) -> Modifier {
    let now = remember(FocusState::default);
    let gone = move || match now.get() {
        FocusState::ActiveParent => false,
        // Outside the window in use nothing has it, and it comes back with the window.
        FocusState::Inactive => is_window_focused() && save_focus().is_none(),
        _ => !itself,
    };
    launch(now.get(), async move {
        if gone() {
            // What comes next may take it by itself.
            with_frame_time(|_| ()).await;
            if gone() {
                take();
            }
        }
    });
    under.on_focus_changed(move |state: FocusState| {
        now.set_if_changed(state);
    })
}

/// The line a dialog begins with, 56 high, or more under a long title.
#[compost]
fn dialog_head(
    title: String,
    on_close: Callback,
    drags: Modifier,
    under: Option<String>,
    closes: Option<bool>,
    heading: Option<RenderSlot>,
    mark: Option<RenderSlot>,
) {
    let under = under.unwrap_or_default();
    let closes = closes.unwrap_or(false);
    let top = Dp(if under.is_empty() { 8.0 } else { 14.0 });
    row()
        .modifier(
            Modifier::new()
                .fill_max_width()
                .size_in(None, None, Some(Dp(56.0)), None)
                .then(drags)
                .padding(Padding::new(Dp(24.0), top, Dp(14.0), Dp(8.0))),
        )
        .item_spacing(Dp(8.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            let (title, under) = (title.clone(), under.clone());
            if let Some(mark) = mark {
                let beside = Padding::new(Dp::ZERO, Dp::ZERO, Dp(4.0), Dp::ZERO);
                boxed()
                    .modifier(Modifier::new().padding(beside))
                    .children_shared(mark);
            }
            column()
                .modifier(Modifier::new().weight(1.0))
                .children(move || {
                    text(title.clone())
                        .style(Ditto::types().title)
                        .color(Ditto::colors().on_surface)
                        .lines(3);
                    if !under.is_empty() {
                        text(under.clone()).color(Ditto::colors().on_surface_variant);
                    }
                });
            if let Some(heading) = heading {
                heading.render();
            }
            if closes {
                icon_button(DittoIcons::CLOSE, Ditto::words().close(), move || {
                    on_close.call()
                });
            }
        });
}

/// # dialog_row
///
/// One of a dialog's own fields with its name before it, as in a short form that asks for a name: standard, 40 high. By
/// touch the name stands above.
///
/// The settings a dialog lists, as Export's, are [`property_row`](crate::property_row)s instead, 28 high.
///
/// ## Parameters
///
/// - `name` — the name.
/// - `value` — its field.
/// - `modifier` — layout around it.
/// - `names` — how wide the name stands.
#[compost]
pub fn dialog_row(
    #[prop(into)] name: String,
    value: RenderSlot,
    modifier: Option<Modifier>,
    names: Option<Dp>,
) {
    let stands = modifier.unwrap_or_default().fill_max_width();
    let names = names.unwrap_or(Dp(110.0));
    ditto_sized(DittoSizes::STANDARD, || {
        let values = move |place: Modifier| {
            row()
                .modifier(place.size_in(None, None, Some(Ditto::sizes().control), None))
                .item_spacing(Dp(8.0))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children_shared(value);
        };
        if Ditto::touch() {
            column().modifier(stands).children(move || {
                let below = Padding::new(Dp::ZERO, Dp::ZERO, Dp::ZERO, Dp(4.0));
                row_name(name.clone(), false).modifier(Modifier::new().padding(below));
                values(Modifier::new().fill_max_width());
            });
        } else {
            row()
                .modifier(stands)
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    let name = name.clone();
                    let beside = Padding::new(Dp::ZERO, Dp::ZERO, Dp(8.0), Dp::ZERO);
                    boxed()
                        .modifier(Modifier::new().width(names).padding(beside))
                        .children(move || row_name(name.clone(), false));
                    values(Modifier::new().weight(1.0));
                });
        }
    });
}
