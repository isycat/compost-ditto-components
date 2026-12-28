//! Where a program opens.

use std::rc::Rc;

use compost_components::{
    boxed::box_with_constraints,
    canvas::{CanvasPaint, CanvasPath, DrawScope, canvas},
    flow_row::flow_row,
    image::image,
    md3::{
        modifier::ModifierExt as _,
        scrollable::{ScrollState, remember_scroll_state},
        theme::TextStyle,
    },
    painter::Painter,
};
use compost_foundation::modifier::ClickableArgs;
use compost_ui::{
    Constraint, FocusProperties, FocusState, LayoutCoordinates, PxPosition,
    modifier::{CursorModifierExt as _, FocusModifierExt as _},
    provide_context,
    winit::{keyboard::KeyCode, window::CursorIcon},
};

use crate::{
    ButtonKind, Handler, LabelColumn, MenuEntry, MenuItem, button, context_menu,
    keycap::inked_keycaps,
    kit::*,
    match_score, middle_scroll,
    press::{focus_ring, state_layer},
    search_field,
    theme::SEMI_BOLD,
    tooltip,
};

/// What part of a [`Diagram`] a line of it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ink {
    Line,
    Accent,
    Part,
}

/// One path of a [`Diagram`].
pub struct Mark {
    path: CanvasPath,
    ink: Ink,
    folds: bool,
    wide: f32,
}

impl Mark {
    /// Dashes it, as a fold is.
    pub fn folds(&mut self) -> &mut Self {
        self.folds = true;
        self
    }

    /// Sets how wide its line is, 2 unless said otherwise.
    pub fn wide(&mut self, wide: f32) -> &mut Self {
        self.wide = wide;
        self
    }
}

/// Draws a [`Diagram`]. Each path is written as an SVG's is.
pub struct Pen(Vec<Mark>);

impl Pen {
    /// A plain line.
    pub fn line(&mut self, path: &str) -> &mut Mark {
        self.put(path, Ink::Line)
    }

    /// A line in the accent.
    pub fn accent(&mut self, path: &str) -> &mut Mark {
        self.put(path, Ink::Accent)
    }

    /// Accented and filled.
    pub fn part(&mut self, path: &str) -> &mut Mark {
        self.put(path, Ink::Part)
    }

    fn put(&mut self, path: &str, ink: Ink) -> &mut Mark {
        self.0.push(Mark {
            path: CanvasPath::from_svg_data(path).expect("the path is written as an SVG's is"),
            ink,
            folds: false,
            wide: 2.0,
        });
        self.0.last_mut().expect("one was just put")
    }
}

/// A small drawing in the theme's own colours, on a field of 96 by 72: lines, accented where they matter, and that part
/// filled. Cuts are solid and folds dashed. [`diagram`] draws it.
#[derive(Clone)]
pub struct Diagram(Rc<[Mark]>);

