//! Fields for places on disk and for other things.

use compost_components::md3::{
    self,
    text::{TextLayoutResult, TextOverflow},
};
use compost_foundation::modifier::ClickableArgs;
use compost_ui::{PointerEventPass, modifier::CursorModifierExt as _, winit::window::CursorIcon};

use crate::{
    Along, MenuEntry, Side, Suggestion, context_menu,
    field::with_reason,
    floating_content,
    frame::{Ring, field_button, field_frame},
    kit::*,
    layers::layer,
    place::Beside,
    scroll_column, suggestion_popup, tooltip,
    typed::{Chosen, Typing, remember_suggestions, typed_text},
};

/// # path_field
///
/// A file or a directory: typed, browsed for, or dropped. At rest its middle is cut where it is too long, so its drive
/// and its name both stay.
///
/// ## Parameters
///
/// - `path` — the path.
/// - `on_set` — takes what is typed once it is kept.
/// - `on_browse` — looks for it.
/// - `name` — what it is called, for who cannot see its label.
/// - `modifier` — layout around it.
/// - `icon` — its picture, a directory's unless said otherwise.
/// - `placeholder` — what stands in it while it is empty.
/// - `missing` — says it is not there any more: the path stays, and the reason shows.
/// - `wanted` — lights it while a file it could take is carried over the window.
/// - `enabled` — whether it can be changed.
/// - `suggest` — gives what exists that starts as typed.
/// - `menu` — what a right press on it offers.
#[compost]
pub fn path_field(
    #[prop(into)] path: String,
    on_set: CallbackWith<String>,
    on_browse: Callback,
    #[prop(into)] name: String,
    modifier: Option<Modifier>,
    icon: Option<Symbol>,
    #[prop(into)] placeholder: Option<String>,
    #[prop(into)] missing: Option<String>,
    wanted: Option<bool>,
    enabled: Option<bool>,
    suggest: Option<CallbackWith<String, Vec<Suggestion>>>,
    menu: Option<CallbackWith<(), Vec<MenuEntry>>>,
) {
    let typing = Typing::remember();
    let source = remember(InteractionState::new);
    // One taken is typed on from, so what lies in it is offered next.
    let offered = remember_suggestions(typing, suggest, false, move |taken| {
        typing.replace(&taken.text);
    });
    let symbol = icon.unwrap_or(DittoIcons::FOLDER);
    let placeholder = placeholder.unwrap_or_default();
    let enabled = enabled.unwrap_or(true);
    let cut = remember(|| false);
    let resting = !typing.focused() && !path.is_empty();
    let tip = if resting && cut.get() {
        path.clone()
    } else {
        String::new()
    };
    let ring = Ring::of(
        missing.is_some(),
        typing.focused() || wanted.unwrap_or(false),
        source.with(InteractionState::is_hovered),
    );
    let field = move || {
        let (path, name, placeholder) = (path.clone(), name.clone(), placeholder.clone());
        field_frame(ring, move || {
            let (path, name, placeholder) = (path.clone(), name.clone(), placeholder.clone());
            boxed()
                .modifier(Modifier::new().weight(1.0))
                .children(move || {
                    typed_text(typing, path.clone(), name.clone(), move |typed: String| {
                        on_set.call(typed.trim().trim_matches('"').to_owned());
                    })
                    .modifier(Modifier::new().fill_max_width().alpha(if resting {
                        0.0
                    } else {
                        1.0
                    }))
                    .placeholder(placeholder.clone())
                    .enabled(enabled)
                    .source(source)
                    .on_key(move |event: KeyEvent| offered.keyed(&event))
                    .leaves(true)
                    .chosen(Chosen::NameWithoutEnding);
                    if resting {
                        md3::text::text(path.clone())
                            .style(Ditto::field_text())
                            .color(Ditto::ink())
                            .single_line(true)
                            .overflow(TextOverflow::MiddleEllipsis)
                            .on_text_layout(move |laid: TextLayoutResult| {
                                cut.set_if_changed(laid.has_visual_overflow);
                            });
                    }
                });
        })
        .modifier(Modifier::new().fill_max_width())
        .enabled(enabled)
        .end(Dp(4.0))
        .lead(move || {
            crate::icon(symbol)
                .size(Ditto::field_icon())
                .tint(Ditto::colors().on_surface_variant);
        })
        .trail(move || {
            field_button(DittoIcons::FOLDER_OPEN, Ditto::words().browse(), on_browse)
                .size(Dp(16.0));
        });
    };
    context_menu(
        move || menu.map_or_else(Vec::new, |menu| menu.call(())),
        move || {
            let (tip, field) = (tip.clone(), field.clone());
            with_reason(move || {
                tooltip(tip.clone(), field.clone());
                suggestion_popup(offered);
            })
            .reason_optional(missing.clone());
        },
    )
    .modifier(modifier.unwrap_or_default());
}

