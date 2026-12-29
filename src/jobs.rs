//! What the program is busy with.

use crate::{
    Along, ButtonKind, Handler, IconSize, Progress, Side, Tone, badge::dot, button,
    floating_content, icon_button, kit::*, layers::layer, place::Beside, progress_bar,
    scroll_column, theme::SEMI_BOLD,
};

/// How a [`Job`] stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum JobState {
    /// It runs.
    #[default]
    Running,
    /// It could not be done.
    Failed,
    /// It is done.
    Done,
    /// It was stopped.
    Stopped,
}

/// Something the program is busy with, or was: anything over a second that stops no other work.
#[derive(Clone, PartialEq)]
pub struct Job {
    /// What it does, with what it does it to: “Reading gearbox.step”; done, what it did.
    pub name: String,
    /// How it stands.
    pub state: JobState,
    /// How much of it is done, 0 to 1, only where that is true.
    pub share: Option<f32>,
    /// Why it failed.
    pub why: String,
    /// When it ended, as the program writes a time.
    pub at: String,
    /// Stops it, and leaves the document as it was.
    pub on_stop: Option<Handler>,
    /// Tries it again.
    pub on_retry: Option<Handler>,
    /// Opens what it made.
    pub on_open: Option<Handler>,
    /// What it is at now, or what it came to, under its name.
    pub about: String,
    /// Takes it off the list once it has ended.
    pub on_dismiss: Option<Handler>,
}

impl Job {
    /// One that runs.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            state: JobState::Running,
            share: None,
            why: String::new(),
            at: String::new(),
            on_stop: None,
            on_retry: None,
            on_open: None,
            about: String::new(),
            on_dismiss: None,
        }
    }

    /// How much of it is done.
    pub fn share(mut self, share: f32) -> Self {
        self.share = Some(share);
        self
    }

    /// It failed, for this reason.
    pub fn failed(mut self, why: impl Into<String>) -> Self {
        self.state = JobState::Failed;
        self.why = why.into();
        self
    }

    /// It was done then.
    pub fn done(mut self, at: impl Into<String>) -> Self {
        self.state = JobState::Done;
        self.at = at.into();
        self
    }

    /// It was stopped then.
    pub fn stopped(mut self, at: impl Into<String>) -> Self {
        self.state = JobState::Stopped;
        self.at = at.into();
        self
    }

    /// What it is at now, or what it came to.
    pub fn about(mut self, about: impl Into<String>) -> Self {
        self.about = about.into();
        self
    }

    /// Takes it off the list once it has ended.
    pub fn on_dismiss(mut self, dismisses: impl Fn() + 'static) -> Self {
        self.on_dismiss = Some(Handler::new(move |()| dismisses()));
        self
    }

    /// Stops it.
    pub fn on_stop(mut self, stops: impl Fn() + 'static) -> Self {
        self.on_stop = Some(Handler::new(move |()| stops()));
        self
    }

    /// Tries it again.
    pub fn on_retry(mut self, retries: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Handler::new(move |()| retries()));
        self
    }

    /// Opens what it made.
    pub fn on_open(mut self, opens: impl Fn() + 'static) -> Self {
        self.on_open = Some(Handler::new(move |()| opens()));
        self
    }

    fn progress(&self) -> Progress {
        self.share.map_or(Progress::Unknown, Progress::Share)
    }
}

