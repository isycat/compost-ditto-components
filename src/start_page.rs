//! Where a program opens.

use std::rc::Rc;

use compost_components::{
    canvas::{CanvasPaint, CanvasPath, DrawScope, canvas},
    flow_row::flow_row,
    image::image,
    md3::{modifier::ModifierExt as _, scrollable::ScrollableController, theme::TextStyle},
    painter::Painter,
};
use compost_ui::{FocusState, geometry::rotated_box, modifier::FocusModifierExt as _};

use crate::{
    ButtonKind, Handler, MenuEntry, MenuItem, button, context_menu, keycaps, kit::*, match_score,
    search_field, theme::SEMI_BOLD, tooltip,
};

/// What part of a [`Diagram`] a line of it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ink {
    Line,
    Accent,
    Part,
}

/// One path of a [`Diagram`], written as an SVG's is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DiagramMark {
    path: &'static str,
    ink: Ink,
    folds: bool,
    wide: f32,
}

impl DiagramMark {
    const fn new(path: &'static str, ink: Ink) -> Self {
        Self {
            path,
            ink,
            folds: false,
            wide: 2.0,
        }
    }

    /// A plain line.
    pub const fn line(path: &'static str) -> Self {
        Self::new(path, Ink::Line)
    }

    /// A line in the accent.
    pub const fn accent(path: &'static str) -> Self {
        Self::new(path, Ink::Accent)
    }

    /// Accented and filled.
    pub const fn part(path: &'static str) -> Self {
        Self::new(path, Ink::Part)
    }

    /// Dashed, as a fold is.
    pub const fn folds(mut self) -> Self {
        self.folds = true;
        self
    }

    /// How wide the line is, 2 unless said otherwise.
    pub const fn wide(mut self, wide: f32) -> Self {
        self.wide = wide;
        self
    }
}

/// A small drawing in the theme's own colours, on a field of 96 by 72: lines, accented where they matter, and that part
/// filled. Cuts are solid and folds dashed. [`diagram`] draws it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Diagram(&'static [DiagramMark]);

impl Diagram {
    /// Drawn of `marks`, the first at the bottom.
    pub const fn new(marks: &'static [DiagramMark]) -> Self {
        Self(marks)
    }
}

/// # diagram
///
/// Draws a [`Diagram`].
///
/// ## Parameters
///
/// - `drawing` — what is drawn.
/// - `modifier` — says how large, 96 by 72 dp unless said otherwise.
#[compost]
pub fn diagram(drawing: Diagram, modifier: Option<Modifier>) {
    let colors = Ditto::colors();
    let read = move || -> Rc<[(DiagramMark, CanvasPath)]> {
        let marks = drawing.0.iter();
        marks
            .filter_map(|mark| Some((*mark, CanvasPath::from_svg_data(mark.path)?)))
            .collect()
    };
    let paths = remember_with_key(drawing.0.as_ptr() as usize, read).get();
    canvas(move |scope: DrawScope| {
        let scaled = scope.scaled(scope.width / 96.0, scope.height / 72.0, [0.0; 2]);
        for (mark, path) in paths.iter() {
            if mark.ink == Ink::Part {
                scaled.draw_path(path, colors.primary_container);
            }
            let color = if mark.ink == Ink::Line {
                colors.on_surface_variant
            } else {
                colors.primary
            };
            let mut line = CanvasPaint::stroke(color, mark.wide).rounded();
            if mark.folds {
                line = line.dashed(4.0, 4.0);
            }
            scaled.draw_path(path, line);
        }
    })
    .modifier(modifier.unwrap_or_default().size(Dp(96.0), Dp(72.0)));
}

