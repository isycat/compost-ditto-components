//! Feedback on a program.

use compost_components::flow_row::flow_row;
use compost_ui::popup::popup;

use crate::{
    Along, ButtonKind, Choice, Handler, IconSize, Side, button, button_group, check_row,
    dialog_frame, field, icon_button, kit::*, place::Beside, popover, press::choosable, text_area,
    tooltip,
};

/// A file that goes with feedback.
#[derive(Clone, PartialEq)]
pub struct Attached {
    /// Its name.
    pub name: String,
    /// Its size, as it is said.
    pub size: String,
    /// The server will not take it: it is shown so and not sent.
    pub too_big: bool,
    /// Leaves it out.
    pub on_remove: Option<Handler>,
}

impl Attached {
    /// A file of this size.
    pub fn new(name: impl Into<String>, size: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            size: size.into(),
            too_big: false,
            on_remove: None,
        }
    }

    /// Whether the server will not take it.
    pub fn too_big(mut self, too_big: bool) -> Self {
        self.too_big = too_big;
        self
    }

    /// Leaves it out.
    pub fn on_remove(mut self, removes: impl Fn() + 'static) -> Self {
        self.on_remove = Some(Handler::new(move |()| removes()));
        self
    }
}

/// What someone has to say.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Said {
    /// What it is, by its place in [`DittoWords::feedback_kinds`](crate::DittoWords::feedback_kinds); it must be
    /// chosen.
    pub kind: Option<usize>,
    /// An emoji, or empty.
    pub vibe: String,
    /// The words.
    pub words: String,
    /// Whether the document goes with it: only where that is asked for.
    pub document: bool,
}

/// Feedback as it is written.
#[derive(Clone, Copy, PartialEq)]
pub struct Feedback(State<Said>);

impl Feedback {
    /// Keeps it for as long as what calls this stands, from what was `said` before.
    pub fn remember(said: Said) -> Self {
        Self(remember(|| said))
    }

    /// What it says now.
    pub fn said(self) -> Said {
        self.0.get()
    }

    /// Changes it.
    pub fn change(self, change: impl FnOnce(&mut Said)) {
        self.0.with_mut(change);
    }

    /// Whether it can be sent.
    pub fn ready(self) -> bool {
        self.0
            .with(|said| said.kind.is_some() && !said.words.trim().is_empty())
    }
}

const FACES: [&str; 6] = ["😞", "🙁", "😐", "🙂", "😄", "🤔"];