impl PartialEq for Diagram {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Diagram {
    /// What `draw` puts down, the first at the bottom.
    pub fn new(draw: impl FnOnce(&mut Pen)) -> Self {
        let mut pen = Pen(Vec::new());
        draw(&mut pen);
        Self(pen.0.into())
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
    canvas(move |scope: DrawScope| {
        let scaled = scope.scaled(scope.width / 96.0, scope.height / 72.0, [0.0; 2]);
        for mark in drawing.0.iter() {
            if mark.ink == Ink::Part {
                scaled.draw_path(&mark.path, colors.track);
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
            scaled.draw_path(&mark.path, line);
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
/// - `line` — stands quietly under the name where it tells presets apart, as a code or a size.
#[compost]
pub fn diagram_tile(
    #[prop(into)] name: String,
    drawing: Diagram,
    on_click: Callback,
    modifier: Option<Modifier>,
    chosen: Option<bool>,
    #[prop(into)] tip: Option<String>,
    #[prop(into)] line: Option<String>,
) {
    let picture = move || {
        diagram(drawing.clone());
    };
    let (tip, line) = (tip.unwrap_or_default(), line.unwrap_or_default());
    tile(name, on_click, picture, chosen.unwrap_or(false), tip, line).modifier_optional(modifier);
}

/// # picture_tile
///
/// A [`diagram_tile`] with a real picture of the thing, as a sample or a sound's wave: it fills the frame, 128 by 92.
///
/// ## Parameters
///
/// - `name` — its name.
/// - `on_click` — opens or picks it.
/// - `picture` — draws it.
/// - `modifier` — layout around it.
/// - `chosen` — whether it is picked.
/// - `tip` — says more of it while pointed at.
/// - `line` — stands quietly under the name where it tells presets apart, as a code or a size.
#[compost]
pub fn picture_tile(
    #[prop(into)] name: String,
    on_click: Callback,
    picture: RenderSlot,
    modifier: Option<Modifier>,
    chosen: Option<bool>,
    #[prop(into)] tip: Option<String>,
    #[prop(into)] line: Option<String>,
) {
    let picture = move || {
        boxed()
            .modifier(Modifier::new().fill_max_size().clip_shape(rounded(TILE)))
            .alignment(Alignment::Center)
            .children_shared(picture);
    };
    let (tip, line) = (tip.unwrap_or_default(), line.unwrap_or_default());
    tile(name, on_click, picture, chosen.unwrap_or(false), tip, line).modifier_optional(modifier);
}

/// How round a tile's corners are.
const TILE: Dp = Dp(14.0);

#[compost]
fn tile(
    name: String,
    on_click: Callback,
    picture: RenderSlot,
    chosen: bool,
    tip: String,
    line: String,
    modifier: Option<Modifier>,
) {
    let source = remember(InteractionState::new);
    let focus = remember(FocusRequester::new).get();
    tooltip(tip, move || {
        let (name, under) = (name.clone(), line.clone());
        // One button, name and all; the picture alone shows the press.
        let pressed = Modifier::new()
            .width(Dp(128.0))
            .hover_cursor_icon(CursorIcon::Pointer)
            .clickable(ClickableArgs {
                on_click,
                role: Some(Role::Button),
                interaction_state: Some(source),
                focus_requester: Some(focus),
                ..ClickableArgs::default()
            });
        column()
            .modifier(pressed)
            .item_spacing(Dp(8.0))
            .children(move || {
                let (colors, shape) = (Ditto::colors(), rounded(TILE));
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
                let stands = Modifier::new().fill_max_width().height(Dp(92.0));
                let grounded = focus_ring(stands, shape, focus)
                    .background_with_shape(ground, shape)
                    .clip_shape(shape);
                boxed()
                    .modifier(state_layer(grounded, source).border_with_shape(wide, line, shape))
                    .alignment(Alignment::Center)
                    .children_shared(picture);
                let (name, under) = (name.clone(), under.clone());
                column()
                    .modifier(Modifier::new().padding(Padding::new(
                        Dp(4.0),
                        Dp::ZERO,
                        Dp::ZERO,
                        Dp::ZERO,
                    )))
                    .children(move || {
                        text(name.clone())
                            .style(heavy(Ditto::types().body))
                            .color(colors.on_surface)
                            .lines(2);
                        if !under.is_empty() {
                            text(under.clone())
                                .style(Ditto::types().caption)
                                .color(colors.on_surface_variant);
                        }
                    });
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

/// Something worked on before, with a picture of what it really looks like; without one, as a directory, a row with its
/// icon and where it lies.
#[derive(Clone, PartialEq)]
pub struct RecentDocument {
    /// Its name.
    pub name: String,
    /// Where it lies: its tooltip, and under the name of one without a picture.
    pub path: String,
    /// Not where it was: it stays, and says so with its `path`, until it is found again or removed.
    pub missing: bool,
    /// Finds it again.
    pub on_find: Option<Handler>,
    /// Takes it off the list.
    pub on_remove: Option<Handler>,
    /// What else can be done with it.
    pub menu: Option<Handler<(), Vec<MenuEntry>>>,
    /// Opens it.
    pub on_open: Handler,
    /// Stands before one without a picture.
    pub icon: Symbol,
    /// Stands under the name of one with a picture, where that tells it apart, as its kind. The search finds it by this
    /// too.
    pub line: String,
    /// Draws what it looks like.
    pub picture: Option<Handler>,
}

impl RecentDocument {
    /// `name` at `path`, which `on_open` opens.
    pub fn new(
        name: impl Into<String>,
        path: impl Into<String>,
        on_open: impl Fn() + 'static,
    ) -> Self {
        Self {
            name: name.into(),
            path: path.into(),
            missing: false,
            on_find: None,
            on_remove: None,
            menu: None,
            on_open: Handler::new(move |()| on_open()),
            icon: DittoIcons::FOLDER_OPEN,
            line: String::new(),
            picture: None,
        }
    }

    /// Draws what it looks like.
    pub fn picture(mut self, picture: impl Fn() + 'static) -> Self {
        self.picture = Some(Handler::new(move |()| picture()));
        self
    }

    /// Stands before one without a picture.
    pub fn icon(mut self, icon: Symbol) -> Self {
        self.icon = icon;
        self
    }

    /// Stands under the name of one with a picture, as its kind.
    pub fn line(mut self, line: impl Into<String>) -> Self {
        self.line = line.into();
        self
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
    /// What it is like; empty where it has a `picture`.
    pub drawing: Diagram,
    /// What it really looks like, in place of a drawing.
    pub picture: Option<Handler>,
    /// Says more of it.
    pub about: String,
    /// Whether it is picked.
    pub chosen: bool,
    /// Stands under its name where that tells it apart, as a code or a size. The search finds it by this too.
    pub line: String,
    /// Opens it.
    pub on_open: Handler,
}

impl Preset {
    /// `name`, which `on_open` opens.
    pub fn new(name: impl Into<String>, drawing: Diagram, on_open: impl Fn() + 'static) -> Self {
        Self {
            name: name.into(),
            drawing,
            picture: None,
            about: String::new(),
            chosen: false,
            line: String::new(),
            on_open: Handler::new(move |()| on_open()),
        }
    }

    /// `name`, which `on_open` opens, with a `picture` of what it really looks like.
    pub fn pictured(
        name: impl Into<String>,
        picture: impl Fn() + 'static,
        on_open: impl Fn() + 'static,
    ) -> Self {
        Self {
            picture: Some(Handler::new(move |()| picture())),
            ..Self::new(name, Diagram::new(|_| {}), on_open)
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

    /// Stands under its name where that tells it apart, as a code or a size.
    pub fn line(mut self, line: impl Into<String>) -> Self {
        self.line = line.into();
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
/// At the left stand its mark, its name, what it is for and up to three actions, then what more it has there; at the
/// right the recent documents, the presets and the program's own cards. Typing anywhere filters both, and Enter opens
/// the first. Many groups of presets stand side by side under one name, each with a small one of its own; without it each
/// has a large one. While something new is being asked for, its form stands above the recent documents, as a
/// [`start_form`], and is scrolled to as it comes. Under 676 wide all of it is one column.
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
/// - `recent_name` — over the recent documents.
/// - `search` — what the search field says while empty. `None` for none until something is typed, as over a few
///   directories.
/// - `side` — more under the actions.
/// - `below` — the program's own cards, under the presets.
/// - `beside` — a panel beside the tiles, with the settings of a preset that has some.
/// - `presets_name` — the one name over all groups of presets.
/// - `form` — what is asked before something new is made.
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
    #[prop(into)] recent_name: Option<String>,
    search: Option<Option<String>>,
    side: Option<RenderSlot>,
    below: Option<RenderSlot>,
    beside: Option<RenderSlot>,
    #[prop(into)] presets_name: Option<String>,
    form: Option<RenderSlot>,
) {
    let presets_name = presets_name.unwrap_or_default();
    let query = remember(String::new);
    let typing = remember(|| false);
    let page = remember(FocusRequester::new).get();
    let beginnings = remember_scroll_state();
    let works = remember_scroll_state();
    // How far down the form begins, once it is placed.
    let form_at = remember(|| None::<f32>);
    launch((), async move {
        page.request_focus();
    });
    let fits = move |name: &str| {
        query.with(|asked| asked.is_empty() || match_score(name, asked).is_some())
    };
    let found = move |document: &RecentDocument| {
        fits(&document.name) || !document.line.is_empty() && fits(&document.line)
    };
    let documents_found = move || -> Vec<RecentDocument> {
        (recent.iter())
            .filter(|document| found(document))
            .cloned()
            .collect()
    };
    let groups_found = move || -> Vec<PresetGroup> {
        (presets.iter().cloned())
            .map(|mut group| {
                group.presets.retain(|preset| {
                    fits(&preset.name) || !preset.line.is_empty() && fits(&preset.line)
                });
                group
            })
            .filter(|group| !group.presets.is_empty())
            .collect()
    };
    let documents = documents_found();
    let groups = groups_found();
    // Enter may come before what was typed is drawn: it opens what the words find now, not what the last frame showed.
    let open_first = Callback::new(move || {
        let documents = documents_found();
        let first = (documents.iter())
            .find(|document| !document.missing)
            .map(|document| document.on_open.clone())
            .or_else(|| Some(groups_found().first()?.presets[0].on_open.clone()));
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
        match event.key() {
            Some(KeyCode::Escape) if asks => query.set(String::new()),
            Some(KeyCode::Enter) if asks => open_first.call(),
            Some(KeyCode::Backspace) if asks => query.with_mut(|query| {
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
    let recent_name = recent_name.unwrap_or_else(|| Ditto::words().recent());
    let search = search.unwrap_or_else(|| Some(Ditto::words().search()));
    boxed()
        .modifier(keyed.focus_requester(page).focusable())
        .children(move || {
            // The mark once more, large and faint, off the corner.
            image().painter(mark.clone()).modifier(
                Modifier::new()
                    .align(Alignment::BottomEnd)
                    .offset(Dp(170.0), Dp(190.0))
                    .required_size(Dp(640.0), Dp(640.0))
                    .rotate(-14.0)
                    .alpha(0.05),
            );
            let begins = Begin {
                name: name.clone(),
                line: line.clone(),
                mark: mark.clone(),
                actions: actions.clone(),
            };
            let work = Work {
                documents: documents.clone(),
                groups: groups.clone(),
                recent_name: recent_name.clone(),
                search: search.clone(),
                presets_name: presets_name.clone(),
            };
            box_with_constraints(move |given: Constraint| {
                let single = (given.width.max).is_some_and(|most| most < ONE_COLUMN.to_px());
                let (asks, placed) = (form.is_some(), form_at.with(Option::is_some));
                launch((asks, single, placed), async move {
                    if !asks {
                        form_at.set_if_changed(None);
                    } else if let Some(at) = form_at.get() {
                        works.animate_scroll_to((at - Dp(56.0).to_pixels_f32().round()).max(0.0));
                    }
                });
                let (begins, work) = (begins.clone(), work.clone());
                let begin = move || {
                    beginning(begins.clone())
                        .wordmark_optional(wordmark)
                        .side_optional(side);
                };
                let work = move || {
                    working(work.clone(), query, typing, open_first, form_at, single)
                        .form_optional(form)
                        .below_optional(below);
                };
                let scrolls = |under: Modifier, by: ScrollState| {
                    middle_scroll(under, by).vertical_scroll(by.controller())
                };
                if single {
                    // One column of both, where there is no room for the works beside the rest.
                    let room = Padding::new(Dp(24.0), Dp(32.0), Dp(24.0), Dp(40.0));
                    column()
                        .modifier(scrolls(Modifier::new().fill_max_size(), works).padding(room))
                        .children(move || {
                            let below = Padding::new(Dp::ZERO, Dp::ZERO, Dp::ZERO, Dp(32.0));
                            column()
                                .modifier(
                                    Modifier::new()
                                        .size_in(None, Some(Dp(456.0)), None, None)
                                        .fill_max_width()
                                        .padding(below),
                                )
                                .item_spacing(Dp(4.0))
                                .children(begin.clone());
                            work();
                        });
                } else {
                    row()
                        .modifier(Modifier::new().fill_max_size())
                        .children(move || {
                            let room = Padding::new(Dp(56.0), Dp(56.0), Dp(24.0), Dp(40.0));
                            let tall = Modifier::new().fill_max_height();
                            column()
                                .modifier(
                                    scrolls(tall.clone(), beginnings)
                                        .padding(room)
                                        .width(Dp(276.0)),
                                )
                                .item_spacing(Dp(4.0))
                                .children(begin.clone());
                            let room = Padding::new(Dp(24.0), Dp(56.0), Dp(40.0), Dp(40.0));
                            column()
                                .modifier(scrolls(tall.weight(1.0), works).padding(room))
                                .children(work.clone());
                        });
                }
                if let Some(beside) = beside {
                    let stands = Modifier::new().align(Alignment::TopEnd);
                    boxed()
                        .modifier(stands.padding_all(Dp(16.0)))
                        .children_shared(beside);
                }
            })
            .modifier(Modifier::new().fill_max_size());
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

/// Less than this and a recent document no longer fits beside what the page begins with.
const ONE_COLUMN: Dp = Dp(676.0);

/// What a [`start_page`] says of its program.
#[derive(Clone, PartialEq)]
struct Begin {
    name: String,
    line: String,
    mark: Painter,
    actions: Vec<StartAction>,
}

#[compost]
fn beginning(of: Begin, wordmark: Option<RenderSlot>, side: Option<RenderSlot>) {
    image().painter(of.mark).modifier(
        Modifier::new()
            .offset(Dp(-4.0), Dp::ZERO)
            .size(Dp(104.0), Dp(104.0)),
    );
    let colors = Ditto::colors();
    match wordmark {
        Some(wordmark) => wordmark.render(),
        None => {
            text(of.name)
                .modifier(heading(Modifier::new(), 1))
                .style(Ditto::types().headline)
                .color(colors.on_surface);
        }
    }
    if !of.line.is_empty() {
        text(of.line)
            .style(Ditto::types().page)
            .color(colors.on_surface_variant)
            .lines(4);
    }
    spacer().modifier(Modifier::new().height(Dp(18.0)));
    for (at, action) in of.actions.into_iter().take(3).enumerate() {
        key(at, || {
            begins(action, at == 0);
        });
    }
    if let Some(side) = side {
        side.render();
    }
}

/// What a [`start_page`] has to go on with, as far as the words typed find it.
#[derive(Clone, PartialEq)]
struct Work {
    documents: Vec<RecentDocument>,
    groups: Vec<PresetGroup>,
    recent_name: String,
    search: Option<String>,
    presets_name: String,
}

#[compost]
fn working(
    of: Work,
    query: State<String>,
    typing: State<bool>,
    open_first: Callback,
    form_at: State<Option<f32>>,
    single: bool,
    form: Option<RenderSlot>,
    below: Option<RenderSlot>,
) {
    let Work {
        documents,
        groups,
        recent_name,
        search,
        presets_name,
    } = of;
    if let Some(form) = form {
        let stands = Modifier::new()
            .on_layout_coordinates(move |now: LayoutCoordinates| {
                let over = now.parent.map_or(0.0, |parent| {
                    parent.local_to_window.map_point(PxPosition::ZERO).y
                });
                form_at.set_if_changed(Some((now.window_bounds().y - over).round()));
            })
            .padding(Padding::new(Dp::ZERO, Dp::ZERO, Dp::ZERO, Dp(32.0)));
        boxed().modifier(stands).children_shared(form);
    }
    search_line(recent_name, query, typing, open_first, single).search_optional(search);
    let nothing_there = documents.is_empty();
    let (pictured, plain): (Vec<_>, Vec<_>) =
        (documents.into_iter()).partition(|document| document.picture.is_some());
    let both = !pictured.is_empty() && !plain.is_empty();
    tiles(Dp(16.0), move || {
        for (at, document) in pictured.iter().enumerate() {
            key((at, document.path.clone()), || {
                recent_tile(document.clone());
            });
        }
    });
    if both {
        spacer().modifier(Modifier::new().height(Dp(16.0)));
    }
    tiles(Dp(8.0), move || {
        for (at, document) in plain.iter().enumerate() {
            key((at, document.path.clone()), || {
                plain_document(document.clone());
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
    if presets_name.is_empty() {
        for group in groups {
            key(group.name.clone(), || {
                page_heading(group.name.clone());
                preset_tiles(group, Dp(16.0));
            });
        }
    } else if !groups.is_empty() {
        presets_together(presets_name, groups);
    }
    if let Some(below) = below {
        below.render();
    }
}

/// # start_form
///
/// What a [`start_page`] asks before it makes something new: its name, the rows, each a
/// [`property_row`](crate::property_row()), and at the right Cancel and what makes it. Enter does that too, once a field
/// has kept its value with the first, and Escape cancels; neither makes anything while it is not `ready`.
///
/// ## Parameters
///
/// - `name` — what is made.
/// - `go` — says what makes it.
/// - `on_go` — makes it.
/// - `on_cancel` — closes the form.
/// - `rows` — what is asked.
/// - `modifier` — layout around it.
/// - `ready` — whether it can be made; it can, unless said otherwise.
#[compost]
pub fn start_form(
    #[prop(into)] name: String,
    #[prop(into)] go: String,
    on_go: Callback,
    on_cancel: Callback,
    rows: RenderSlot,
    modifier: Option<Modifier>,
    ready: Option<bool>,
) {
    let ready = ready.unwrap_or(true);
    let keys = remember(FocusRequester::new).get();
    launch((), async move {
        keys.request_focus();
    });
    let stands = modifier
        .unwrap_or_default()
        .size_in(None, Some(Dp(456.0)), None, None)
        .on_key_event(move |event| {
            if !event.is_key_down() {
                return false;
            }
            match event.named() {
                Some(NamedKey::Enter) if ready => on_go.call(),
                Some(NamedKey::Enter) => {}
                Some(NamedKey::Escape) => on_cancel.call(),
                _ => return false,
            }
            true
        })
        // A field that lets go of the keyboard leaves it to the form.
        .focus_properties(FocusProperties::new().exit(keys))
        .focus_group(None)
        .focus_requester(keys)
        .focus_target();
    column().modifier(stands).children(move || {
        let (name, go) = (name.clone(), go.clone());
        let below = Padding::new(Dp::ZERO, Dp::ZERO, Dp::ZERO, Dp(14.0));
        let high = (Modifier::new().padding(below))
            .size_in(None, None, Some(Dp(32.0)), None)
            .wrap_content_height(Alignment::CenterStart, false);
        text(name)
            .modifier(heading(high, 2))
            .style(Ditto::types().headline)
            .color(Ditto::colors().on_surface);
        provide_context(LabelColumn::remember(Dp(96.0)), move || {
            column().item_spacing(Dp(8.0)).children_shared(rows);
        });
        let above = Padding::new(Dp::ZERO, Dp(18.0), Dp::ZERO, Dp::ZERO);
        row()
            .modifier(Modifier::new().fill_max_width().padding(above))
            .main_axis_alignment(MainAxisAlignment::End)
            .item_spacing(Dp(8.0))
            .children(move || {
                button(Ditto::words().cancel(), move || on_cancel.call());
                button(go.clone(), move || on_go.call())
                    .kind(ButtonKind::Main)
                    .enabled(ready);
            });
    });
}

#[compost]
fn search_line(
    recent_name: String,
    query: State<String>,
    typing: State<bool>,
    open_first: Callback,
    single: bool,
    search: Option<String>,
) {
    let below = Padding::new(Dp::ZERO, Dp::ZERO, Dp::ZERO, Dp(14.0));
    row()
        .modifier(Modifier::new().fill_max_width().padding(below).size_in(
            None,
            None,
            Some(Dp(32.0)),
            None,
        ))
        .item_spacing(Dp(12.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            text(recent_name.clone())
                .modifier(heading(Modifier::new().weight(1.0), 2))
                .style(Ditto::types().headline)
                .color(Ditto::colors().on_surface);
            if search.is_none() && query.with(String::is_empty) && !typing.get() {
                return;
            }
            let says = (search.clone()).unwrap_or_else(|| Ditto::words().search());
            let wide = if single {
                (Modifier::new().weight(1.0)).size_in(None, Some(Dp(240.0)), None, None)
            } else {
                Modifier::new().width(Dp(240.0))
            };
            search_field(query.get(), move |asked| query.set(asked), says)
                .modifier(wide.on_focus_changed(move |now: FocusState| {
                    typing.set_if_changed(now.has_focus());
                }))
                .on_enter(move || open_first.call());
        });
}

#[compost]
fn tiles(gap: Dp, content: RenderSlot) {
    flow_row()
        .item_spacing(gap)
        .line_spacing(gap)
        .children_shared(content);
}

#[compost]
fn presets_together(name: String, groups: Vec<PresetGroup>) {
    page_heading(name);
    flow_row()
        .item_spacing(Dp(28.0))
        .line_spacing(Dp(22.0))
        .children(move || {
            for group in &groups {
                let group = group.clone();
                key(group.name.clone(), || {
                    column().item_spacing(Dp(10.0)).children(move || {
                        if !group.name.is_empty() {
                            text(group.name.clone())
                                .modifier(heading(Modifier::new(), 2))
                                .style(Ditto::types().heading)
                                .color(Ditto::colors().primary);
                        }
                        preset_tiles(group.clone(), Dp(12.0));
                    });
                });
            }
        });
}

#[compost]
fn page_heading(name: String) {
    text(name)
        .modifier(heading(
            Modifier::new().padding(Padding::new(Dp::ZERO, Dp(32.0), Dp::ZERO, Dp(14.0))),
            2,
        ))
        .style(Ditto::types().headline)
        .color(Ditto::colors().on_surface);
}

#[compost]
fn preset_tiles(group: PresetGroup, apart: Dp) {
    let presets = group.presets;
    tiles(apart, move || {
        for (at, preset) in presets.iter().enumerate() {
            let opens = preset.on_open.clone();
            key((at, preset.name.clone()), || {
                let opens = move || opens.call(());
                if let Some(picture) = preset.picture.clone() {
                    picture_tile(preset.name.clone(), opens, move || picture.call(()))
                        .chosen(preset.chosen)
                        .tip(preset.about.clone())
                        .line(preset.line.clone());
                    return;
                }
                diagram_tile(preset.name.clone(), preset.drawing.clone(), opens)
                    .chosen(preset.chosen)
                    .tip(preset.about.clone())
                    .line(preset.line.clone());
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
                    if !about.is_empty() {
                        text(about.clone())
                            .style(Ditto::types().caption)
                            .color(ink.with_alpha(ink.a * 0.8))
                            .lines(3);
                    }
                });
            if !Ditto::touch() {
                inked_keycaps(action.keys.clone(), false).ink(ink);
            }
        });
}

/// What one that is not where it was has instead of opening.
#[compost]
fn ways_back(document: RecentDocument) {
    row().item_spacing(Dp(8.0)).children(move || {
        let (find, remove) = (document.on_find.clone(), document.on_remove.clone());
        button(Ditto::words().find_it(), move || {
            if let Some(find) = &find {
                find.call(());
            }
        });
        if let Some(remove) = remove {
            button(Ditto::words().remove(), move || remove.call(())).kind(ButtonKind::Text);
        }
    });
}

/// Its name, and `line` under it: where one that is missing was.
#[compost]
fn named(document: RecentDocument, line: String, modifier: Modifier) {
    column()
        .modifier(modifier)
        .item_spacing(Dp(2.0))
        .children(move || {
            let colors = Ditto::colors();
            let (ink, quiet, under) = if document.missing {
                let says = Ditto::words().missing(&document.path);
                (colors.on_surface_variant, colors.error, says)
            } else {
                (colors.on_surface, colors.on_surface_variant, line.clone())
            };
            text(document.name.clone())
                .style(heavy(Ditto::types().body))
                .color(ink);
            if !under.is_empty() {
                text(under).style(Ditto::types().caption).color(quiet);
            }
        });
}

/// The card one stands on, which presses where there is something to open.
fn opens(under: Modifier, document: &RecentDocument) -> Modifier {
    let (shape, ground) = (rounded(Dp(12.0)), Ditto::colors().card);
    if document.missing {
        return under.clip_shape(shape).background(ground);
    }
    let opens = document.on_open.clone();
    let look = Pressable::new(shape).ground(ground);
    pressable(under, look, move || opens.call(()))
}

/// Two to a row where four pictures would stand.
#[compost]
fn plain_document(document: RecentDocument) {
    let entries = document.entries();
    let menu = move || entries.call(());
    context_menu(menu, move || {
        let stands = Modifier::new()
            .width(Dp(484.0))
            .size_in(None, None, Some(Dp(52.0)), None);
        let shown = document.clone();
        row()
            .modifier(opens(stands, &document).padding_symmetric(Dp(14.0), Dp(8.0)))
            .item_spacing(Dp(14.0))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .children(move || {
                let colors = Ditto::colors();
                icon(shown.icon).tint(if shown.missing {
                    colors.on_surface_variant
                } else {
                    colors.primary
                });
                named(
                    shown.clone(),
                    shown.path.clone(),
                    Modifier::new().weight(1.0),
                );
                if shown.missing {
                    ways_back(shown.clone());
                }
            });
    });
}

#[compost]
fn recent_tile(document: RecentDocument) {
    tooltip(document.path.clone(), move || {
        let shown = document.clone();
        let entries = document.entries();
        let menu = move || entries.call(());
        context_menu(menu, move || {
            let document = shown.clone();
            column()
                .modifier(opens(Modifier::new().width(Dp(232.0)), &shown))
                .children(move || {
                    let shown = document.clone();
                    boxed()
                        .modifier(
                            Modifier::new()
                                .fill_max_width()
                                .height(Dp(130.0))
                                .background(Ditto::colors().surface_container),
                        )
                        .alignment(Alignment::Center)
                        .children(move || {
                            if shown.missing {
                                ways_back(shown.clone());
                            } else if let Some(picture) = &shown.picture {
                                picture.call(());
                            }
                        });
                    named(
                        document.clone(),
                        document.line.clone(),
                        Modifier::new().padding_symmetric(Dp(14.0), Dp(10.0)),
                    );
                });
        });
    });
}