/// # diagram_tile
///
/// A preset in a grid of them: its drawing and its name. A press opens it, or picks it for a panel beside the tiles.
///
/// ## Parameters
///
/// - `name` — its name.
/// - `drawing` — what it is like.
/// - `on_click` — opens or picks it.
/// - `modifier` — layout around it.
/// - `chosen` — whether it is picked.
/// - `tip` — says more of it while pointed at.
#[compost]
pub fn diagram_tile(
    #[prop(into)] name: String,
    drawing: Diagram,
    on_click: Callback,
    modifier: Option<Modifier>,
    chosen: Option<bool>,
    #[prop(into)] tip: Option<String>,
) {
    let chosen = chosen.unwrap_or(false);
    tooltip(tip.unwrap_or_default(), move || {
        let name = name.clone();
        column()
            .modifier(Modifier::new().width(Dp(128.0)))
            .item_spacing(Dp(8.0))
            .children(move || {
                let (colors, shape) = (Ditto::colors(), rounded(Dp(14.0)));
                let ground = if chosen {
                    colors.primary_container
                } else {
                    colors.card
                };
                let (wide, line) = if chosen {
                    (Dp(2.0), colors.primary)
                } else {
                    (Dp(1.0), colors.line)
                };
                let look = Pressable::new(shape).ground(ground);
                let stands = Modifier::new().fill_max_width().height(Dp(92.0));
                boxed()
                    .modifier(
                        pressable(stands, look, move || on_click.call())
                            .inside_line(wide, line, shape),
                    )
                    .alignment(Alignment::Center)
                    .children(move || {
                        diagram(drawing);
                    });
                text(name.clone())
                    .modifier(Modifier::new().padding(Padding::new(
                        Dp(4.0),
                        Dp::ZERO,
                        Dp::ZERO,
                        Dp::ZERO,
                    )))
                    .style(heavy(Ditto::types().body))
                    .color(colors.on_surface)
                    .lines(2);
            });
    })
    .modifier(modifier.unwrap_or_default());
}

fn heavy(mut style: TextStyle) -> TextStyle {
    style.font_weight = SEMI_BOLD;
    style
}

/// One of the up to three things a program begins with. The first is its main one.
#[derive(Clone, PartialEq)]
pub struct StartAction {
    /// What it does.
    pub name: String,
    /// What comes of it.
    pub about: String,
    /// Its picture.
    pub icon: Symbol,
    /// Its shortcut.
    pub keys: Vec<String>,
    /// Does it.
    pub on_click: Handler,
}

impl StartAction {
    /// `name`, which does `on_click`.
    pub fn new(
        name: impl Into<String>,
        about: impl Into<String>,
        icon: Symbol,
        on_click: impl Fn() + 'static,
    ) -> Self {
        Self {
            name: name.into(),
            about: about.into(),
            icon,
            keys: Vec::new(),
            on_click: Handler::new(move |()| on_click()),
        }
    }

    /// Its shortcut.
    pub fn keys(mut self, keys: &[&str]) -> Self {
        self.keys = keys.iter().map(|&key| key.to_owned()).collect();
        self
    }
}

/// Something worked on before, with a picture of what it really looks like.
#[derive(Clone, PartialEq)]
pub struct RecentDocument {
    /// Its name.
    pub name: String,
    /// Where it lies: its tooltip.
    pub path: String,
    /// Not where it was: it stays, dimmed, until it is found again or removed.
    pub missing: bool,
    /// Finds it again.
    pub on_find: Option<Handler>,
    /// Takes it off the list.
    pub on_remove: Option<Handler>,
    /// What else can be done with it.
    pub menu: Option<Handler<(), Vec<MenuEntry>>>,
    /// Opens it.
    pub on_open: Handler,
    /// Draws what it looks like.
    pub picture: Handler,
}

impl RecentDocument {
    /// `name` at `path`, which `on_open` opens and `picture` draws.
    pub fn new(
        name: impl Into<String>,
        path: impl Into<String>,
        on_open: impl Fn() + 'static,
        picture: impl Fn() + 'static,
    ) -> Self {
        Self {
            name: name.into(),
            path: path.into(),
            missing: false,
            on_find: None,
            on_remove: None,
            menu: None,
            on_open: Handler::new(move |()| on_open()),
            picture: Handler::new(move |()| picture()),
        }
    }