/// Something a [`reference_field`] points at.
#[derive(Clone, Debug, PartialEq)]
pub struct Reference {
    /// Its name.
    pub name: String,
    /// Its picture.
    pub icon: Option<Symbol>,
    /// Why it is there no more: its old name then shows as an error.
    pub gone: Option<String>,
}

impl Reference {
    /// The thing called `name`.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            icon: None,
            gone: None,
        }
    }

    /// Its picture.
    pub fn icon(mut self, icon: Symbol) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Why it is there no more.
    pub fn gone(mut self, why: impl Into<String>) -> Self {
        self.gone = Some(why.into());
        self
    }
}

/// # reference_field
///
/// Points at other things: edges, a layer, a sound.
///
/// A press starts picking, and the ring stays while things are pressed in the view; Escape or another press ends it.
/// More than one reads as a count, and its arrow then lists them, each with a cross.
///
/// ## Parameters
///
/// - `things` — what it points at.
/// - `picking` — whether presses in the view pick for it.
/// - `on_picking` — starts and ends that.
/// - `on_remove` — takes one out.
/// - `name` — what it is called, for who cannot see its label.
/// - `prompt` — what to do while nothing is picked: Pick faces.
/// - `modifier` — layout around it.
/// - `counted` — reads how many there are: 2 edges.
/// - `enabled` — whether it can be changed.
/// - `on_go_to` — goes to one of those listed.
/// - `on_point` — hears that the pointer is on the field, to light what it holds until it is told otherwise.
#[compost]
pub fn reference_field(
    things: Vec<Reference>,
    picking: bool,
    on_picking: CallbackWith<bool>,
    on_remove: CallbackWith<usize>,
    #[prop(into)] name: String,
    #[prop(into)] prompt: String,
    modifier: Option<Modifier>,
    counted: Option<CallbackWith<usize, String>>,
    enabled: Option<bool>,
    on_go_to: Option<CallbackWith<usize>>,
    on_point: Option<CallbackWith<bool>>,
) {
    // Nothing says its name yet.
    drop(name);
    let source = remember(InteractionState::new);
    let pointed = source.with(InteractionState::is_hovered);
    let gone = things.iter().find_map(|thing| thing.gone.clone());
    let listed = remember(|| false);
    let enabled = enabled.unwrap_or(true);
    let count = things.len();
    let counts = counted.map_or_else(|| count.to_string(), |counted| counted.call(count));
    let words = match &things[..] {
        [] => prompt,
        [thing] => thing.name.clone(),
        _ => counts.clone(),
    };
    let colors = Ditto::colors();
    let quiet = colors.on_surface_variant;
    let ink = if things.is_empty() {
        Some(quiet)
    } else {
        gone.is_some().then_some(colors.error)
    };
    let ring = Ring::of(gone.is_some(), picking, pointed);
    with_reason(move || {
        let mut heard = Modifier::new()
            .fill_max_width()
            .pointer_input_once(move |mut scope| async move {
                loop {
                    let event = scope.await_pointer_event(PointerEventPass::Main).await;
                    if event.is_cancelled() {
                        return;
                    }
                    if let Some(on_point) = on_point.filter(|_| event.is_enter() || event.is_exit())
                    {
                        on_point.call(event.is_enter());
                    }
                }
            })
            .on_key_event(move |event| {
                let ends = picking && event.is_key_down() && event.is(NamedKey::Escape);
                if ends {
                    on_picking.call(false);
                }
                ends
            });
        if enabled {
            heard = heard.hover_cursor_icon(CursorIcon::Pointer);
        }
        let heard = heard.clickable(ClickableArgs {
            on_click: Callback::new(move || on_picking.call(!picking)),
            enabled,
            interaction_state: Some(source),
            ..ClickableArgs::default()
        });
        let symbol = if picking {
            Some(DittoIcons::ADS_CLICK)
        } else {
            things.first().and_then(|thing| thing.icon)
        };
        let (words, things, counts) = (words.clone(), things.clone(), counts.clone());
        field_frame(ring, move || {
            text(words.clone())
                .modifier(Modifier::new().weight(1.0))
                .color(ink.unwrap_or_else(Ditto::ink));
        })
        .modifier(heard)
        .enabled(enabled)
        .end(Dp(4.0))
        .lead(move || {
            if let Some(symbol) = symbol {
                icon(symbol).size(Ditto::field_icon()).tint(quiet);
            }
        })
        .trail(move || {
            if let [thing] = &things[..] {
                let says = Ditto::words().remove_named(&thing.name);
                field_button(DittoIcons::CLOSE, says, move || on_remove.call(0));
            } else if !things.is_empty() {
                let (things, counts) = (things.clone(), counts.clone());
                boxed().children(move || {
                    let says = Ditto::words().show(&counts);
                    field_button(DittoIcons::KEYBOARD_ARROW_DOWN, says, move || {
                        listed.set(true);
                    })
                    .modifier(menu_trigger(Modifier::new(), listed.get()));
                    if listed.get() {
                        things_popup(things.clone(), move || listed.set(false), on_remove)
                            .on_go_to_optional(on_go_to);
                    }
                });
            }
        });
    })
    .reason_optional(gone)
    .modifier(modifier.unwrap_or_default());
}

