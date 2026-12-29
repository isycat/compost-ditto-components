//! Feedback on a program.

use compost_components::flow_row::flow_row;
use compost_ui::modifier::FocusModifierExt as _;

use crate::{
    Along, ButtonKind, Choice, Handler, IconSize, Side, button, button_group, check_row,
    dialog_frame, field, icon_button, kit::*, layers::layer, place::Beside, popover,
    press::choosable, scroll_column, text_area, tooltip,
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
pub struct Feedback {
    said: State<Said>,
    /// How often it was to be sent with no kind chosen.
    asked: State<u32>,
}

impl Feedback {
    /// Keeps it for as long as what calls this stands, from what was `said` before.
    pub fn remember(said: Said) -> Self {
        Self {
            said: remember(|| said),
            asked: remember(|| 0),
        }
    }

    /// What it says now.
    pub fn said(self) -> Said {
        self.said.get()
    }

    /// Changes it.
    pub fn change(self, change: impl FnOnce(&mut Said)) {
        self.said.with_mut(change);
    }

    /// Whether it can be sent.
    pub fn ready(self) -> bool {
        self.said
            .with(|said| said.kind.is_some() && !said.words.trim().is_empty())
    }

    /// Has `then` send it, once it is ready; with only its kind missing, that is asked for.
    pub fn send(self, then: impl FnOnce()) {
        let said = self.said();
        if said.words.trim().is_empty() {
            return;
        }
        if said.kind.is_none() {
            self.asked.with_mut(|asked| *asked += 1);
        } else {
            then();
        }
    }
}

const FACES: [&str; 6] = ["😞", "🙁", "😐", "🙂", "😄", "🤔"];

/// # bug_report
///
/// The one dialog for a bug, a wish, a question or anything else.
///
/// The editor host gives it the picture of the window with its marking tools, taken before this opened, and the files,
/// its own log among them, and stores or sends what comes of it. How large a file may be, and how often one may be
/// sent, is the server's to enforce. Sent with no kind chosen, it asks for that first.
///
/// ## Parameters
///
/// - `feedback` — what is written.
/// - `app` — the program's name.
/// - `on_save` — keeps it in a file instead.
/// - `on_cancel` — closes it with nothing done.
/// - `modifier` — layout around it.
/// - `on_submit` — sends it. Without it the app can only keep it.
/// - `files` — the files that go with it.
/// - `on_attach` — adds files.
/// - `offers_document` — whether there is a document that could go with it.
/// - `busy` — whether it is being sent.
/// - `keys` — the keys that work in it, named at the left of its foot.
/// - `place` — where it goes, beside the title; in the program unless said otherwise.
/// - `about_files` — what the person should know of the files.
/// - `vibes` — the faces, where the app has its own.
/// - `field` — the field the words are written in, where the app has its own, as one that checks spelling.
/// - `picture` — the window as it was.
#[compost]
pub fn bug_report(
    feedback: Feedback,
    #[prop(into)] app: String,
    on_save: Callback,
    on_cancel: Callback,
    modifier: Option<Modifier>,
    on_submit: Option<Callback>,
    files: Option<Vec<Attached>>,
    on_attach: Option<Callback>,
    offers_document: Option<bool>,
    busy: Option<bool>,
    keys: Option<RenderSlot>,
    #[prop(into)] place: Option<String>,
    #[prop(into)] about_files: Option<String>,
    vibes: Option<RenderSlot>,
    field: Option<RenderSlot>,
    picture: Option<RenderSlot>,
) {
    let busy = busy.unwrap_or(false);
    let offers_document = offers_document.unwrap_or(false);
    let files = files.unwrap_or_default();
    let words = Ditto::words();
    let place = place.unwrap_or_else(|| words.in_app(&app));
    let about_files = about_files.unwrap_or_default();
    let kinds = remember(FocusRequester::new).get();
    // Asked again, the keys go there again.
    let asked = feedback.asked.get();
    launch(asked, async move {
        if asked > 0 {
            kinds.request_focus();
        }
    });
    dialog_frame(
        words.feedback(),
        move || on_cancel.call(),
        move || {
            let (files, about_files) = (files.clone(), about_files.clone());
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
                    kinds_and_vibes(feedback, kinds).own_optional(vibes);
                    if let Some(field) = field {
                        field.render();
                    } else {
                        words_of(feedback);
                    }
                    let files = files.clone();
                    if !files.is_empty() || on_attach.is_some() {
                        files_line(about_files.clone()).on_attach_optional(on_attach);
                    }
                    if !files.is_empty() {
                        scroll_column(move || {
                            let files = files.clone();
                            column().item_spacing(Dp(2.0)).children(move || {
                                for (at, file) in files.iter().enumerate() {
                                    key(at, || {
                                        attached_row(file.clone());
                                    });
                                }
                            });
                        })
                        .modifier(
                            Modifier::new()
                                .fill_max_width()
                                .size_in(None, None, None, Some(Dp(176.0)))
                                .clip_shape(rounded(Dp(12.0))),
                        );
                    }
                    if offers_document {
                        check_row(
                            Ditto::words().attach_document(),
                            feedback.said().document,
                            move |on| feedback.change(|said| said.document = on),
                        );
                    }
                });
        },
    )
    .modifier(modifier.unwrap_or_default().width(Dp(960.0)))
    .closes(true)
    .on_enter(move || {
        if !busy {
            feedback.send(|| on_submit.unwrap_or(on_save).call());
        }
    })
    .mark(|| {
        icon(DittoIcons::FEEDBACK)
            .size(Dp(22.0))
            .tint(Ditto::colors().primary);
    })
    .heading(move || {
        text(place.clone())
            .modifier(Modifier::new().padding(Padding::new(Dp::ZERO, Dp::ZERO, Dp(8.0), Dp::ZERO)))
            .color(Ditto::colors().on_surface_variant);
    })
    .foot(move || {
        row()
            .modifier(Modifier::new().fill_max_width())
            .item_spacing(Dp(8.0))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .children(move || {
                // In a narrow window the keys give way, never the buttons.
                row()
                    .modifier(Modifier::new().weight(1.0).clip_to_bounds())
                    .item_spacing(Dp(8.0))
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .children_shared(keys.unwrap_or_else(RenderSlot::empty));
                let written = !feedback.said().words.trim().is_empty();
                let words = Ditto::words();
                button(words.cancel(), move || on_cancel.call());
                button(words.save_feedback(), move || {
                    feedback.send(|| on_save.call());
                })
                .kind(if on_submit.is_none() {
                    ButtonKind::Main
                } else {
                    ButtonKind::Plain
                })
                .enabled(written);
                if let Some(on_submit) = on_submit {
                    button(words.submit_feedback(), move || {
                        feedback.send(|| on_submit.call());
                    })
                    .kind(ButtonKind::Main)
                    .enabled(written)
                    .busy(busy);
                }
            });
    });
}