    /// Not where it was, until `on_find` finds it again.
    pub fn missing(mut self, on_find: impl Fn() + 'static) -> Self {
        self.missing = true;
        self.on_find = Some(Handler::new(move |()| on_find()));
        self
    }

    /// Takes it off the list.
    pub fn on_remove(mut self, on_remove: impl Fn() + 'static) -> Self {
        self.on_remove = Some(Handler::new(move |()| on_remove()));
        self
    }

    /// What else can be done with it.
    pub fn menu(mut self, menu: impl Fn() -> Vec<MenuEntry> + 'static) -> Self {
        self.menu = Some(Handler::new(move |()| menu()));
        self
    }

    /// What its menu lists, asked for as it opens. The words are asked of the theme now.
    fn entries(&self) -> Handler<(), Vec<MenuEntry>> {
        let words = Ditto::words();
        let (finds, removes) = (words.find_it(), words.remove());
        let document = self.clone();
        Handler::new(move |()| {
            let does = |name: &str, does: &Handler| {
                let does = does.clone();
                MenuItem::new(name, move || does.call(())).into()
            };
            let mut entries = Vec::new();
            if let Some(find) = document.on_find.as_ref().filter(|_| document.missing) {
                entries.push(does(&finds, find));
            }
            if let Some(menu) = &document.menu {
                entries.extend(menu.call(()));
            }
            if let Some(remove) = &document.on_remove {
                entries.push(does(&removes, remove));
            }
            entries
        })
    }
}

/// Something to start from.
#[derive(Clone, PartialEq)]
pub struct Preset {
    /// Its name.
    pub name: String,
    /// What it is like.
    pub drawing: Diagram,
    /// Says more of it.
    pub about: String,
    /// Whether it is picked.
    pub chosen: bool,
    /// Opens it.
    pub on_open: Handler,
}

impl Preset {
    /// `name`, which `on_open` opens.
    pub fn new(name: impl Into<String>, drawing: Diagram, on_open: impl Fn() + 'static) -> Self {
        Self {
            name: name.into(),
            drawing,
            about: String::new(),
            chosen: false,
            on_open: Handler::new(move |()| on_open()),
        }
    }

    /// Says more of it.
    pub fn about(mut self, about: impl Into<String>) -> Self {
        self.about = about.into();
        self
    }

    /// Whether it is picked.
    pub fn chosen(mut self, chosen: bool) -> Self {
        self.chosen = chosen;
        self
    }
}

/// Presets under a name of their own: samples, kinds of box.
#[derive(Clone, PartialEq)]
pub struct PresetGroup {
    /// The name.
    pub name: String,
    /// What stands under it.
    pub presets: Vec<Preset>,
}

fn heading(under: Modifier, level: u32) -> Modifier {
    under.semantics(SemanticsArgs {
        heading_level: Some(level),
        ..SemanticsArgs::default()
    })
}

