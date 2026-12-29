//! Where you are, and the way back up.

use compost_components::{boxed::box_with_constraints, canvas::TextMeasurer};
use compost_ui::Constraint;

use crate::{Handler, MenuEntry, MenuItem, floating_content, kit::*, menu, theme::SEMI_BOLD};

/// One level of the way in: a sketch, a part, a directory.
#[derive(Clone, PartialEq)]
pub struct Crumb {
    /// Its name.
    pub name: String,
    /// What else is at this level, listed by the chevron before it.
    pub others: Option<Handler<(), Vec<MenuEntry>>>,
    /// Goes there.
    pub on_go: Handler,
}

impl Crumb {
    /// The level called `name`, which `on_go` goes to.
    pub fn new(name: impl Into<String>, on_go: impl Fn() + 'static) -> Self {
        Self {
            name: name.into(),
            others: None,
            on_go: Handler::new(move |()| on_go()),
        }
    }

    /// What else is at this level.
    pub fn others(mut self, others: impl Fn() -> Vec<MenuEntry> + 'static) -> Self {
        self.others = Some(Handler::new(move |()| others()));
        self
    }
}

/// # breadcrumbs
///
/// Where you are, from the outside in, and the way back up: each name goes there.
///
/// Over a view it floats, and stands in the middle of the top. Too long for its room, its middle becomes “…” with a
/// menu. At the top level there is nothing to show, and nothing is.
///
/// ## Parameters
///
/// - `path` — the levels, the outermost first.
/// - `modifier` — layout around it.
/// - `docked` — lays it plainly in its row, in a docked program.
#[compost]
pub fn breadcrumbs(path: Vec<Crumb>, modifier: Option<Modifier>, docked: Option<bool>) {
    if path.len() < 2 {
        return;
    }
    let docked = docked.unwrap_or(false);
    let measurer = remember(TextMeasurer::default);
    let heavy = semi_bold(Ditto::types().small);
    let widths: Vec<f64> = measurer.with(|measurer| {
        path.iter()
            .map(|crumb| {
                let size = measurer.measure_style(&crumb.name, heavy).metrics().size;
                Dp::from_pixels_f32(size[0] as f32 + 1.0).0
            })
            .collect()
    });
    box_with_constraints(move |given: Constraint| {
        let given = given
            .width
            .max
            .map_or(f64::INFINITY, |most| Dp::from(most).0);
        // Every step but the first has a chevron before it, with the gaps round that.
        let step = 20.0;
        let edge = if docked { 6.0 } else { 12.0 };
        let mut left = widths
            .iter()
            .fold(edge * 2.0 - step, |sum, width| sum + width + step);
        let mut hidden = 0;
        while left > given && hidden + 2 < path.len() {
            hidden += 1;
            left -= widths[hidden] + step;
            if hidden == 1 {
                left += 12.0 + step;
            }
        }
        let height = match (Ditto::touch(), docked) {
            (true, _) => 48.0,
            (false, true) => Ditto::sizes().row.0,
            (false, false) => 32.0,
        };
        let ground = if docked {
            Modifier::new()
        } else {
            Modifier::new().floating_in(Floating::Bar, Shape::CAPSULE)
        };
        let path = path.clone();
        row()
            .modifier(
                ground
                    .height(Dp(height))
                    .padding_symmetric(Dp(edge - 4.0), Dp::ZERO),
            )
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .children(move || {
                let path = path.clone();
                if docked {
                    names(path, hidden);
                } else {
                    floating_content(move || {
                        names(path.clone(), hidden);
                    });
                }
            });
    })
    .modifier(modifier.unwrap_or_default());
}

fn semi_bold(mut style: TextStyle) -> TextStyle {
    style.font_weight = SEMI_BOLD;
    style
}

#[compost]
fn names(path: Vec<Crumb>, hidden: usize) {
    let (style, colors) = (Ditto::types().small, Ditto::colors());
    for (at, crumb) in path.iter().enumerate() {
        if at > 0 && at <= hidden {
            if at == 1 {
                chevron();
                hidden_names(path[1..=hidden].to_vec());
            }
            continue;
        }
        if at > 0 {
            chevron().crumb(crumb.clone());
        }
        let last = at == path.len() - 1;
        let mut under = Modifier::new().weight_with_fill(1.0, false);
        if !last {
            let on_go = crumb.on_go.clone();
            under = pressable(under, Pressable::new(rounded(Dp(6.0))), move || {
                on_go.call(());
            });
        }
        text(crumb.name.clone())
            .modifier(under.padding_symmetric(Dp(4.0), Dp(2.0)))
            .style(if last { semi_bold(style) } else { style })
            .color(if last {
                colors.on_surface
            } else {
                colors.on_surface_variant
            });
    }
}

#[compost]
fn chevron(crumb: Option<Crumb>) {
    let open = remember(|| false);
    let lists = crumb.and_then(|crumb| Some((crumb.others?, crumb.name)));
    let mut under = Modifier::new().size(Dp(12.0), Dp(20.0));
    if lists.is_some() {
        let look = Pressable::new(rounded(Dp(4.0)));
        under = pressable(menu_trigger(under, open.get()), look, move || {
            open.set(!open.get())
        });
    }
    boxed()
        .modifier(under)
        .alignment(Alignment::Center)
        .children(move || {
            let says = lists.as_ref().map(|(_, name)| Ditto::words().besides(name));
            icon(DittoIcons::CHEVRON_RIGHT)
                .label_optional(says)
                .size(Dp(12.0));
            if let Some((others, _)) = lists.clone().filter(|_| open.get()) {
                menu(move || open.set(false), move || others.call(()));
            }
        });
}

#[compost]
fn hidden_names(crumbs: Vec<Crumb>) {
    let open = remember(|| false);
    let look = Pressable::new(rounded(Dp(6.0)));
    boxed()
        .modifier(
            pressable(menu_trigger(Modifier::new(), open.get()), look, move || {
                open.set(!open.get())
            })
            .padding_symmetric(Dp(4.0), Dp(2.0)),
        )
        .children(move || {
            text("…")
                .style(Ditto::types().small)
                .color(Ditto::colors().on_surface_variant);
            if open.get() {
                let crumbs = crumbs.clone();
                menu(
                    move || open.set(false),
                    move || -> Vec<MenuEntry> {
                        crumbs
                            .iter()
                            .map(|crumb| {
                                let on_go = crumb.on_go.clone();
                                MenuItem::new(crumb.name.clone(), move || on_go.call(())).into()
                            })
                            .collect()
                    },
                );
            }
        });
}