/// # jobs_sign
///
/// The newest of the running jobs with its bar, or how many there are, for the status line; a press lists them all.
/// Nothing where none runs or failed, unless those that ended can be taken away: the sign then stays until they are
/// gone.
///
/// ## Parameters
///
/// - `jobs` — the program's.
/// - `modifier` — layout around it.
/// - `on_dismiss_ended` — takes away those that ended.
#[compost]
pub fn jobs_sign(jobs: Vec<Job>, modifier: Option<Modifier>, on_dismiss_ended: Option<Callback>) {
    let open = remember(|| false);
    let busy: Vec<_> = (jobs.iter())
        .filter(|job| job.state == JobState::Running)
        .cloned()
        .collect();
    let failed = (jobs.iter())
        .rfind(|job| job.state == JobState::Failed)
        .cloned();
    let ended = jobs.last().filter(|_| on_dismiss_ended.is_some()).cloned();
    if busy.is_empty() && failed.is_none() && !open.get() && ended.is_none() {
        return;
    }
    boxed()
        .modifier(modifier.unwrap_or_default())
        .children(move || {
            let look = Pressable::new(rounded(Dp(4.0)));
            let (busy, failed, ended) = (busy.clone(), failed.clone(), ended.clone());
            row()
                .modifier(
                    pressable(
                        menu_trigger(Modifier::new().height(Dp(20.0)), open.get()),
                        look,
                        move || {
                            open.set(!open.get());
                        },
                    )
                    .padding_symmetric(Dp(4.0), Dp::ZERO),
                )
                .item_spacing(Dp(6.0))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    let words = Ditto::words();
                    let says = |says: String| {
                        text(says)
                            .style(Ditto::types().caption)
                            .color(Ditto::colors().on_surface_variant);
                    };
                    let Some(last) = busy.last() else {
                        if failed.is_some() {
                            dot(Tone::Failed);
                        }
                        let name = failed
                            .as_ref()
                            .or(ended.as_ref())
                            .map(|job| job.name.clone());
                        says(name.unwrap_or_else(|| words.nothing_running()));
                        return;
                    };
                    let one = busy.len() == 1;
                    says(if one {
                        last.name.clone()
                    } else {
                        words.jobs(busy.len())
                    });
                    progress_bar(if one {
                        last.progress()
                    } else {
                        Progress::Unknown
                    })
                    .modifier(Modifier::new().width(Dp(64.0)));
                });
            if open.get() {
                let jobs = jobs.clone();
                layer(
                    Beside::new(Side::Above, Along::End, Dp(4.0).into()),
                    move || {
                        jobs_list(jobs.clone()).on_dismiss_ended_optional(on_dismiss_ended);
                    },
                )
                .on_close(move || open.set(false))
                .focusable(true);
            }
        });
}

/// # jobs_list
///
/// Every one of the jobs: those that failed on top with their reason, those running, then those that ended.
///
/// ## Parameters
///
/// - `jobs` — the program's.
/// - `modifier` — layout around it.
/// - `on_dismiss_ended` — takes away those that ended.
#[compost]
pub fn jobs_list(jobs: Vec<Job>, modifier: Option<Modifier>, on_dismiss_ended: Option<Callback>) {
    let (done, mut now): (Vec<_>, Vec<_>) =
        (jobs.into_iter()).partition(|job| matches!(job.state, JobState::Done | JobState::Stopped));
    now.sort_by_key(|job| job.state != JobState::Failed);
    boxed()
        .modifier(
            modifier
                .unwrap_or_default()
                .width(Dp(380.0))
                .floating(Floating::Menu),
        )
        .children(move || {
            let (now, done) = (now.clone(), done.clone());
            floating_content(move || {
                let (now, done) = (now.clone(), done.clone());
                scroll_column(move || {
                    let (now, done) = (now.clone(), done.clone());
                    column()
                        .modifier(Modifier::new().padding_all(Dp(4.0)))
                        .children(move || {
                            let words = Ditto::words();
                            if now.is_empty() && done.is_empty() {
                                text(words.nothing_running())
                                    .modifier(Modifier::new().padding_all(Dp(8.0)))
                                    .color(Ditto::colors().on_surface_variant);
                            }
                            if !now.is_empty() {
                                heading(words.working());
                            }
                            for (at, job) in now.iter().enumerate() {
                                key((false, at), || {
                                    busy_job(job.clone());
                                });
                            }
                            if !done.is_empty() {
                                job_row(Modifier::new(), Dp(8.0), move || {
                                    let words = Ditto::words();
                                    heading(words.earlier()).modifier(Modifier::new().weight(1.0));
                                    if let Some(dismisses) = on_dismiss_ended {
                                        button(words.dismiss_ended(), move || dismisses.call())
                                            .kind(ButtonKind::Text);
                                    }
                                });
                            }
                            for (at, job) in done.iter().enumerate() {
                                key((true, at), || {
                                    done_job(job.clone());
                                });
                            }
                        });
                })
                .modifier(Modifier::new().fill_max_width());
            });
        });
}