/// # start_page
///
/// Where a program opens, and where something new begins inside one.
///
/// At the left stand its mark, its name, what it is for and up to three actions; at the right the recent documents and
/// the presets. Typing anywhere filters both, and Enter opens the first.
///
/// ## Parameters
///
/// - `name` — the program's.
/// - `line` — what it is for.
/// - `mark` — its mark.
/// - `actions` — what it begins with, the first being its main one.
/// - `recent` — what was worked on before.
/// - `presets` — what to start from.
/// - `modifier` — layout around it.
/// - `wordmark` — the name as the program writes it, in place of plain text.
/// - `foot` — small print at the foot, as the build.
/// - `beside` — a panel beside the tiles, with the settings of a preset that has some.
#[compost]
pub fn start_page(
    #[prop(into)] name: String,
    #[prop(into)] line: String,
    #[prop(into)] mark: Painter,
    actions: Vec<StartAction>,
    recent: Vec<RecentDocument>,
    presets: Vec<PresetGroup>,
    modifier: Option<Modifier>,
    wordmark: Option<RenderSlot>,
    #[prop(into)] foot: Option<String>,
    beside: Option<RenderSlot>,
) {
    let query = remember(String::new);
    let typing = remember(|| false);
    let page = remember(FocusRequester::new).get();
    let left = remember(ScrollableController::new);
    let right = remember(ScrollableController::new);
    launch((), async move {
        page.request_focus();
    });
    let asked = query.get();
    let fits = |name: &str| asked.is_empty() || match_score(name, &asked).is_some();
    let nothing_there = recent.iter().all(|document| !fits(&document.name));
    let documents: Vec<_> = (recent.into_iter())
        .filter(|document| fits(&document.name))
        .collect();
    let groups: Vec<_> = (presets.into_iter())
        .map(|mut group| {
            group.presets.retain(|preset| fits(&preset.name));
            group
        })
        .filter(|group| !group.presets.is_empty())
        .collect();
    let first = (documents.iter())
        .find(|document| !document.missing)
        .map(|document| document.on_open.clone())
        .or_else(|| groups.first().map(|group| group.presets[0].on_open.clone()));
    let open_first = Callback::new(move || {
        if let Some(first) = &first {
            first.call(());
        }
    });
    let stands = modifier
        .unwrap_or_default()
        .fill_max_size()
        .background(Ditto::colors().surface)
        .clip_to_bounds();
    let keyed = stands.on_key_event(move |event| {
        if !event.is_key_down()
            || typing.get()
            || (event.is_ctrl_pressed() || event.is_meta_pressed())
            || event.is_alt_pressed()
        {
            return false;
        }
        let asks = query.with(|query| !query.is_empty());
        match event.named() {
            Some(NamedKey::Escape) if asks => query.set(String::new()),
            Some(NamedKey::Enter) if asks => open_first.call(),
            Some(NamedKey::Backspace) if asks => query.with_mut(|query| {
                query.pop();
            }),
            _ => match event.character().filter(|letter| !letter.is_whitespace()) {
                Some(letter) => query.with_mut(|query| query.push(letter)),
                None => return false,
            },
        }
        true
    });
    let foot = foot.unwrap_or_default();
    boxed()
        .modifier(keyed.focus_requester(page).focusable())
        .children(move || {
            // The mark once more, large and faint, off the corner.
            let large = mark.clone();
            rotated_box(-14.0)
                .modifier(
                    Modifier::new()
                        .align(Alignment::BottomEnd)
                        .offset(Dp(170.0), Dp(190.0))
                        .required_size(Dp(640.0), Dp(640.0))
                        .alpha(0.05),
                )
                .child(move || {
                    image()
                        .painter(large.clone())
                        .modifier(Modifier::new().fill_max_size());
                });
            let (name, line, mark) = (name.clone(), line.clone(), mark.clone());
            let (actions, documents, groups) = (actions.clone(), documents.clone(), groups.clone());
            row()
                .modifier(Modifier::new().fill_max_size())
                .children(move || {
                    let (name, line, mark) = (name.clone(), line.clone(), mark.clone());
                    let actions = actions.clone();
                    column()
                        .modifier(
                            Modifier::new()
                                .fill_max_height()
                                .vertical_scroll(left)
                                .padding(Padding::new(Dp(56.0), Dp(56.0), Dp(24.0), Dp(40.0)))
                                .width(Dp(300.0)),
                        )
                        .item_spacing(Dp(4.0))
                        .children(move || {
                            image().painter(mark.clone()).modifier(
                                Modifier::new()
                                    .offset(Dp(-4.0), Dp::ZERO)
                                    .size(Dp(104.0), Dp(104.0)),
                            );
                            let colors = Ditto::colors();
                            match wordmark {
                                Some(wordmark) => wordmark.render(),
                                None => {
                                    text(name.clone())
                                        .modifier(heading(Modifier::new(), 1))
                                        .style(Ditto::types().headline)
                                        .color(colors.on_surface);
                                }
                            }
                            text(line.clone())
                                .style(Ditto::types().page)
                                .color(colors.on_surface_variant)
                                .lines(4);
                            spacer().modifier(Modifier::new().height(Dp(20.0)));
                            for (at, action) in actions.iter().take(3).enumerate() {
                                key(at, || {
                                    begins(action.clone(), at == 0);
                                });
                            }
                        });
                    let (documents, groups) = (documents.clone(), groups.clone());
                    boxed()
                        .modifier(Modifier::new().weight(1.0).fill_max_height())
                        .children(move || {
                            let (documents, groups) = (documents.clone(), groups.clone());
                            column()
                                .modifier(
                                    Modifier::new()
                                        .fill_max_size()
                                        .vertical_scroll(right)
                                        .padding(Padding::new(
                                            Dp(24.0),
                                            Dp(56.0),
                                            Dp(40.0),
                                            Dp(40.0),
                                        )),
                                )
                                .children(move || {
                                    search_line(query, typing, open_first);
                                    let documents = documents.clone();
                                    tiles(move || {
                                        for (at, document) in documents.iter().enumerate() {
                                            key((at, document.path.clone()), || {
                                                recent_tile(document.clone());
                                            });
                                        }
                                    });
                                    let asks = query.with(|query| !query.is_empty());
                                    if nothing_there && (!asks || groups.is_empty()) {
                                        let words = Ditto::words();
                                        text(if asks {
                                            words.nothing_by_that_name()
                                        } else {
                                            words.nothing_recent()
                                        })
                                        .color(Ditto::colors().on_surface_variant);
                                    }
                                    for group in &groups {
                                        key(group.name.clone(), || {
                                            preset_tiles(group.clone());
                                        });
                                    }
                                });
                            if let Some(beside) = beside {
                                boxed()
                                    .modifier(
                                        Modifier::new()
                                            .align(Alignment::TopEnd)
                                            .padding_all(Dp(16.0)),
                                    )
                                    .children_shared(beside);
                            }
                        });
                });
            if !foot.is_empty() {
                text(foot.clone())
                    .modifier(
                        Modifier::new()
                            .align(Alignment::BottomEnd)
                            .padding(Padding::new(Dp::ZERO, Dp::ZERO, Dp(14.0), Dp(12.0))),
                    )
                    .style(Ditto::types().caption)
                    .color(Ditto::colors().on_surface_variant);
            }
        });
}

