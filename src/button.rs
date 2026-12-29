//! Buttons, and rows of them.

use compost_ui::{
    AxisConstraint, ComputedData, Constraint, LayoutPolicy, LayoutResult, MeasurementError, Px,
    PxPosition,
    layout::{MeasureScope, layout},
};

use crate::{
    Along, DittoSizes, Handler, MenuEntry, icon_button, keycaps, kit::*, loading_mark, menu,
    press::switchable, theme::SEMI_BOLD, tooltip,
};

/// How a button stands out. A place has one [`Main`](Self::Main).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ButtonKind {
    /// The one main action: the light pill.
    Main,
    /// What a button is unless said otherwise.
    #[default]
    Plain,
    /// Where a filled button would be noise.
    Text,
    /// Deletes: red, and at the right end of its row.
    Delete,
    /// The likely answer of a question over a view ([`prompt`](crate::prompt)) where that deletes: the pill, filled red.
    MainDelete,
    /// Cannot be undone at all, or what a dialog asked about deletes ([`answer_row`]): red and outlined.
    Danger,
    /// Runs or plays: green, in every app.
    Run,
}

impl ButtonKind {
    const fn filled(self) -> bool {
        matches!(self, Self::Main | Self::MainDelete)
    }

    const fn deletes(self) -> bool {
        matches!(self, Self::Delete | Self::MainDelete | Self::Danger)
    }

    fn ground(self) -> Color {
        match self {
            Self::Main => Ditto::colors().primary,
            Self::MainDelete => Ditto::colors().error,
            Self::Run => Ditto::colors().success.with_alpha(0.18),
            Self::Text | Self::Danger => Color::TRANSPARENT,
            Self::Plain | Self::Delete => Ditto::raised(),
        }
    }

    fn ink(self) -> Color {
        let colors = Ditto::colors();
        match self {
            Self::Main => colors.on_primary,
            Self::MainDelete => {
                if colors.error.luminance() > 0.3 {
                    Color::from_srgba8(0x2A, 0x00, 0x06, 0xFF)
                } else {
                    Color::WHITE
                }
            }
            Self::Run => colors.success,
            Self::Text => colors.primary,
            Self::Delete | Self::Danger => colors.error,
            Self::Plain => Ditto::ink(),
        }
    }
}

/// # sample_button
///
/// One of a grid of things to make of what is chosen, as what a line is for: its sample and words at the left, and the
/// letter that does the same quietly at the right.
///
/// ## Parameters
///
/// - `words` — what it makes.
/// - `on_click` — makes it.
/// - `sample` — how it looks.
/// - `modifier` — layout around it.
/// - `keys` — the letter that does the same.
/// - `on` — it is that already.
/// - `enabled` — whether it can be pressed now.
/// - `tip` — says more.
#[compost]
pub fn sample_button(
    #[prop(into)] words: String,
    on_click: Callback,
    sample: RenderSlot,
    modifier: Option<Modifier>,
    #[prop(into)] keys: Option<String>,
    on: Option<bool>,
    enabled: Option<bool>,
    #[prop(into)] tip: Option<String>,
) {
    let on = on.unwrap_or(false);
    let look = Pressable::new(rounded(Dp(8.0)))
        .enabled(enabled.unwrap_or(true))
        .ground(if on {
            Ditto::colors().primary_container
        } else {
            Ditto::raised()
        });
    tooltip(tip.unwrap_or_default(), move || {
        let stands = Modifier::new()
            .fill_max_width()
            .height(Ditto::sizes().button);
        let (words, keys) = (words.clone(), keys.clone().unwrap_or_default());
        row()
            .modifier(
                switchable(stands, look.clone(), on, move |_| on_click.call())
                    .padding_symmetric(Dp(8.0), Dp::ZERO),
            )
            .item_spacing(Dp(6.0))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .children(move || {
                let lit = on.then(|| Ditto::colors().on_primary_container);
                sample.render();
                text(words.clone())
                    .modifier(Modifier::new().weight(1.0))
                    .color(lit.unwrap_or_else(Ditto::ink));
                if !keys.is_empty() && !Ditto::touch() {
                    text(keys.clone())
                        .style(Ditto::types().small)
                        .color(lit.unwrap_or_else(Ditto::quiet_ink));
                }
            });
    })
    .modifier(modifier.unwrap_or_default());
}

/// How a part comes to rest: on a spring that goes a little past.
pub(crate) fn settle() -> AnimationSpec {
    if Ditto::motion().reduced {
        AnimationSpec::Snap
    } else {
        AnimationSpec::spring(0.6, AnimationSpec::STIFFNESS_MEDIUM_LOW)
    }
}

