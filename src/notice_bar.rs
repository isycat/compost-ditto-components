//! What is wrong, and how far along something is.

use compost_components::{
    animation::{Easing, remember_infinite_transition},
    canvas::{DrawScope, canvas},
};
use compost_ui::accesskit::Live;

use crate::{
    ButtonKind, DittoSizes, Handler, Tone, badge, button, ditto_sized, floating_content,
    icon_button, kit::*, loading_mark,
};

/// What a [`notice_bar`] offers: the fix, named as what it does.
#[derive(Clone, PartialEq)]
pub struct NoticeAction {
    /// What it does.
    pub text: String,
    /// Words alone unless said otherwise. Where the notice asks, the answers are buttons with a ground.
    pub kind: ButtonKind,
    /// Does it.
    pub on_click: Handler,
}

impl NoticeAction {
    /// Offers `text`.
    pub fn new(text: impl Into<String>, on_click: impl Fn() + 'static) -> Self {
        Self {
            text: text.into(),
            kind: ButtonKind::Text,
            on_click: Handler::new(move |()| on_click()),
        }
    }

    /// How it stands out.
    pub fn kind(mut self, kind: ButtonKind) -> Self {
        self.kind = kind;
        self
    }
}

/// How far along what a [`notice_bar`] tells of is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Progress {
    /// This share of it, 0 to 1.
    Share(f32),
    /// That is not known.
    Unknown,
}

/// # notice_bar
///
/// Says what is wrong, in one sentence, where it is wrong, with a way out; it stays until that is solved or it is
/// closed. Over a page, the standard, it floats 8 under the title bar, in the middle, as wide as its words, or with
/// `progress` 460.
///
/// ## Parameters
///
/// - `words` — the sentence.
/// - `modifier` — layout around it.
/// - `tone` — changes its mark alone: yellow is worth knowing, red has failed, and anything else informs.
/// - `about` — more of it, under it.
/// - `count` — how many of its kind there are; they are one notice.
/// - `actions` — the ways out.
/// - `on_close` — closes it.
/// - `on_text` — goes to the thing it is about.
/// - `progress` — how far along it is.
/// - `in_panel` — whether it takes a panel's width.
/// - `icon` — in place of its tone's own mark.
/// - `aside` — stands before the actions: a box to tick.
#[compost]
pub fn notice_bar(
    #[prop(into)] words: String,
    modifier: Option<Modifier>,
    tone: Option<Tone>,
    #[prop(into)] about: Option<String>,
    count: Option<usize>,
    actions: Option<Vec<NoticeAction>>,
    on_close: Option<Callback>,
    on_text: Option<Callback>,
    progress: Option<Progress>,
    in_panel: Option<bool>,
    icon: Option<Symbol>,
    aside: Option<RenderSlot>,
) {
    let tone = tone.unwrap_or_default();
    let in_panel = in_panel.unwrap_or(false);
    let mut stands = modifier.unwrap_or_default();
    if !in_panel && progress.is_some() {
        stands = stands.size_in(None, Some(Dp(460.0)), None, None);
    }
    let spoken = stands.semantics(SemanticsArgs {
        live: Some(if tone == Tone::Failed {
            Live::Assertive
        } else {
            Live::Polite
        }),
        ..SemanticsArgs::default()
    });
    let said = Said {
        words,
        about: about.unwrap_or_default(),
        tone,
        count: count.unwrap_or(1),
        progress,
        icon,
    };
    let actions = actions.unwrap_or_default();
    let body = move || {
        ditto_sized(DittoSizes::COMPACT, || {
            notice_body(said.clone(), actions.clone())
                .on_close_optional(on_close)
                .on_text_optional(on_text)
                .aside_shared(aside.unwrap_or_else(RenderSlot::empty));
        });
    };
    if in_panel {
        boxed()
            .modifier(spoken.background_with_shape(Ditto::raised(), rounded(Dp(8.0))))
            .propagate_min_constraints(true)
            .children(body);
    } else {
        boxed()
            .modifier(spoken.floating_in(Floating::Menu, rounded(Dp(12.0))))
            .propagate_min_constraints(true)
            .children(move || {
                floating_content(body.clone());
            });
    }
}

#[derive(Clone, PartialEq)]
struct Said {
    words: String,
    about: String,
    tone: Tone,
    count: usize,
    progress: Option<Progress>,
    icon: Option<Symbol>,
}