#[compost]
fn search_line(query: State<String>, typing: State<bool>, open_first: Callback) {
    row()
        .modifier(Modifier::new().fill_max_width().padding(Padding::new(
            Dp::ZERO,
            Dp::ZERO,
            Dp::ZERO,
            Dp(14.0),
        )))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            let words = Ditto::words();
            text(words.recent())
                .modifier(heading(Modifier::new().weight(1.0), 2))
                .style(Ditto::types().headline)
                .color(Ditto::colors().on_surface);
            search_field(query.get(), move |asked| query.set(asked), words.search())
                .modifier(Modifier::new().width(Dp(240.0)).on_focus_changed(
                    move |now: FocusState| {
                        typing.set_if_changed(now.has_focus());
                    },
                ))
                .on_enter(move || open_first.call());
        });
}

#[compost]
fn tiles(content: RenderSlot) {
    flow_row()
        .item_spacing(Dp(16.0))
        .line_spacing(Dp(16.0))
        .children_shared(content);
}

#[compost]
fn preset_tiles(group: PresetGroup) {
    text(group.name)
        .modifier(heading(
            Modifier::new().padding(Padding::new(Dp::ZERO, Dp(32.0), Dp::ZERO, Dp(14.0))),
            2,
        ))
        .style(Ditto::types().headline)
        .color(Ditto::colors().on_surface);
    let presets = group.presets;
    tiles(move || {
        for preset in &presets {
            let opens = preset.on_open.clone();
            key(preset.name.clone(), || {
                diagram_tile(preset.name.clone(), preset.drawing, move || opens.call(()))
                    .chosen(preset.chosen)
                    .tip(preset.about.clone());
            });
        }
    });
}

