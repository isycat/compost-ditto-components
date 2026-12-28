//! Parts of a panel that fold.

use std::{cell::RefCell, rc::Rc};

use compost_ui::{keyboard_modifiers, provide_context, use_context};

use crate::{
    kit::*,
    panel::{fold_arrow, unfolding},
};

/// Which sections of a kind of panel are folded, by their names. A program keeps one for each kind of panel, and hands
/// it to the sections through [`with_folds`]; without one, each section only remembers while it shows.
#[derive(Clone)]
pub struct Folds {
    folded: State<Vec<String>>,
    shown: Rc<RefCell<Vec<String>>>,
}

impl PartialEq for Folds {
    fn eq(&self, other: &Self) -> bool {
        self.folded == other.folded
    }
}

impl Folds {
    /// Keeps them for as long as what calls this stands, `folded` to begin with.
    pub fn remember(folded: impl IntoIterator<Item = String>) -> Self {
        let folded = remember(|| folded.into_iter().collect::<Vec<_>>());
        let shown = remember(Rc::default).get();
        Self { folded, shown }
    }

    /// The names of those that are folded.
    pub fn folded(&self) -> Vec<String> {
        self.folded.get()
    }

    fn holds(&self, name: &str) -> bool {
        self.folded
            .with(|folded| folded.iter().any(|one| one == name))
    }

    fn fold(&self, name: &str, fold: bool) {
        self.folded.with_mut(|folded| {
            folded.retain(|one| one != name);
            if fold {
                folded.push(name.to_owned());
            }
        });
    }

    /// Every section that shows now.
    fn fold_all(&self, fold: bool) {
        for name in self.shown.borrow().iter() {
            self.fold(name, fold);
        }
    }
}

/// Gives `folds` to the sections in `content`.
pub fn with_folds<R>(folds: Folds, content: impl FnOnce() -> R) -> R {
    provide_context(Kept(Some(folds)), content)
}

#[derive(Clone, PartialEq)]
struct Kept(Option<Folds>);

/// A section among those shown, for as long as it is.
struct Shown(Folds, String);

impl Shown {
    fn new(folds: Folds, name: String) -> Self {
        folds.shown.borrow_mut().push(name.clone());
        Self(folds, name)
    }
}

impl Drop for Shown {
    fn drop(&mut self) {
        let mut shown = self.0.shown.borrow_mut();
        if let Some(at) = shown.iter().position(|one| *one == self.1) {
            shown.remove(at);
        }
    }
}

/// # section
///
/// A part of a docked panel, a dialog or a page that folds: no line and no band, only its name.
///
/// Pressing the heading folds it, with Alt all of them. Where panels float, each group is a
/// [`panel`](crate::panel()) of its own instead.
///
/// ## Parameters
///
/// - `name` — its name.
/// - `content` — what it holds.
/// - `modifier` — layout around it.
/// - `actions` — up to two small buttons at the right, a plus among them where the program can add to it.
/// - `summary` — says at the right what it holds while it is folded.
/// - `open` — whether it is open, for a program that keeps this itself, as where each thing chosen has folds of its own.
/// - `on_fold` — takes whether it shall be open, where the program keeps it.
/// - `lead` — stands before its name: the switch that turns on what it holds.
/// - `icon` — a picture before its name, for the few panels whose parts are told apart by one.
/// - `heading` — goes on its heading, for a program that hears a right press on it itself.
#[compost]
pub fn section(
    #[prop(into)] name: String,
    content: RenderSlot,
    modifier: Option<Modifier>,
    actions: Option<RenderSlot>,
    #[prop(into)] summary: Option<String>,
    open: Option<bool>,
    on_fold: Option<CallbackWith<bool>>,
    lead: Option<RenderSlot>,
    icon: Option<Symbol>,
    heading: Option<Modifier>,
) {
    foldable(name, move || content.render())
        .modifier(modifier.unwrap_or_default())
        .actions_shared(actions.unwrap_or_else(RenderSlot::empty))
        .summary_optional(summary)
        .symbol_optional(icon)
        .kept_optional(open)
        .on_fold_optional(on_fold)
        .lead_optional(lead)
        .heading_optional(heading);
}

/// # sub_section
///
/// A folding part within a [`section`], smaller than it, with an icon of its own: Dynamics in every brush panel.
///
/// ## Parameters
///
/// - `name` — its name.
/// - `icon` — its picture.
/// - `content` — what it holds.
/// - `modifier` — layout around it.
/// - `summary` — says at the right what it holds while it is folded.
#[compost]
pub fn sub_section(
    #[prop(into)] name: String,
    icon: Symbol,
    content: RenderSlot,
    modifier: Option<Modifier>,
    #[prop(into)] summary: Option<String>,
) {
    foldable(name, move || content.render())
        .modifier(modifier.unwrap_or_default())
        .symbol(icon)
        .sub(true)
        .summary_optional(summary);
}