/// The things a [`reference_field`] holds, one to a row: a press goes to it, its cross takes it out.
#[compost]
fn things_popup(
    things: Vec<Reference>,
    on_close: Callback,
    on_remove: CallbackWith<usize>,
    on_go_to: Option<CallbackWith<usize>>,
) {
    layer(
        Beside::new(Side::Below, Along::End, Dp(8.0).into()),
        move || {
            let things = things.clone();
            floating_content(move || {
                let things = things.clone();
                let row_height = Ditto::sizes().menu_row;
                let list = Modifier::new()
                    .floating(Floating::Menu)
                    .width(Dp(200.0))
                    .padding_all(Dp(4.0))
                    .size_in(None, None, None, Some(Dp(row_height.0 * 12.0)));
                scroll_column(move || {
                    for (at, thing) in things.iter().enumerate() {
                        let thing = thing.clone();
                        let pressed = pressable(
                            Modifier::new().fill_max_width().height(row_height),
                            Pressable::new(rounded(Dp(12.0))),
                            move || {
                                if let Some(on_go_to) = on_go_to {
                                    on_go_to.call(at);
                                }
                            },
                        );
                        row()
                            .modifier(pressed.padding(Padding::new(
                                Dp(12.0),
                                Dp::ZERO,
                                Dp(6.0),
                                Dp::ZERO,
                            )))
                            .item_spacing(Dp(12.0))
                            .cross_axis_alignment(CrossAxisAlignment::Center)
                            .children(move || {
                                if let Some(symbol) = thing.icon {
                                    icon(symbol).size(Ditto::sizes().small_icon);
                                }
                                text(thing.name.clone())
                                    .modifier(Modifier::new().weight(1.0))
                                    .color(if thing.gone.is_some() {
                                        Ditto::colors().error
                                    } else {
                                        Ditto::ink()
                                    });
                                let says = Ditto::words().remove_named(&thing.name);
                                field_button(DittoIcons::CLOSE, says, move || on_remove.call(at));
                            });
                    }
                })
                .modifier(list);
            });
        },
    )
    .on_close(move || on_close.call())
    .focusable(true);
}