/// # button
///
/// Something that happens when pressed, named by its verb and as wide as its words.
///
/// While its work runs it keeps its width and turns the loading mark; pressing it then asks to stop. Where the icon alone
/// wouldn't tell, it takes a picture in its place, and it shows the keys that press it where they are what is worked with.
///
/// ## Parameters
///
/// - `words` — its verb.
/// - `on_click` — what it does.
/// - `modifier` — layout around it.
/// - `kind` — how it stands out.
/// - `icon` — a picture before its words.
/// - `enabled` — whether it can be pressed now.
/// - `busy` — its work runs.
/// - `tip` — says why, where it cannot be pressed.
/// - `keys` — what presses it from the keys.
/// - `picture` — stands in the icon's place, as a sample of the line it makes.
#[compost]
pub fn button(
    #[prop(into)] words: String,
    on_click: Callback,
    modifier: Option<Modifier>,
    kind: Option<ButtonKind>,
    icon: Option<Symbol>,
    enabled: Option<bool>,
    busy: Option<bool>,
    #[prop(into)] tip: Option<String>,
    keys: Option<Vec<String>>,
    picture: Option<RenderSlot>,
) {
    sized_button(
        Label {
            words,
            icon,
            kind: kind.unwrap_or_default(),
            busy: busy.unwrap_or(false),
            large: false,
            height: None,
        },
        on_click,
        modifier.unwrap_or_default(),
        enabled.unwrap_or(true),
        tip.unwrap_or_default(),
    )
    .keys_optional(keys)
    .picture_optional(picture);
}

/// # page_button
///
/// A page's main action where there is one way of it: 40 high, and at the page's bottom right. With several ways it
/// is a [`split_button`].
///
/// ## Parameters
///
/// - `words` — its verb.
/// - `on_click` — what it does.
/// - `modifier` — layout around it.
/// - `icon` — a picture before its words.
/// - `enabled` — whether it can be pressed now.
/// - `busy` — its work runs.
/// - `tip` — says why, where it cannot be pressed.
#[compost]
pub fn page_button(
    #[prop(into)] words: String,
    on_click: Callback,
    modifier: Option<Modifier>,
    icon: Option<Symbol>,
    enabled: Option<bool>,
    busy: Option<bool>,
    #[prop(into)] tip: Option<String>,
) {
    sized_button(
        Label {
            words,
            icon,
            kind: ButtonKind::Main,
            busy: busy.unwrap_or(false),
            large: true,
            height: None,
        },
        on_click,
        modifier.unwrap_or_default(),
        enabled.unwrap_or(true),
        tip.unwrap_or_default(),
    );
}

#[derive(Clone, PartialEq)]
pub(crate) struct Label {
    pub(crate) words: String,
    pub(crate) icon: Option<Symbol>,
    pub(crate) kind: ButtonKind,
    pub(crate) busy: bool,
    pub(crate) large: bool,
    /// How high it is where that is not the place's own height.
    pub(crate) height: Option<Dp>,
}

/// What puts a page of settings back, at its end: its icon begins where the page's column does, and it is `tall` where the
/// page is all there is.
#[compost]
pub(crate) fn restore_button(on_click: Callback, tall: bool, modifier: Option<Modifier>) {
    let height = if tall {
        Dp(48.0)
    } else {
        Ditto::sizes().button
    };
    let label = Label {
        words: Ditto::words().reset_page(),
        kind: ButtonKind::Text,
        icon: Some(DittoIcons::UNDO),
        busy: false,
        large: false,
        height: Some(height),
    };
    let left = Dp(-Ditto::sizes().button_padding.0);
    let stands = modifier.unwrap_or_default().offset(left, Dp::ZERO);
    sized_button(label, on_click, stands, true, String::new());
}

#[compost]
fn sized_button(
    label: Label,
    on_click: Callback,
    modifier: Modifier,
    enabled: bool,
    tip: String,
    keys: Option<Vec<String>>,
    picture: Option<RenderSlot>,
) {
    tooltip(tip, move || {
        button_face(label.clone(), move |face: Face| {
            let look = Pressable::new(face.shape)
                .enabled(enabled)
                .source(face.source)
                .ground(face.ground);
            pressable(face.under, look, on_click)
        })
        .keys_optional(keys.clone())
        .picture_optional(picture);
    })
    .modifier(modifier);
}

/// What makes a button of what is drawn as one: the shape it has now, what it is to tell of its presses, and its ground.
pub(crate) struct Face {
    pub(crate) under: Modifier,
    pub(crate) shape: Shape,
    pub(crate) source: State<InteractionState>,
    pub(crate) ground: Color,
}