/// # bug_report
///
/// The one dialog for a bug, a wish, a question or anything else.
///
/// The editor host gives it the picture of the window with its marking tools, taken before this opened, and the files,
/// its own log among them, and stores or sends what comes of it. How large a file may be, and how often one may be
/// sent, is the server's to enforce.
///
/// ## Parameters
///
/// - `feedback` — what is written.
/// - `app` — the program's name.
/// - `on_submit` — sends it.
/// - `on_save` — keeps it in a file instead.
/// - `on_cancel` — closes it with nothing done.
/// - `modifier` — layout around it.
/// - `files` — the files that go with it.
/// - `on_attach` — adds files.
/// - `offers_document` — whether there is a document that could go with it.
/// - `busy` — whether it is being sent.
/// - `keys` — the keys that work in it, named at the left of its foot.
/// - `picture` — the window as it was.
#[compost]
pub fn bug_report(
    feedback: Feedback,
    #[prop(into)] app: String,
    on_submit: Callback,
    on_save: Callback,
    on_cancel: Callback,
    modifier: Option<Modifier>,
    files: Option<Vec<Attached>>,
    on_attach: Option<Callback>,
    offers_document: Option<bool>,
    busy: Option<bool>,
    keys: Option<RenderSlot>,
    picture: Option<RenderSlot>,
) {
    let busy = busy.unwrap_or(false);
    let offers_document = offers_document.unwrap_or(false);
    let files = files.unwrap_or_default();
    let words = Ditto::words();
    let under = words.in_app(&app);
    dialog_frame(
        words.feedback(),
        move || on_cancel.call(),
        move || {
            let files = files.clone();
            column()
                .modifier(
                    Modifier::new()
                        .weight_with_fill(1.0, false)
                        .padding(Padding::new(Dp(24.0), Dp(2.0), Dp(24.0), Dp(4.0))),
                )
                .item_spacing(Dp(8.0))
                .children(move || {
                    if let Some(picture) = picture {
                        boxed()
                            .modifier(
                                Modifier::new()
                                    .weight_with_fill(1.0, false)
                                    .fill_max_width(),
                            )
                            .alignment(Alignment::Center)
                            .children_shared(picture);
                    }
                    kinds_and_vibes(feedback);
                    let words = Ditto::words();
                    let said = feedback.said();
                    let mut asks = words.feedback_asks();
                    let ask = said.kind.unwrap_or(asks.len() - 1);
                    text_area(
                        said.words,
                        move |typed| feedback.change(|said| said.words = typed),
                        words.feedback(),
                    )
                    .modifier(Modifier::new().fill_max_width())
                    .placeholder(asks.swap_remove(ask))
                    .on_draft(move |draft| {
                        if let Some(draft) = draft {
                            feedback.change(|said| said.words = draft);
                        }
                    });
                    for (at, file) in files.iter().enumerate() {
                        key(at, || {
                            file_line(file.clone());
                        });
                    }
                    if on_attach.is_some() || offers_document {
                        attaches(feedback, offers_document).on_attach_optional(on_attach);
                    }
                });
        },
    )
    .modifier(modifier.unwrap_or_default().width(Dp(960.0)))
    .under(under)
    .closes(true)
    .on_enter(move || {
        if feedback.ready() && !busy {
            on_submit.call();
        }
    })
    .foot(move || {
        row()
            .modifier(Modifier::new().fill_max_width())
            .item_spacing(Dp(8.0))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .children(move || {
                if let Some(keys) = keys {
                    keys.render();
                }
                spacer().modifier(Modifier::new().weight(1.0));
                let (words, ready) = (Ditto::words(), feedback.ready());
                button(words.cancel(), move || on_cancel.call());
                button(words.save_feedback(), move || on_save.call()).enabled(ready);
                button(words.submit_feedback(), move || on_submit.call())
                    .kind(ButtonKind::Main)
                    .enabled(ready)
                    .busy(busy);
            });
    });
}

/// On one line, or on two where the window is narrow.
#[compost]
fn kinds_and_vibes(feedback: Feedback) {
    let line = |end: f64| {
        Modifier::new()
            .size_in(None, None, Some(Dp(32.0)), None)
            .padding(Padding::new(Dp::ZERO, Dp::ZERO, Dp(end), Dp::ZERO))
    };
    flow_row()
        .modifier(Modifier::new().fill_max_width())
        .main_axis_alignment(MainAxisAlignment::SpaceBetween)
        .line_spacing(Dp(8.0))
        .children(move || {
            let quiet = Ditto::colors().on_surface_variant;
            row()
                .modifier(line(16.0))
                .item_spacing(Dp(8.0))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    text(Ditto::words().feedback_kind()).color(quiet);
                    let kinds = Ditto::words().feedback_kinds().into_iter().enumerate();
                    let kinds = kinds
                        .map(|(at, name)| Choice::new(Some(at), name))
                        .collect();
                    button_group(kinds, feedback.said().kind, move |kind| {
                        feedback.change(|said| said.kind = kind);
                    });
                });
            row()
                .modifier(line(0.0))
                .item_spacing(Dp(8.0))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    text(Ditto::words().vibe()).color(quiet);
                    vibes(feedback);
                });
        });
}

#[compost]
fn attaches(feedback: Feedback, offers_document: bool, on_attach: Option<Callback>) {
    row()
        .modifier(Modifier::new().fill_max_width())
        .item_spacing(Dp(16.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            let words = Ditto::words();
            if let Some(on_attach) = on_attach {
                button(words.attach_files(), move || on_attach.call())
                    .icon(DittoIcons::ATTACH_FILE);
            }
            if offers_document {
                check_row(
                    words.attach_document(),
                    feedback.said().document,
                    move |on| feedback.change(|said| said.document = on),
                );
            }
        });
}