/// On one line, or on two where the window is narrow.
#[compost]
fn kinds_and_vibes(
    feedback: Feedback,
    #[prop(skip_eq)] focus: FocusRequester,
    own: Option<RenderSlot>,
) {
    let line = |end: f64| {
        Modifier::new()
            .size_in(None, None, Some(Ditto::sizes().control), None)
            .padding(Padding::new(Dp::ZERO, Dp::ZERO, Dp(end), Dp::ZERO))
    };
    flow_row()
        .modifier(Modifier::new().fill_max_width())
        .main_axis_alignment(MainAxisAlignment::SpaceBetween)
        .line_spacing(Dp(8.0))
        .children(move || {
            let quiet = Ditto::colors().on_surface_variant;
            let missing = feedback.asked.get() > 0 && feedback.said().kind.is_none();
            row()
                .modifier(line(16.0))
                .item_spacing(Dp(8.0))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    let (says, ink) = if missing {
                        (Ditto::words().choose_kind(), Ditto::colors().warning)
                    } else {
                        (Ditto::words().feedback_kind(), quiet)
                    };
                    text(says).color(ink);
                    let kinds = Ditto::words().feedback_kinds().into_iter().enumerate();
                    let kinds = kinds
                        .map(|(at, name)| Choice::new(Some(at), name))
                        .collect();
                    button_group(kinds, feedback.said().kind, move |kind| {
                        feedback.change(|said| said.kind = kind);
                    })
                    .modifier(Modifier::new().focus_requester(focus).focus_group(None));
                });
            row()
                .modifier(line(0.0))
                .item_spacing(Dp(8.0))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    text(Ditto::words().vibe()).color(quiet);
                    if let Some(own) = own {
                        own.render();
                    } else {
                        vibes(feedback);
                    }
                });
        });
}

#[compost]
fn words_of(feedback: Feedback) {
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
}

#[compost]
fn files_line(about_files: String, on_attach: Option<Callback>) {
    row()
        .modifier(Modifier::new().fill_max_width())
        .item_spacing(Dp(8.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            let (words, quiet) = (Ditto::words(), Ditto::colors().on_surface_variant);
            text(words.files_title()).color(quiet);
            text(about_files.clone())
                .modifier(Modifier::new().weight(1.0))
                .style(Ditto::types().caption)
                .color(quiet)
                .lines(2);
            if let Some(on_attach) = on_attach {
                button(words.attach_files(), move || on_attach.call())
                    .kind(ButtonKind::Text)
                    .icon(DittoIcons::ATTACH_FILE);
            }
        });
}

#[compost]
fn attached_row(file: Attached) {
    row()
        .modifier(
            Modifier::new()
                .fill_max_width()
                .size_in(None, None, Some(Dp(36.0)), None)
                .background_with_shape(Ditto::colors().surface, rounded(Dp(4.0)))
                .padding(Padding::new(Dp(12.0), Dp::ZERO, Dp(4.0), Dp::ZERO)),
        )
        .item_spacing(Dp(8.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            let (words, colors) = (Ditto::words(), Ditto::colors());
            let (mark, ink, quiet, size) = if file.too_big {
                let says = words.too_big_to_send();
                (DittoIcons::ERROR, colors.error, colors.error, says)
            } else {
                let quiet = colors.on_surface_variant;
                (
                    DittoIcons::ATTACH_FILE,
                    colors.on_surface,
                    quiet,
                    file.size.clone(),
                )
            };
            icon(mark).size(Ditto::sizes().small_icon).tint(quiet);
            text(file.name.clone())
                .modifier(Modifier::new().weight(1.0))
                .color(ink);
            text(size).style(Ditto::types().caption).color(quiet);
            if let Some(on_remove) = file.on_remove.clone() {
                let says = words.remove_named(&file.name);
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
            row()
                .modifier(pressable(
                    menu_trigger(stands, open.get()),
                    look,
                    move || open.set(true),
                ))
                .main_axis_alignment(MainAxisAlignment::Center)
                .item_spacing(Dp(2.0))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(|| {
                    icon(DittoIcons::ADD)
                        .label(Ditto::words().another_emoji())
                        .size(Dp(14.0));
                    icon(DittoIcons::KEYBOARD_ARROW_DOWN).size(Dp(12.0));
                });
        });
        if open.get() {
            let own = own.clone();
            layer(
                Beside::new(Side::Below, Along::End, Dp(4.0).into()),
                move || {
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
                },
            )
            .on_close(move || open.set(false))
            .focusable(true);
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