/// A button as it is drawn, `press` making it one.
#[compost]
pub(crate) fn button_face(
    label: Label,
    press: CallbackWith<Face, Modifier>,
    keys: Option<Vec<String>>,
    picture: Option<RenderSlot>,
) {
    let keys = keys.unwrap_or_default();
    let source = remember(InteractionState::new);
    let kind = label.kind;
    let large = label.large;
    let height = label.height.unwrap_or(if large {
        Dp(40.0)
    } else {
        Ditto::sizes().button
    });
    // The pill squares its corners while pressed, on the spring.
    let round = kind.filled() && !source.with(InteractionState::is_pressed);
    let radius = if round { height / 2.0 } else { Dp(8.0) };
    let shape = rounded(animate_dp_as_state(radius, settle()).value());
    let line = if kind == ButtonKind::Danger {
        Ditto::colors().error
    } else {
        Color::TRANSPARENT
    };
    let side = if large {
        Dp(16.0)
    } else {
        Ditto::sizes().button_padding
    };
    let pressed = press.call(Face {
        under: Modifier::new().height(height),
        shape,
        source,
        ground: kind.ground(),
    });
    boxed()
        .modifier(
            pressed
                .inside_line(Dp(1.0), line, shape)
                .padding_symmetric(side, Dp::ZERO),
        )
        .alignment(Alignment::Center)
        .children(move || {
            if keys.is_empty() && picture.is_none() {
                button_label(label.clone());
                return;
            }
            let (mut label, keys) = (label.clone(), keys.clone());
            if picture.is_some() {
                label.icon = None;
            }
            row()
                .item_spacing(Dp(6.0))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    if let Some(picture) = picture {
                        picture.render();
                    }
                    button_label(label.clone());
                    if !keys.is_empty() && !Ditto::touch() {
                        keycaps(keys.clone());
                    }
                });
        });
}

#[compost]
fn button_label(label: Label) {
    let Label {
        words,
        icon: symbol,
        kind,
        busy,
        large,
        ..
    } = label;
    let ink = kind.ink();
    let mut style = if large {
        Ditto::types().large_label
    } else {
        Ditto::control_label()
    };
    if kind.filled() || kind == ButtonKind::Run {
        style.font_weight = SEMI_BOLD;
    }
    let picture = if large {
        Dp(20.0)
    } else {
        Ditto::sizes().small_icon
    };
    row()
        .item_spacing(Dp(if large { 8.0 } else { 6.0 }))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            if let Some(symbol) = symbol {
                if busy {
                    loading_mark().size(picture).color(ink).at_once(true);
                } else {
                    icon(symbol).size(picture).tint(ink);
                }
            }
            let words = words.clone();
            boxed().alignment(Alignment::Center).children(move || {
                let hidden = busy && symbol.is_none();
                text(words.clone()).style(style).color(if hidden {
                    Color::TRANSPARENT
                } else {
                    ink
                });
                if hidden {
                    loading_mark().size(picture).color(ink).at_once(true);
                }
            });
        });
}