#[compost]
fn file_line(file: Attached) {
    row()
        .modifier(Modifier::new().fill_max_width().size_in(
            None,
            None,
            Some(Ditto::sizes().row),
            None,
        ))
        .item_spacing(Dp(8.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            let colors = Ditto::colors();
            let (ink, quiet) = if file.too_big {
                (colors.error, colors.error)
            } else {
                (colors.on_surface, colors.on_surface_variant)
            };
            icon(DittoIcons::ATTACH_FILE)
                .size(Ditto::sizes().small_icon)
                .tint(quiet);
            let shown = file.clone();
            row()
                .modifier(Modifier::new().weight(1.0))
                .item_spacing(Dp(8.0))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    text(shown.name.clone())
                        .modifier(Modifier::new().weight_with_fill(1.0, false))
                        .color(ink);
                    let says = if shown.too_big {
                        format!("{}, {}", shown.size, Ditto::words().too_big_to_send())
                    } else {
                        shown.size.clone()
                    };
                    text(says).style(Ditto::types().caption).color(quiet);
                });
            if let Some(on_remove) = file.on_remove.clone() {
                let says = Ditto::words().remove_named(&file.name);
                icon_button(DittoIcons::CLOSE, says, move || on_remove.call(()))
                    .size(IconSize::Small);
            }
        });
}

#[compost]
fn vibes(feedback: Feedback) {
    row()
        .modifier(Modifier::new().semantics(SemanticsArgs {
            role: Some(Role::RadioGroup),
            ..SemanticsArgs::default()
        }))
        .item_spacing(Dp(2.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            let now = feedback.said().vibe;
            let set = move |vibe: &str| feedback.change(|said| said.vibe = vibe.to_owned());
            for ((at, face_of), name) in FACES.iter().enumerate().zip(Ditto::words().vibes()) {
                if at == FACES.len() - 1 {
                    spacer().modifier(Modifier::new().width(Dp(10.0)));
                }
                let on = now == *face_of;
                key(at, || {
                    tooltip(name.clone(), move || {
                        face(*face_of, name.clone(), on, move || {
                            set(if on { "" } else { face_of });
                        });
                    });
                });
            }
            let own = if FACES.contains(&now.as_str()) {
                String::new()
            } else {
                now
            };
            if !own.is_empty() {
                face(own.clone(), own.clone(), true, move || set(""));
            }
            another_emoji(feedback, own);
        });
}

#[compost]
fn another_emoji(feedback: Feedback, own: String) {
    let open = remember(|| false);
    boxed().children(move || {
        tooltip(Ditto::words().another_emoji(), move || {
            let look = Pressable::new(rounded(Dp(8.0)));
            let stands = Modifier::new().size(Dp(44.0), Dp(32.0));
            boxed()
                .modifier(pressable(stands, look, move || open.set(true)))
                .alignment(Alignment::Center)
                .children(|| {
                    row()
                        .item_spacing(Dp(2.0))
                        .cross_axis_alignment(CrossAxisAlignment::Center)
                        .children(|| {
                            icon(DittoIcons::ADD)
                                .label(Ditto::words().another_emoji())
                                .size(Dp(14.0));
                            icon(DittoIcons::KEYBOARD_ARROW_DOWN).size(Dp(12.0));
                        });
                });
        });
        if open.get() {
            let own = own.clone();
            popup(Beside::new(Side::Below, Along::End, Dp(4.0).into()))
                .isolate_keyboard_input(true)
                .on_dismiss_request(move || open.set(false))
                .child(move || {
                    let own = own.clone();
                    popover(move || {
                        let says = Ditto::words().another_emoji();
                        field(
                            own.clone(),
                            move |typed: String| {
                                feedback.change(|said| said.vibe = typed.trim().to_owned());
                                open.set(false);
                            },
                            says.clone(),
                        )
                        .modifier(Modifier::new().width(Dp(140.0)))
                        .placeholder(says);
                    });
                });
        }
    });
}

#[compost]
fn face(#[prop(into)] emoji: String, name: String, on: bool, on_click: Callback) {
    let shape = if on { Shape::CAPSULE } else { rounded(Dp(8.0)) };
    let look = Pressable::new(shape).ground(if on {
        Ditto::colors().secondary_container
    } else {
        Color::TRANSPARENT
    });
    boxed()
        .modifier(choosable(
            Modifier::new()
                .size(Dp(32.0), Dp(32.0))
                .semantics(SemanticsArgs::labelled(name)),
            look,
            on,
            on_click,
        ))
        .alignment(Alignment::Center)
        .children(move || {
            let mut style = Ditto::types().body;
            style.font_size = Dp(17.0);
            style.line_height = Some(Dp(22.0));
            text(emoji.clone())
                .modifier(Modifier::new().clear_and_set_semantics(SemanticsArgs::default()))
                .style(style);
        });
}
