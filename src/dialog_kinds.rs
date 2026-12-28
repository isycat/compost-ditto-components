//! The kinds at the left of an Export dialog.

use crate::{kit::*, press::choosable, scroll_column, theme::SEMI_BOLD};

/// One of [`dialog_kinds`]: what can be exported.
#[derive(Clone, Debug, PartialEq)]
pub struct DialogKind<T> {
    /// What it stands for.
    pub value: T,
    /// Its name.
    pub name: String,
    /// Its picture.
    pub icon: Symbol,
    /// A few quiet words about it.
    pub about: String,
    /// The heading it stands under.
    pub group: String,
    /// Whether it can be chosen.
    pub enabled: bool,
}

impl<T> DialogKind<T> {
    /// `value`, by its `name` and `icon`.
    pub fn new(value: T, name: impl Into<String>, icon: Symbol) -> Self {
        Self {
            value,
            name: name.into(),
            icon,
            about: String::new(),
            group: String::new(),
            enabled: true,
        }
    }

    /// A few quiet words about it.
    pub fn about(mut self, about: impl Into<String>) -> Self {
        self.about = about.into();
        self
    }

    /// The heading it stands under.
    pub fn group(mut self, group: impl Into<String>) -> Self {
        self.group = group.into();
        self
    }

    /// Whether it can be chosen.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

/// How wide the list of a [`list_dialog_frame`](crate::list_dialog_frame()) is that holds [`dialog_kinds`].
pub const DIALOG_KINDS_WIDTH: Dp = Dp(228.0);

/// # dialog_kinds
///
/// The kinds at the left of an Export dialog, one under another with the chosen one lit: the list of a
/// [`list_dialog_frame`](crate::list_dialog_frame()) [`DIALOG_KINDS_WIDTH`] wide. What is chosen changes the settings at
/// its right at once. Up and Down move the choice.
///
/// ## Parameters
///
/// - `kinds` — what can be exported.
/// - `chosen` — the one that stands.
/// - `on_choose` — takes the one chosen.
/// - `modifier` — layout around them.
#[compost]
pub fn dialog_kinds<T: Clone + PartialEq + 'static>(
    kinds: Vec<DialogKind<T>>,
    chosen: T,
    on_choose: CallbackWith<T>,
    modifier: Option<Modifier>,
) {
    let (all, now) = (kinds.clone(), chosen.clone());
    let keyed = modifier
        .unwrap_or_default()
        .fill_max_size()
        .on_key_event(move |event| {
            let down = match event.named() {
                Some(NamedKey::ArrowDown) => true,
                Some(NamedKey::ArrowUp) => false,
                _ => return false,
            };
            if event.is_key_down() {
                let at = all.iter().position(|kind| kind.value == now);
                let next = if down {
                    let from = at.map_or(0, |at| at + 1);
                    all[from..].iter().find(|kind| kind.enabled)
                } else {
                    let to = at.unwrap_or(0);
                    all[..to].iter().rev().find(|kind| kind.enabled)
                };
                if let Some(next) = next {
                    on_choose.call(next.value.clone());
                }
            }
            true
        });
    scroll_column(move || {
        let (kinds, chosen) = (kinds.clone(), chosen.clone());
        let grouped = kinds.first().is_some_and(|kind| !kind.group.is_empty());
        let top = Dp(if grouped { 0.0 } else { 8.0 });
        let stands = Modifier::new().fill_max_width().semantics(SemanticsArgs {
            role: Some(Role::RadioGroup),
            ..SemanticsArgs::default()
        });
        column()
            .modifier(stands.padding(Padding::new(Dp(14.0), top, Dp(8.0), Dp(8.0))))
            .item_spacing(Dp(1.0))
            .children(move || {
                for (at, kind) in kinds.iter().enumerate() {
                    let same = at > 0 && kinds[at - 1].group == kind.group;
                    if !kind.group.is_empty() && !same {
                        let top = Dp(if at == 0 { 14.0 } else { 8.0 });
                        let edges = Padding::new(Dp(8.0), top, Dp::ZERO, Dp(5.0));
                        text(kind.group.clone())
                            .modifier(Modifier::new().padding(edges))
                            .style(TextStyle {
                                font_weight: SEMI_BOLD,
                                ..Ditto::types().caption
                            })
                            .color(Ditto::colors().on_surface_variant);
                    }
                    key(at, || {
                        let value = kind.value.clone();
                        kind_row(
                            kind.name.clone(),
                            kind.about.clone(),
                            kind.icon,
                            kind.value == chosen,
                            kind.enabled,
                            move || on_choose.call(value.clone()),
                        );
                    });
                }
            });
    })
    .modifier(keyed);
}

#[compost]
fn kind_row(
    name: String,
    about: String,
    symbol: Symbol,
    on: bool,
    enabled: bool,
    on_choose: Callback,
) {
    let colors = Ditto::colors();
    let (ground, ink) = if on {
        (colors.secondary_container, colors.on_secondary_container)
    } else {
        (Color::TRANSPARENT, colors.on_surface)
    };
    let look = Pressable::new(rounded(Dp(12.0)))
        .enabled(enabled)
        .ground(ground);
    let least = Dp(if Ditto::touch() { 56.0 } else { 44.0 });
    row()
        .modifier(
            choosable(Modifier::new().fill_max_width(), look, on, on_choose)
                .size_in(None, None, Some(least), None)
                .padding_symmetric(Dp(10.0), Dp::ZERO),
        )
        .item_spacing(Dp(12.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            icon(symbol)
                .size(Dp(if Ditto::touch() { 24.0 } else { 18.0 }))
                .tint(ink);
            let (name, about) = (name.clone(), about.clone());
            column()
                .modifier(Modifier::new().weight(1.0))
                .children(move || {
                    let types = Ditto::types();
                    text(name.clone())
                        .style(TextStyle {
                            font_weight: SEMI_BOLD,
                            ..types.body
                        })
                        .color(ink);
                    if !about.is_empty() {
                        text(about.clone())
                            .style(types.caption)
                            .color(Ditto::colors().on_surface_variant);
                    }
                });
        });
}