#[compost]
fn foldable(
    name: String,
    content: RenderSlot,
    modifier: Option<Modifier>,
    actions: Option<RenderSlot>,
    summary: Option<String>,
    symbol: Option<Symbol>,
    kept: Option<bool>,
    on_fold: Option<CallbackWith<bool>>,
    lead: Option<RenderSlot>,
    heading: Option<Modifier>,
    sub: Option<bool>,
) {
    let own = Folds::remember([]);
    let folds = use_context::<Kept>()
        .and_then(|kept| kept.get().0)
        .unwrap_or(own);
    let counted = kept.is_none();
    remember_with_key((name.clone(), counted), || {
        counted.then(|| Shown::new(folds.clone(), name.clone()))
    });
    let open = kept.unwrap_or_else(|| !folds.holds(&name));
    let source = remember(InteractionState::new);
    let over = remember(InteractionState::new);
    let pointed = over.with(InteractionState::is_hovered);
    let focused = source.with(InteractionState::is_focused);
    let sub = sub.unwrap_or(false);
    // A sub-section's arrow stands before its name and always shows.
    let shows = sub || !open || pointed || focused || Ditto::touch();
    let arrow = animate_float_as_state(
        if shows { 1.0 } else { 0.0 },
        AnimationSpec::tween(Ditto::motion().fast()),
    )
    .value();
    let words = Ditto::words();
    let says = if open {
        words.fold_named(&name)
    } else {
        words.unfold(&name)
    };
    let summary = summary.unwrap_or_default();
    let heading = heading.unwrap_or_default();
    column()
        .modifier(modifier.unwrap_or_default().fill_max_width())
        .children(move || {
            let above = if sub { 0.0 } else { 8.0 };
            let least = Dp(if Ditto::touch() { 48.0 } else { 24.0 });
            let (folds, called) = (folds.clone(), name.clone());
            let look = Pressable::new(rounded(Dp(6.0))).source(source);
            let stands = Modifier::new()
                .fill_max_width()
                .padding(Padding::new(Dp::ZERO, Dp(above), Dp::ZERO, Dp::ZERO))
                .then(heading.clone())
                .hoverable(over, true)
                .size_in(None, None, Some(least), None);
            let pressed = pressable(stands, look, move || {
                if kept.is_some() {
                    if let Some(on_fold) = on_fold {
                        on_fold.call(!open);
                    }
                } else if keyboard_modifiers().alt_key() {
                    folds.fold_all(open);
                } else {
                    folds.fold(&called, open);
                }
            })
            .semantics(SemanticsArgs {
                state_description: Some(says.clone()),
                ..SemanticsArgs::default()
            });
            let (name, summary) = (name.clone(), summary.clone());
            row()
                .modifier(pressed)
                .item_spacing(Dp(6.0))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    let (colors, types) = (Ditto::colors(), Ditto::types());
                    let quiet = colors.on_surface_variant;
                    if sub {
                        fold_arrow(open);
                    }
                    if let Some(symbol) = symbol {
                        let size = if sub {
                            Dp(14.0)
                        } else {
                            Ditto::sizes().small_icon
                        };
                        let end = Dp(if sub { 0.0 } else { 8.0 });
                        let edges = Padding::new(Dp::ZERO, Dp::ZERO, end, Dp::ZERO);
                        icon(symbol)
                            .modifier(Modifier::new().padding(edges))
                            .size(size)
                            .tint(quiet);
                    }
                    if let Some(lead) = lead {
                        lead.render();
                    }
                    let (style, color) = if sub {
                        (types.caption, quiet)
                    } else {
                        (types.heading, colors.on_surface)
                    };
                    text(name.clone())
                        .modifier(Modifier::new().weight(1.0))
                        .style(style)
                        .color(color);
                    if !open && !summary.is_empty() {
                        text(summary.clone()).style(types.caption).color(quiet);
                    }
                    if let Some(actions) = actions {
                        actions.render();
                    }
                    // Always in its place, seen or not, so that the buttons before it stay where they are.
                    if !sub {
                        icon(if open {
                            DittoIcons::KEYBOARD_ARROW_UP
                        } else {
                            DittoIcons::KEYBOARD_ARROW_DOWN
                        })
                        .modifier(Modifier::new().alpha(arrow))
                        .size(Dp(14.0))
                        .tint(quiet);
                    }
                });
            unfolding(open, move || {
                let gap = Ditto::sizes().gap;
                column()
                    .modifier(Modifier::new().fill_max_width().padding(Padding::new(
                        Dp::ZERO,
                        Dp(gap.0),
                        Dp::ZERO,
                        Dp::ZERO,
                    )))
                    .item_spacing(gap)
                    .children_shared(content);
            });
        });
}