/// # split_button
///
/// A main action with other ways of the same thing behind its arrow.
///
/// The left half does what it says; the program makes the way last chosen in `ways` the left half's from then on.
///
/// ## Parameters
///
/// - `words` — the verb of the left half.
/// - `on_click` — what the left half does.
/// - `ways` — the other ways, asked for as they are shown.
/// - `modifier` — layout around it.
/// - `icon` — a picture before its words.
/// - `large` — a page's main action, at its bottom right; otherwise it is the small one, for panels.
/// - `enabled` — whether it can be pressed now.
/// - `busy` — its work runs.
#[compost]
pub fn split_button(
    #[prop(into)] words: String,
    on_click: Callback,
    ways: CallbackWith<(), Vec<MenuEntry>>,
    modifier: Option<Modifier>,
    icon: Option<Symbol>,
    large: Option<bool>,
    enabled: Option<bool>,
    busy: Option<bool>,
) {
    let open = remember(|| false);
    let main = remember(InteractionState::new);
    let more = remember(InteractionState::new);
    let large = large.unwrap_or(false);
    let enabled = enabled.unwrap_or(true);
    let height = if large {
        Dp(40.0)
    } else {
        Ditto::sizes().button
    };
    let kind = ButtonKind::Main;
    let label = Label {
        words: words.clone(),
        icon,
        kind,
        busy: busy.unwrap_or(false),
        large,
        height: None,
    };
    let opens = modifier.unwrap_or_default().on_key_event(move |event| {
        let opens = event.is_key_down() && event.is(NamedKey::ArrowDown) && event.is_alt_pressed();
        if opens {
            open.set(true);
        }
        opens
    });
    row()
        .modifier(opens)
        .item_spacing(Dp(2.0))
        .children(move || {
            let outer = Dp(height.0 / 2.0);
            let inner = |source: State<InteractionState>| {
                if source.with(|now| !now.is_hovered() && !now.is_pressed()) {
                    Dp(4.0)
                } else if large {
                    Dp(12.0)
                } else {
                    Dp(8.0)
                }
            };
            let near = animate_dp_as_state(inner(main), settle()).value();
            let label = label.clone();
            boxed()
                .modifier(
                    pressable(
                        Modifier::new().height(height),
                        Pressable::new(corners([outer, near, near, outer]))
                            .enabled(enabled)
                            .source(main)
                            .ground(kind.ground()),
                        on_click,
                    )
                    .padding(if large {
                        Padding::new(Dp(16.0), Dp::ZERO, Dp(12.0), Dp::ZERO)
                    } else {
                        Padding::new(Dp(12.0), Dp::ZERO, Dp(10.0), Dp::ZERO)
                    }),
                )
                .alignment(Alignment::Center)
                .children(move || {
                    button_label(label.clone());
                });
            let opened = open.get();
            let far =
                animate_dp_as_state(if opened { outer } else { inner(more) }, settle()).value();
            let words = words.clone();
            boxed().children(move || {
                let words = words.clone();
                boxed()
                    .modifier(pressable(
                        {
                            let arrow = Modifier::new().size(Dp(48.0), height);
                            if enabled {
                                menu_trigger(arrow, opened)
                            } else {
                                arrow
                            }
                        },
                        Pressable::new(corners([far, outer, outer, far]))
                            .enabled(enabled)
                            .source(more)
                            .ground(kind.ground()),
                        move || open.set(!open.get()),
                    ))
                    .alignment(Alignment::Center)
                    .children(move || {
                        // Closed, the arrow sits a little toward the main half, as the outer corners leave more room at
                        // the right.
                        let (symbol, aside) = if opened {
                            (DittoIcons::KEYBOARD_ARROW_UP, 0.0)
                        } else {
                            (DittoIcons::KEYBOARD_ARROW_DOWN, -1.0)
                        };
                        crate::icon(symbol)
                            .label(Ditto::words().more_ways(&words))
                            .modifier(Modifier::new().offset(Dp(aside), Dp::ZERO))
                            .size(Dp(22.0))
                            .tint(kind.ink());
                    });
                if opened {
                    menu(move || open.set(false), move || ways.call(())).along(Along::End);
                }
            });
        });
}

/// What can be done to the thing a panel shows, by its name.
#[derive(Clone, PartialEq)]
pub struct Action {
    /// Its verb.
    pub name: String,
    /// Its picture.
    pub icon: Symbol,
    /// How it stands out.
    pub kind: ButtonKind,
    /// Whether it can be done now.
    pub enabled: bool,
    /// Its shortcut.
    pub keys: Vec<String>,
    /// What it does.
    pub on_click: Handler,
}

impl Action {
    /// `name`, under `icon`, doing `on_click`.
    pub fn new(name: impl Into<String>, icon: Symbol, on_click: impl Fn() + 'static) -> Self {
        Self {
            name: name.into(),
            icon,
            kind: ButtonKind::Plain,
            enabled: true,
            keys: Vec::new(),
            on_click: Handler::new(move |()| on_click()),
        }
    }

    /// How it stands out.
    pub fn kind(mut self, kind: ButtonKind) -> Self {
        self.kind = kind;
        self
    }

    /// Whether it can be done now.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Its shortcut.
    pub fn keys(mut self, keys: &[&str]) -> Self {
        self.keys = keys.iter().map(|&key| key.to_owned()).collect();
        self
    }
}

/// # action_row
///
/// A row of actions on one line and never two: where their names do not all fit, every one of them becomes its icon,
/// its name the tooltip. All start at the left; what deletes stands alone at the right end.
///
/// ## Parameters
///
/// - `actions` — what can be done.
/// - `modifier` — layout around it.
#[compost]
pub fn action_row(actions: Vec<Action>, modifier: Option<Modifier>) {
    let last_deletes = actions.len() > 1 && actions.last().is_some_and(|last| last.kind.deletes());
    layout(ActionLine { last_deletes })
        .modifier(modifier.unwrap_or_default())
        .child(move || {
            for action in &actions {
                let does = action.on_click.clone();
                button(action.name.clone(), move || does.call(()))
                    .kind(action.kind)
                    .icon(action.icon)
                    .enabled(action.enabled);
            }
            for action in &actions {
                let does = action.on_click.clone();
                let drawn = icon_button(action.icon, action.name.clone(), move || does.call(()))
                    .keys(action.keys.clone())
                    .enabled(action.enabled);
                if action.kind.deletes() {
                    drawn.tint(Ditto::colors().error);
                }
            }
        });
}