#[compost]
fn notice_body(
    said: Said,
    actions: Vec<NoticeAction>,
    on_close: Option<Callback>,
    on_text: Option<Callback>,
    aside: Option<RenderSlot>,
) {
    row()
        .modifier(
            Modifier::new()
                .size_in(None, None, Some(Dp(48.0)), None)
                .padding(Padding::new(Dp(16.0), Dp(8.0), Dp(8.0), Dp(8.0))),
        )
        .main_axis_alignment(MainAxisAlignment::SpaceBetween)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            let shares = Modifier::new().weight_with_fill(1.0, said.progress.is_some());
            let said = said.clone();
            row()
                .modifier(shares.clone())
                .item_spacing(Dp(8.0))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    let mark = said.icon.unwrap_or(match said.tone {
                        Tone::Warning => DittoIcons::WARNING,
                        Tone::Failed => DittoIcons::ERROR,
                        Tone::Good => DittoIcons::CHECK,
                        _ => DittoIcons::INFO,
                    });
                    if said.progress.is_some() && said.icon.is_none() {
                        loading_mark().size(Dp(16.0)).at_once(true);
                    } else {
                        icon(mark).size(Dp(16.0)).tint(if said.tone == Tone::Quiet {
                            Ditto::colors().primary
                        } else {
                            said.tone.ink()
                        });
                    }
                    let mut stands = shares.clone();
                    if let Some(on_text) = on_text {
                        let look = Pressable::new(rounded(Dp(4.0)));
                        stands = pressable(stands, look, move || on_text.call());
                    }
                    let count = said.count;
                    let said = said.clone();
                    column()
                        .modifier(stands)
                        .item_spacing(Dp(1.0))
                        .children(move || {
                            text(said.words.clone())
                                .color(Ditto::colors().on_surface)
                                .lines(3);
                            if !said.about.is_empty() {
                                text(said.about.clone())
                                    .style(Ditto::types().caption)
                                    .color(Ditto::colors().on_surface_variant)
                                    .lines(3);
                            }
                            if let Some(progress) = said.progress {
                                progress_bar(progress).modifier(
                                    Modifier::new().padding(Padding::new(
                                        Dp::ZERO,
                                        Dp(5.0),
                                        Dp::ZERO,
                                        Dp(2.0),
                                    )),
                                );
                            }
                        });
                    if count > 1 {
                        badge(count.to_string());
                    }
                });
            let actions = actions.clone();
            row()
                .modifier(Modifier::new().padding(Padding::new(
                    Dp(8.0),
                    Dp::ZERO,
                    Dp::ZERO,
                    Dp::ZERO,
                )))
                .item_spacing(Dp(8.0))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    if let Some(aside) = aside {
                        aside.render();
                    }
                    if !actions.is_empty() {
                        let actions = actions.clone();
                        row().item_spacing(Dp(12.0)).children(move || {
                            for action in &actions {
                                let on_click = action.on_click.clone();
                                button(action.text.clone(), move || on_click.call(()))
                                    .kind(action.kind);
                            }
                        });
                    }
                    if let Some(on_close) = on_close {
                        icon_button(DittoIcons::CLOSE, Ditto::words().close(), move || {
                            on_close.call();
                        });
                    }
                });
        });
}

/// # progress_bar
///
/// How far along something is, where that is really known; else the bar runs.
///
/// ## Parameters
///
/// - `progress` — how far.
/// - `modifier` — layout around it.
#[compost]
pub fn progress_bar(progress: Progress, modifier: Option<Modifier>) {
    let share = match progress {
        Progress::Share(share) => Some(share.clamp(0.0, 1.0)),
        Progress::Unknown => None,
    };
    let told = animate_float_as_state(
        share.unwrap_or(0.0),
        AnimationSpec::tween(Ditto::motion().standard()),
    )
    .value();
    // Without motion a bar that runs stands still, in its middle.
    let runs = if share.is_none() && !Ditto::motion().reduced {
        let across = AnimationSpec::tween(1400).easing(Easing::Linear);
        remember_infinite_transition()
            .animate_float(0.0, 1.0, across)
            .get()
    } else {
        0.5
    };
    let colors = Ditto::colors();
    canvas(move |scope: DrawScope| {
        let [width, height] = [scope.width, scope.height];
        let round = height / 2.0;
        let mut within = compost_components::canvas::CanvasPath::new();
        within.add_round_rect([0.0, 0.0], [width, height], [round; 4]);
        scope.clipped(&within, |scope| {
            scope.draw_rect([0.0, 0.0], [width, height], colors.track);
            let (from, long) = if share.is_some() {
                (0.0, width * told)
            } else {
                let long = width * 0.35;
                (-long + (width + long) * runs, long)
            };
            scope.draw_round_rect([from, 0.0], [long, height], round, colors.primary);
        });
    })
    .modifier(
        modifier
            .unwrap_or_default()
            .fill_max_width()
            .height(Dp(4.0))
            .semantics(SemanticsArgs {
                role: Some(Role::ProgressIndicator),
                numeric_value: share.map(f64::from),
                numeric_range: share.map(|_| (0.0, 1.0)),
                ..SemanticsArgs::default()
            }),
    );
}