#[compost]
fn begins(action: StartAction, main: bool) {
    let colors = Ditto::colors();
    let (ink, ground) = if main {
        (colors.on_primary, colors.primary)
    } else {
        (colors.on_surface, colors.card)
    };
    let look = Pressable::new(rounded(Dp(14.0))).ground(ground);
    let stands = Modifier::new()
        .padding(Padding::new(Dp::ZERO, Dp(6.0), Dp::ZERO, Dp::ZERO))
        .fill_max_width()
        .size_in(None, None, Some(Dp(60.0)), None);
    let does = action.on_click.clone();
    row()
        .modifier(
            pressable(stands, look, move || does.call(())).padding_symmetric(Dp(16.0), Dp(10.0)),
        )
        .item_spacing(Dp(14.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            icon(action.icon)
                .size(Dp(20.0))
                .tint(if main { ink } else { colors.primary });
            let (name, about) = (action.name.clone(), action.about.clone());
            column()
                .modifier(Modifier::new().weight(1.0))
                .item_spacing(Dp(1.0))
                .children(move || {
                    text(name.clone())
                        .style(heavy(Ditto::types().page))
                        .color(ink);
                    text(about.clone())
                        .style(Ditto::types().caption)
                        .color(ink.with_alpha(ink.a * 0.8));
                });
            if !Ditto::touch() {
                keycaps(action.keys.clone());
            }
        });
}

#[compost]
fn recent_tile(document: RecentDocument) {
    let shown = document.clone();
    tooltip(document.path.clone(), move || {
        let shown = shown.clone();
        let entries = shown.entries();
        context_menu(
            move || entries.call(()),
            move || {
                let (colors, wide) = (Ditto::colors(), Dp(232.0));
                let look = Pressable::new(rounded(Dp(12.0)))
                    .enabled(!shown.missing)
                    .ground(colors.card);
                let opens = shown.on_open.clone();
                let (name, picture) = (shown.name.clone(), shown.picture.clone());
                column()
                    .modifier(pressable(Modifier::new().width(wide), look, move || {
                        opens.call(())
                    }))
                    .children(move || {
                        let picture = picture.clone();
                        boxed()
                            .modifier(
                                Modifier::new()
                                    .fill_max_width()
                                    .height(Dp(130.0))
                                    .background(colors.surface_container),
                            )
                            .alignment(Alignment::Center)
                            .children(move || picture.call(()));
                        text(name.clone())
                            .modifier(Modifier::new().padding_symmetric(Dp(14.0), Dp(10.0)))
                            .style(heavy(Ditto::types().body))
                            .color(colors.on_surface);
                    });
                if !shown.missing {
                    return;
                }
                // At full strength, over what is dimmed.
                let (find, remove) = (shown.on_find.clone(), shown.on_remove.clone());
                row()
                    .modifier(Modifier::new().width(wide).height(Dp(130.0)))
                    .main_axis_alignment(MainAxisAlignment::Center)
                    .item_spacing(Dp(8.0))
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .children(move || {
                        let find = find.clone();
                        button(Ditto::words().find_it(), move || {
                            if let Some(find) = &find {
                                find.call(());
                            }
                        });
                        if let Some(remove) = remove.clone() {
                            button(Ditto::words().remove(), move || remove.call(()))
                                .kind(ButtonKind::Text);
                        }
                    });
            },
        );
    });
}