#[compost]
fn heading(words: String, modifier: Option<Modifier>) {
    let mut style = Ditto::types().caption;
    style.font_weight = SEMI_BOLD;
    let stands = modifier.unwrap_or_default();
    text(words)
        .modifier(stands.padding(Padding::new(Dp(8.0), Dp(8.0), Dp(8.0), Dp(4.0))))
        .style(style)
        .color(Ditto::colors().on_surface_variant);
}

#[compost]
fn job_row(modifier: Modifier, gap: Dp, content: RenderSlot) {
    row()
        .modifier(modifier.fill_max_width())
        .item_spacing(gap)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children_shared(content);
}

#[compost]
fn job_name(name: String) {
    text(name)
        .modifier(Modifier::new().weight(1.0))
        .color(Ditto::colors().on_surface);
}

#[compost]
fn done_job(job: Job) {
    let tall = Some(Ditto::sizes().menu_row);
    let mut stands = Modifier::new().size_in(None, None, tall, None);
    if let Some(on_open) = job.on_open.clone() {
        stands = pressable(stands, Pressable::new(rounded(Dp(12.0))), move || {
            on_open.call(());
        });
    }
    job_row(
        stands.padding_symmetric(Dp(12.0), Dp::ZERO),
        Dp(12.0),
        move || {
            let colors = Ditto::colors();
            let (mark, tint) = if job.state == JobState::Stopped {
                (DittoIcons::REMOVE, colors.on_surface_variant)
            } else {
                (DittoIcons::CHECK, colors.success)
            };
            icon(mark).size(Ditto::sizes().small_icon).tint(tint);
            let shown = job.clone();
            column()
                .modifier(
                    Modifier::new()
                        .weight(1.0)
                        .padding_symmetric(Dp::ZERO, Dp(4.0)),
                )
                .children(move || {
                    text(shown.name.clone()).color(Ditto::colors().on_surface);
                    what_of(shown.about.clone());
                });
            text(job.at.clone())
                .style(Ditto::types().caption)
                .color(colors.on_surface_variant);
            dismissed().on_dismiss_optional(job.on_dismiss.clone());
        },
    );
}

#[compost]
fn busy_job(job: Job) {
    column()
        .modifier(Modifier::new().padding(Padding::new(Dp(8.0), Dp(4.0), Dp(8.0), Dp(8.0))))
        .item_spacing(Dp(4.0))
        .children(move || {
            let failed = job.state == JobState::Failed;
            let quiet = Ditto::colors().on_surface_variant;
            let row = job.clone();
            job_row(Modifier::new(), Dp(8.0), move || {
                let words = Ditto::words();
                if failed {
                    icon(DittoIcons::ERROR)
                        .size(Ditto::sizes().small_icon)
                        .tint(Ditto::colors().error);
                }
                job_name(row.name.clone());
                if failed {
                    if let Some(on_retry) = row.on_retry.clone() {
                        button(words.retry(), move || on_retry.call(())).kind(ButtonKind::Text);
                    }
                    dismissed().on_dismiss_optional(row.on_dismiss.clone());
                    return;
                }
                if let Some(share) = row.share {
                    let style = TextStyle {
                        font_features: Some("tnum"),
                        ..Ditto::types().body
                    };
                    text(format!("{}%", (share * 100.0).round() as i32))
                        .style(style)
                        .color(quiet);
                }
                if let Some(on_stop) = row.on_stop.clone() {
                    icon_button(DittoIcons::CLOSE, words.stop(), move || on_stop.call(()))
                        .size(IconSize::Small);
                }
            });
            if failed {
                text(job.why.clone())
                    .style(Ditto::types().caption)
                    .color(quiet)
                    .lines(4);
            } else {
                progress_bar(job.progress());
                what_of(job.about.clone());
            }
        });
}

#[compost]
fn what_of(about: String) {
    if !about.is_empty() {
        text(about)
            .style(Ditto::types().caption)
            .color(Ditto::colors().on_surface_variant)
            .lines(2);
    }
}

#[compost]
fn dismissed(on_dismiss: Option<Handler>) {
    if let Some(on_dismiss) = on_dismiss {
        icon_button(DittoIcons::CLOSE, Ditto::words().dismiss(), move || {
            on_dismiss.call(());
        })
        .size(IconSize::Small);
    }
}