/// Each action twice, by name and then by icon: only the ones that fit are placed, and what is not placed is neither
/// drawn nor pressed nor read.
#[derive(Clone, PartialEq)]
struct ActionLine {
    last_deletes: bool,
}

impl LayoutPolicy for ActionLine {
    fn measure(&self, scope: &mut MeasureScope<'_>) -> Result<LayoutResult, MeasurementError> {
        let parent = scope.parent_constraint();
        let most = parent.width().max;
        let each = Constraint::new(
            AxisConstraint::NONE,
            AxisConstraint::new(Px::ZERO, parent.height().max),
        );
        let gap = Dp(6.0).to_px();
        let children = scope.children();
        let (named, bare) = children.split_at(children.len() / 2);
        let mut sizes = Vec::with_capacity(named.len());
        for child in named {
            sizes.push(child.measure(scope, &each)?.size());
        }
        let needed = |sizes: &[ComputedData]| {
            sizes.iter().map(|size| size.width.0).sum::<i32>()
                + gap.0 * (sizes.len() as i32 - 1).max(0)
        };
        let mut placed = named;
        if most.is_some_and(|most| needed(&sizes) > most.0) {
            placed = bare;
            sizes.clear();
            for child in bare {
                sizes.push(child.measure(scope, &each)?.size());
            }
        }
        let width = most.map_or_else(|| needed(&sizes), |most| most.0);
        let height = sizes.iter().map(|size| size.height.0).max().unwrap_or(0);
        let mut result = LayoutResult::new(ComputedData {
            width: Px(width),
            height: Px(height),
        });
        let mut x = 0;
        for (at, (child, size)) in placed.iter().zip(&sizes).enumerate() {
            let left = if self.last_deletes && at + 1 == sizes.len() {
                width - size.width.0
            } else {
                x
            };
            let top = (height - size.height.0) / 2;
            result.place_child(*child, PxPosition::new(Px(left), Px(top)));
            x += size.width.0 + gap.0;
        }
        Ok(result)
    }
}

/// # answer_row
///
/// The foot of what ends in an answer: whatever is offered aside at the left, then Cancel and the main button at the
/// right, never joined.
///
/// ## Parameters
///
/// - `main` — the main button's verb.
/// - `on_main` — what it does.
/// - `modifier` — layout around it.
/// - `on_cancel` — what Cancel does; without it there is none.
/// - `cancel` — what Cancel says.
/// - `enabled` — whether the main button can be pressed now.
/// - `busy` — its work runs.
/// - `gap` — between the buttons.
/// - `icon` — a picture before the main button's words.
/// - `deletes` — what it answers yes to deletes something: the main button is outlined in red, and no pill.
/// - `aside` — what is offered at the left.
#[compost]
pub fn answer_row(
    #[prop(into)] main: String,
    on_main: Callback,
    modifier: Option<Modifier>,
    on_cancel: Option<Callback>,
    #[prop(into)] cancel: Option<String>,
    enabled: Option<bool>,
    busy: Option<bool>,
    gap: Option<Dp>,
    icon: Option<Symbol>,
    deletes: Option<bool>,
    aside: Option<RenderSlot>,
) {
    let gap = gap.unwrap_or(Dp(if Ditto::sizes() == DittoSizes::STANDARD {
        8.0
    } else {
        12.0
    }));
    row()
        .modifier(modifier.unwrap_or_default().fill_max_width())
        .item_spacing(gap)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            row()
                .modifier(Modifier::new().weight(1.0))
                .item_spacing(gap)
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children_shared(aside.unwrap_or_else(RenderSlot::empty));
            if let Some(on_cancel) = on_cancel {
                let says = cancel.clone().unwrap_or_else(|| Ditto::words().cancel());
                button(says, move || on_cancel.call());
            }
            let kind = if deletes.unwrap_or(false) {
                ButtonKind::Danger
            } else {
                ButtonKind::Main
            };
            button(main.clone(), move || on_main.call())
                .kind(kind)
                .icon_optional(icon)
                .enabled(enabled.unwrap_or(true))
                .busy(busy.unwrap_or(false));
        });
}
