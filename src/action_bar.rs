//! The tools of a place, over its view.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    time::Duration,
};

use compost_components::boxed::box_with_constraints;
use compost_foundation::modifier::Padding;
use compost_ui::{
    AxisConstraint, ComputedData, Constraint, CursorEventContent, FloatRect, LayoutCoordinates,
    LayoutPolicy, LayoutResult, MeasurementError, PointerEventPass, PressKeyEventType, Px,
    PxPosition,
    layout::{MeasureScope, layout},
    modifier::{
        BuildModifierNode, CursorModifierExt as _, FocusModifierExt as _, ModifierBuildContext,
        ModifierCapabilityExt as _,
    },
    winit::window::CursorIcon,
};

use crate::{
    Along, DittoMotion, Escapes, Handler, IconSize, MenuEntry, MenuItem, Side,
    carry::{TOUCH_SLOP, carries},
    context_menu, floating_content, icon_button,
    keycap::written,
    kit::*,
    layers::layer,
    menu::{MenuEntries, menu, menu_body},
    place::Beside,
    tooltip,
    tooltip::tooltip_body,
};

/// A tool of an [`action_bar`]. Its [`menu`](Self::menu) is what a hold opens where that is more than a
/// [`family`](Self::family): what the tool can be set to, or do besides.
#[derive(Clone, PartialEq)]
pub struct Tool {
    /// Its name.
    pub name: String,
    /// Its picture.
    pub icon: Symbol,
    /// What a hold opens.
    pub menu: Option<MenuEntries>,
    /// Its shortcut.
    pub keys: Vec<String>,
    /// Whether it is the one in hand.
    pub on: bool,
    /// Whether it can be used now.
    pub enabled: bool,
    /// Why it cannot.
    pub why: String,
    /// More of the same kind under it, in order of use, this one among them: fillet and chamfer, the kinds of cut. At
    /// most seven. The one chosen becomes the button, which the program sees to.
    pub family: Vec<Tool>,
    /// An operation's own colour.
    pub color: Option<Color>,
    /// Takes it in hand.
    pub on_pick: Handler,
}

impl Tool {
    /// One called `name`, which `on_pick` takes in hand.
    pub fn new(name: impl Into<String>, icon: Symbol, on_pick: impl Fn() + 'static) -> Self {
        Self {
            name: name.into(),
            icon,
            menu: None,
            keys: Vec::new(),
            on: false,
            enabled: true,
            why: String::new(),
            family: Vec::new(),
            color: None,
            on_pick: Handler::new(move |()| on_pick()),
        }
    }

    /// What a hold opens.
    pub fn menu(mut self, entries: impl Fn() -> Vec<MenuEntry> + 'static) -> Self {
        self.menu = Some(Handler::new(move |()| entries()));
        self
    }

    /// Its shortcut.
    pub fn keys(mut self, keys: &[&str]) -> Self {
        self.keys = keys.iter().map(|&key| key.to_owned()).collect();
        self
    }

    /// Whether it is the one in hand.
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    /// Whether it can be used now.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Why it cannot be used now.
    pub fn why(mut self, why: impl Into<String>) -> Self {
        self.why = why.into();
        self
    }

    /// More of the same kind under it.
    pub fn family(mut self, family: Vec<Self>) -> Self {
        self.family = family;
        self
    }

    /// An operation's own colour.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    fn entry(&self) -> MenuItem {
        let on_pick = self.on_pick.clone();
        let mut item = MenuItem::new(self.name.clone(), move || on_pick.call(()))
            .icon(self.icon)
            .keys(written(&self.keys))
            .enabled(self.enabled)
            .why(self.why.clone());
        item.icon_color = self.color;
        item
    }

    fn entries(&self) -> Vec<MenuEntry> {
        let family = if self.family.is_empty() {
            std::slice::from_ref(self)
        } else {
            &self.family
        };
        family
            .iter()
            .map(|tool| {
                let mut item = tool.entry().checked(tool.on);
                item.submenu = tool.menu.clone();
                item.into()
            })
            .collect()
    }
}

/// Which edge of the view an [`action_bar`] is docked at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BarEdge {
    /// The foot.
    #[default]
    Bottom,
    /// The head.
    Top,
    /// The left side, upright.
    Left,
    /// The right side, upright.
    Right,
    /// None: it stands where it was let go.
    Free,
}

/// Where an [`action_bar`] stands: docked at an edge of the view, or where it was let go. A program keeps what
/// [`saved`](Self::saved) says.
#[derive(Clone, Copy, PartialEq)]
pub struct BarPlace {
    at: State<BarEdge>,
    free: State<[f64; 2]>,
}

impl BarPlace {
    /// Where the program `saved` it, or at the foot.
    pub fn remember(saved: Option<&str>) -> Self {
        let mut parts = saved.unwrap_or_default().split('|');
        let at = match parts.next() {
            Some("Top") => BarEdge::Top,
            Some("Left") => BarEdge::Left,
            Some("Right") => BarEdge::Right,
            Some("Free") => BarEdge::Free,
            _ => BarEdge::Bottom,
        };
        let free = [parts.next(), parts.next()].map(|part| part.and_then(|part| part.parse().ok()));
        let free = match free {
            [Some(x), Some(y)] => [x, y],
            _ => [0.0; 2],
        };
        Self {
            at: remember(|| at),
            free: remember(|| free),
        }
    }

    /// The edge it is docked at.
    pub fn at(self) -> BarEdge {
        self.at.get()
    }

    /// What a program keeps, and gives back.
    pub fn saved(self) -> String {
        let [x, y] = self.free.get();
        format!("{:?}|{x}|{y}", self.at())
    }

    fn upright(self) -> bool {
        matches!(self.at(), BarEdge::Left | BarEdge::Right)
    }
}

/// Tools that are a person's to arrange, too many for a bar to hold them all: the first group of an [`action_bar`] has
/// those on it, and [`rest`](Self::rest) are under [`name`](Self::name) at that group's end. A tool is dragged along the
/// group, onto the name to go under it, and out of it to where it is to stand. [`on_place`](Self::on_place) hears it once,
/// as it is let go: before how many of the group's tools it comes, itself not counted, or none under the name. The last one
/// stays on the bar. Tools are told apart by name.
#[derive(Clone, PartialEq)]
pub struct ToolStock {
    /// What the button for the rest is called: "More brushes". It is lit while one of them is in hand.
    pub name: String,
    /// The tools that are not on the bar.
    pub rest: Vec<Tool>,
    /// Said while a tool is held over it: "Drop to move to More brushes".
    pub drop: String,
    /// Said in it while there are none.
    pub none: String,
    /// What a right press on a tool offers that has no [`menu`](Tool::menu) of its own.
    pub tool_menu: Option<Handler<Tool, Vec<MenuEntry>>>,
    /// Stands under the rest, as putting back the first arrangement does.
    pub menu: Option<MenuEntries>,
    /// Hears where a tool was let go.
    pub on_place: Handler<(Tool, Option<usize>)>,
}

impl ToolStock {
    /// The `rest` under `name`, which says `drop` while a tool is held over it and `none` while it has none.
    pub fn new(
        name: impl Into<String>,
        rest: Vec<Tool>,
        drop: impl Into<String>,
        none: impl Into<String>,
        on_place: impl Fn(Tool, Option<usize>) + 'static,
    ) -> Self {
        Self {
            name: name.into(),
            rest,
            drop: drop.into(),
            none: none.into(),
            tool_menu: None,
            menu: None,
            on_place: Handler::new(move |(tool, before)| on_place(tool, before)),
        }
    }

    /// What a right press on a tool offers that has no menu of its own.
    pub fn tool_menu(mut self, entries: impl Fn(Tool) -> Vec<MenuEntry> + 'static) -> Self {
        self.tool_menu = Some(Handler::new(entries));
        self
    }

    /// Stands under the rest.
    pub fn menu(mut self, entries: impl Fn() -> Vec<MenuEntry> + 'static) -> Self {
        self.menu = Some(Handler::new(move |()| entries()));
        self
    }
}

const PADDING: f64 = 6.0;
const GAP: f64 = 2.0;
const GRIP: f64 = 16.0;
/// A rule with the room at its sides.
const RULE: f64 = 9.0;
/// How near an edge it is let go to dock there.
const NEAR: f64 = 48.0;
/// How far into a button its corner triangle takes a press.
const CORNER: f64 = 14.0;

/// Where a bar is, in pixels of the view it stands on.
#[derive(Clone, Copy, PartialEq)]
struct Standing {
    /// How far it has been carried, while it is.
    by: State<Option<[f32; 2]>>,
    stood: State<[f32; 2]>,
    view: State<[f32; 2]>,
}

/// # action_bar
///
/// The tools of the current place, floating over the view that it fills: the only home of a tool, and only where a
/// hand switches between several.
///
/// Its grip docks it at any edge within 48 of it, upright at the sides, or leaves it anywhere. Where it is too long,
/// whole groups go under More, from its end; it never scrolls or wraps.
///
/// ## Parameters
///
/// - `groups` — its tools, parted by a rule.
/// - `place` — where it stands.
/// - `modifier` — layout around the view it fills.
/// - `margins` — keep clear what lies along the view's edges, 16 unless said otherwise.
/// - `end` — what finishes the place, as a main button does a sketch.
/// - `stock` — more tools than it holds, which a person arranges its first group from.
#[compost]
pub fn action_bar(
    groups: Vec<Vec<Tool>>,
    place: BarPlace,
    modifier: Option<Modifier>,
    margins: Option<Padding>,
    end: Option<RenderSlot>,
    stock: Option<ToolStock>,
) {
    let shown: Vec<_> = (groups.into_iter())
        .filter(|group| !group.is_empty())
        .collect();
    if shown.is_empty() {
        return;
    }
    let margins = margins.unwrap_or_else(|| Padding::new(Dp(16.0), Dp(16.0), Dp(16.0), Dp(16.0)));
    let standing = Standing {
        by: remember(|| None),
        stood: remember(|| [0.0; 2]),
        view: remember(|| [0.0; 2]),
    };
    let ending = remember(|| [0.0_f32; 2]);
    let button = IconSize::Tool.across().0;
    let carrying = ToolCarrying::remember();
    let view = remember(|| None::<LayoutCoordinates>);
    let mut fills = modifier.unwrap_or_default();
    if stock.is_some() {
        fills = fills.on_layout_coordinates(move |here: LayoutCoordinates| {
            view.set_if_changed(Some(here));
        });
    }
    box_with_constraints(move |given: Constraint| {
        let upright = place.upright();
        let (along, kept, last) = if upright {
            (
                given.height,
                margins.top.0 + margins.bottom.0,
                ending.get()[1],
            )
        } else {
            (
                given.width,
                margins.left.0 + margins.right.0,
                ending.get()[0],
            )
        };
        let room = along
            .max
            .map_or(f64::INFINITY, |most| Dp::from(most).0 - kept);
        let finish = if end.is_none() {
            0.0
        } else {
            RULE + GAP * 2.0 + Dp::from_pixels_f32(last).0
        };
        // The length with the first groups on it: every piece has a size of its own, so it needs no trying out.
        let long = |count: usize| {
            let more = usize::from(count < shown.len());
            let stocked = usize::from(stock.is_some());
            let tools = shown[..count].iter().map(Vec::len).sum::<usize>() + more + stocked;
            let rules = count + more - 1;
            PADDING * 2.0
                + GRIP
                + (button + GAP) * tools as f64
                + (RULE + GAP) * rules as f64
                + finish
        };
        let count = (2..=shown.len())
            .rev()
            .find(|&count| long(count) <= room)
            .unwrap_or(1);
        let more: Vec<_> = shown[count..]
            .iter()
            .flat_map(|group| {
                std::iter::once(MenuEntry::Line).chain(group.iter().flat_map(Tool::entries))
            })
            .collect();
        let shown = shown[..count].to_vec();
        let stocked = stock.is_some();
        let stock = stock.clone();
        layout(Placing {
            place,
            standing,
            margins,
        })
        .child(move || {
            let bar = bar(shown.clone(), more.clone(), place, standing, carrying)
                .stock_optional(stock.clone());
            let Some(end) = end else { return };
            bar.end(move || {
                boxed()
                    .modifier(Modifier::new().on_layout_size_changed(move |size: PxSize| {
                        ending.set_if_changed([size.width.to_f32(), size.height.to_f32()]);
                    }))
                    .children_shared(end);
            });
        });
        if stocked {
            carried_tool(carrying).view_optional(view.get());
        }
    })
    .modifier(fills);
}

/// Fills the view and stands the bar on it.
#[derive(Clone, Copy, PartialEq)]
struct Placing {
    place: BarPlace,
    standing: Standing,
    margins: Padding,
}

impl LayoutPolicy for Placing {
    fn measure(&self, scope: &mut MeasureScope<'_>) -> Result<LayoutResult, MeasurementError> {
        let given = *scope.parent_constraint().as_ref();
        let most = |along: AxisConstraint| along.max.unwrap_or(along.min);
        let (width, height) = (most(given.width), most(given.height));
        let bar = scope.children()[0];
        let free = Constraint::new(AxisConstraint::NONE, AxisConstraint::NONE);
        let size = bar.measure(scope, &free)?.size();
        let whole = |size: Dp| size.to_px().0;
        let left = whole(self.margins.left);
        let top = whole(self.margins.top);
        let right = width.0 - whole(self.margins.right);
        let bottom = height.0 - whole(self.margins.bottom);
        let middle = |from: i32, to: i32, long: Px| (from + to - long.0) / 2;
        let [x, y] = match self.place.at() {
            BarEdge::Bottom => [middle(left, right, size.width), bottom - size.height.0],
            BarEdge::Top => [middle(left, right, size.width), top],
            BarEdge::Left => [left, middle(top, bottom, size.height)],
            BarEdge::Right => [right - size.width.0, middle(top, bottom, size.height)],
            BarEdge::Free => {
                let free = self.place.free.get();
                let held =
                    |at: f64, room: Px, long: Px| whole(Dp(at)).clamp(0, (room.0 - long.0).max(0));
                [
                    held(free[0], width, size.width),
                    held(free[1], height, size.height),
                ]
            }
        };
        self.standing.stood.set_if_changed([x as f32, y as f32]);
        self.standing
            .view
            .set_if_changed([width.to_f32(), height.to_f32()]);
        let by = self.standing.by.get().unwrap_or_default();
        let mut result = LayoutResult::new(ComputedData { width, height });
        result.place_child(
            bar,
            PxPosition::new(Px(x + by[0].round() as i32), Px(y + by[1].round() as i32)),
        );
        Ok(result)
    }
}

#[compost]
fn bar(
    groups: Vec<Vec<Tool>>,
    more: Vec<MenuEntry>,
    place: BarPlace,
    standing: Standing,
    carrying: ToolCarrying,
    end: Option<RenderSlot>,
    stock: Option<ToolStock>,
) {
    let upright = place.upright();
    // A bar's menus open into the view, away from the edge it stands at.
    let side = match place.at() {
        BarEdge::Bottom => Side::Above,
        BarEdge::Top | BarEdge::Free => Side::Below,
        BarEdge::Left => Side::Right,
        BarEdge::Right => Side::Left,
    };
    let stocked = stock.is_some();
    let tools = move || {
        grip(place, standing);
        for (at, group) in groups.iter().enumerate() {
            key(at, || {
                if at > 0 {
                    rule(upright);
                }
                if let Some(stock) = stock.as_ref().filter(|_| at == 0) {
                    stocked_group(group, stock, carrying, upright, side);
                    return;
                }
                for (at, tool) in group.iter().enumerate() {
                    key(at, || {
                        tool_button(tool.clone()).side(side);
                    });
                }
            });
        }
        if !more.is_empty() {
            rule(upright);
            more_tools(more.clone(), side);
        }
        if let Some(end) = end {
            rule(upright);
            end.render();
        }
    };
    floating_content(move || {
        let long = Dp(if Ditto::touch() { 58.0 } else { 46.0 });
        let mut held = Modifier::new();
        if stocked {
            held = held.on_layout_coordinates(move |here: LayoutCoordinates| {
                carrying.places(|places| places.bar = here.bounds_in_window());
            });
        }
        let ground = held.floating(Floating::Bar);
        if upright {
            column()
                .modifier(ground.width(long).padding_symmetric(Dp::ZERO, Dp(PADDING)))
                .item_spacing(Dp(GAP))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(tools.clone());
        } else {
            row()
                .modifier(ground.height(long).padding_symmetric(Dp(PADDING), Dp::ZERO))
                .item_spacing(Dp(GAP))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(tools.clone());
        }
    });
}

#[compost]
fn more_tools(entries: Vec<MenuEntry>, side: Side) {
    let open = remember(|| false);
    boxed().children(move || {
        icon_button(DittoIcons::MORE_HORIZ, Ditto::words().more(), move || {
            open.set(!open.get());
        })
        .size(IconSize::Tool)
        .menu_open(open.get())
        .opens_menu(true)
        .tip_side(side);
        if open.get() {
            let entries = entries.clone();
            menu(move || open.set(false), move || entries.clone())
                .side(side)
                .along(Along::Middle)
                .gap(Dp(10.0));
        }
    });
}

#[compost]
fn rule(upright: bool) {
    let modifier = if upright {
        Modifier::new()
            .padding_symmetric(Dp::ZERO, Dp(4.0))
            .size(Dp(20.0), Dp(1.0))
    } else {
        Modifier::new()
            .padding_symmetric(Dp(4.0), Dp::ZERO)
            .size(Dp(1.0), Dp(20.0))
    };
    spacer().modifier(modifier.background(Ditto::colors().outline_variant));
}

#[compost]
fn grip(place: BarPlace, standing: Standing) {
    let upright = place.upright();
    let escapes = Escapes::current();
    let bar = remember(|| None::<LayoutCoordinates>);
    tooltip(Ditto::words().move_it(), move || {
        let size = if upright {
            Modifier::new().size(Dp(36.0), Dp(GRIP))
        } else {
            Modifier::new().size(Dp(GRIP), Dp(36.0))
        };
        let escapes = escapes.clone();
        let carried = size
            .on_layout_coordinates(move |here: LayoutCoordinates| {
                bar.set_if_changed(here.parent_layout_coordinates());
            })
            .hover_cursor_icon(CursorIcon::Pointer)
            .pointer_input(place, move |scope| {
                let gone = Rc::new(Cell::new(PxPosition::ZERO));
                let goes = gone.clone();
                let on_move = move |by: PxPosition, _| {
                    goes.set(by);
                    standing.by.set(Some([by.x, by.y]));
                };
                let on_end = move |kept: bool| {
                    if kept {
                        let size = bar.get().map(|bar| bar.local_size).unwrap_or_default();
                        let (stood, by) = (standing.stood.get(), gone.get());
                        let [x, y] = [stood[0] + by.x, stood[1] + by.y];
                        let [width, height] = standing.view.get();
                        let edges = [
                            (BarEdge::Left, x),
                            (BarEdge::Top, y),
                            (BarEdge::Right, width - x - size.width.to_f32()),
                            (BarEdge::Bottom, height - y - size.height.to_f32()),
                        ];
                        let nearest = edges.into_iter().min_by(|a, b| a.1.total_cmp(&b.1));
                        let (edge, away) = nearest.unwrap_or(edges[0]);
                        place.at.set(if away <= Dp(NEAR).to_pixels_f32() {
                            edge
                        } else {
                            BarEdge::Free
                        });
                        place.free.set([x, y].map(|at| Dp::from_pixels_f32(at).0));
                    }
                    standing.by.set(None);
                };
                carries(scope, escapes.clone(), false, false, on_move, on_end)
            });
        boxed()
            .modifier(carried)
            .alignment(Alignment::Center)
            .children(move || {
                icon(DittoIcons::DRAG_INDICATOR)
                    .modifier(if upright {
                        Modifier::new().rotate(90.0)
                    } else {
                        Modifier::new()
                    })
                    .size(Dp(18.0))
                    .tint(Ditto::colors().outline);
            });
    });
}

/// # tool_button
///
/// A tool's button. A press picks it.
///
/// With a [`family`](Tool::family) it has the corner triangle, and holding it 280 ms, a right press, its corner, or Alt
/// with Down opens the family beside it. A hold may slide to one of them and let go there. A [`menu`](Tool::menu) opens in
/// the same ways and stays open.
///
/// ## Parameters
///
/// - `tool` — the tool.
/// - `modifier` — layout around it.
/// - `side` — where the family opens, above unless said otherwise.
#[compost]
pub fn tool_button(tool: Tool, modifier: Option<Modifier>, side: Option<Side>) {
    held_tool(tool, side.unwrap_or(Side::Above), false, IconSize::Tool).modifier_optional(modifier);
}

/// # tool_strip
///
/// The few tools of a mode, upright at a view's edge with the panel of the one in hand beside it. It stays where the
/// program puts it, so it has no grip, and is slimmer than an [`action_bar`].
///
/// ## Parameters
///
/// - `groups` — groups of them, parted by a rule.
/// - `modifier` — layout around it.
#[compost]
pub fn tool_strip(groups: Vec<Vec<Tool>>, modifier: Option<Modifier>) {
    let strip = Dp(4.0);
    let across = Dp(IconSize::Normal.across().0 + strip.0 * 2.0);
    column()
        .modifier(
            modifier
                .unwrap_or_default()
                .floating_in(Floating::Bar, rounded(Dp(10.0)))
                .width(across)
                .padding_all(strip),
        )
        .item_spacing(Dp(GAP))
        .children(move || {
            let groups = groups.clone();
            floating_content(move || {
                let shown = groups.iter().filter(|group| !group.is_empty());
                for (at, group) in shown.enumerate() {
                    if at > 0 {
                        spacer().modifier(
                            Modifier::new()
                                .padding_symmetric(Dp(4.0), Dp(3.0))
                                .fill_max_width()
                                .height(Dp(1.0))
                                .background(Ditto::colors().outline_variant),
                        );
                    }
                    for (place, tool) in group.iter().enumerate() {
                        key((at, place), || {
                            held_tool(tool.clone(), Side::Right, false, IconSize::Normal);
                        });
                    }
                }
            });
        });
}

/// A [`tool_button`]. One that is `carried` when the pointer moves is not held then, however long that takes.
#[compost]
fn held_tool(tool: Tool, side: Side, carried: bool, size: IconSize, modifier: Option<Modifier>) {
    let holds = tool.family.len() > 1 || tool.menu.is_some();
    let open = remember(|| false);
    let under = remember(|| None::<usize>);
    let list = remember(|| None::<LayoutCoordinates>);
    let mut stands = modifier.unwrap_or_default();
    if holds {
        let now = remember(|| tool.clone());
        now.set_if_changed(tool.clone());
        stands =
            on_hold(stands, now, carried, open, under, list).on_preview_key_event(move |event| {
                let opens =
                    event.is_key_down() && event.is(NamedKey::ArrowDown) && event.is_alt_pressed();
                if opens {
                    open.set(true);
                }
                opens
            });
    }
    boxed().modifier(stands).children(move || {
        let says = if tool.enabled || tool.why.is_empty() {
            tool.name.clone()
        } else {
            format!("{}: {}", tool.name, tool.why)
        };
        let on_pick = tool.on_pick.clone();
        icon_button(tool.icon, says, move || on_pick.call(()))
            .size(size)
            .keys(tool.keys.clone())
            .on(tool.on || open.get())
            .enabled(tool.enabled)
            .opens_menu(holds)
            .tint_optional(tool.color)
            .tip_side(side);
        if !open.get() {
            return;
        }
        if let Some(entries) = tool.menu.clone() {
            menu(move || open.set(false), move || entries.call(()))
                .side(side)
                .along(Along::Start)
                .gap(Dp(10.0));
        } else {
            let tool = tool.clone();
            layer(
                Beside::new(side, Along::Start, Dp(10.0).into()),
                move || {
                    let seen =
                        Modifier::new().on_layout_coordinates(move |here: LayoutCoordinates| {
                            list.set(Some(here));
                        });
                    hold_menu(tool.clone(), move || open.set(false))
                        .modifier(seen)
                        .under_optional(under.get());
                },
            )
            .on_close(move || open.set(false))
            .focusable(true);
        }
    });
}

/// Opens the family of what is held, and runs the one the pointer is let go over.
fn on_hold(
    stands: Modifier,
    tool: State<Tool>,
    carried: bool,
    open: State<bool>,
    under: State<Option<usize>>,
    list: State<Option<LayoutCoordinates>>,
) -> Modifier {
    let row = Ditto::sizes().menu_row;
    // The row of the open family the pointer is over, found from where both lie in the window.
    let row_at = move |at: PxPosition| {
        let bounds = list.with(|list| list.map(LayoutCoordinates::window_bounds))?;
        let across = at.x - bounds.x;
        let down = at.y - bounds.y - Dp(4.0).to_pixels_f32();
        let rows = tool.with(|tool| tool.family.len());
        (across >= 0.0 && across <= bounds.width && down >= 0.0)
            .then(|| (down / row.to_pixels_f32()) as usize)
            .filter(|&row| row < rows)
    };
    // Before the button itself: what opens the family must not press it too.
    let pass = PointerEventPass::Initial;
    stands.pointer_input_once(move |mut scope| async move {
        loop {
            let mut event = scope.await_pointer_event(pass).await;
            let Some(at) = event.cursor_position.filter(|_| event.is_pointer_inside()) else {
                continue;
            };
            let size = event.size;
            let Some(down) = event
                .changes
                .iter_mut()
                .find(|change| matches!(change.content, CursorEventContent::Pressed(_)))
            else {
                continue;
            };
            if !tool.with(|tool| tool.enabled) {
                continue;
            }
            let corner = at.x > size.width.to_f32() - Dp(CORNER).to_pixels_f32()
                && at.y > size.height.to_f32() - Dp(CORNER).to_pixels_f32();
            let second = down.content == CursorEventContent::Pressed(PressKeyEventType::Right);
            let pointer = down.pointer_id;
            let ends = |content: &CursorEventContent| {
                matches!(
                    content,
                    CursorEventContent::Released(_) | CursorEventContent::Cancelled(_)
                )
            };
            if second || corner {
                down.consume();
            } else {
                let deadline = down.timestamp + Duration::from_millis(DittoMotion::HOLD);
                let mut rested = false;
                loop {
                    let Some(event) = scope.await_pointer_event_until(pass, deadline).await else {
                        rested = true;
                        break;
                    };
                    let over = (event.changes.iter())
                        .any(|change| change.pointer_id == pointer && ends(&change.content));
                    let moved = event
                        .cursor_position
                        .is_some_and(|now| now.distance_to(at) > TOUCH_SLOP.to_pixels_f32() / 2.0);
                    if over || carried && moved || event.is_cancelled() {
                        break;
                    }
                }
                if !rested {
                    continue;
                }
            }
            open.set(true);
            loop {
                let mut event = scope.await_pointer_event(pass).await;
                if event.is_cancelled() {
                    break;
                }
                let mut over = false;
                for change in event.changes.iter_mut() {
                    if change.pointer_id == pointer {
                        over |= ends(&change.content);
                        change.consume();
                    }
                }
                under.set_if_changed(event.window_cursor_position.and_then(row_at));
                if over {
                    break;
                }
            }
            let picked = under
                .get()
                .and_then(|at| tool.with(|tool| tool.family.get(at).cloned()))
                .filter(|picked| picked.enabled);
            if let Some(picked) = picked {
                open.set(false);
                picked.on_pick.call(());
            }
            under.set_if_changed(None);
        }
    })
}

/// The family under a [`Tool`], the one the button shows lit.
#[compost]
pub(crate) fn hold_menu(
    tool: Tool,
    on_close: Callback,
    modifier: Option<Modifier>,
    under: Option<usize>,
) {
    let lit = under.or_else(|| {
        (tool.family.iter()).position(|one| one.icon == tool.icon && one.name == tool.name)
    });
    let entries: Vec<MenuEntry> = tool.family.iter().map(|one| one.entry().into()).collect();
    menu_body(entries, move || on_close.call())
        .modifier(modifier.unwrap_or_default())
        .least(Dp(230.0))
        .lit_optional(lit);
}

/// A tool of a [`ToolStock`] that is carried, with the pointer `at` this place of the window.
#[derive(Clone, PartialEq)]
struct CarriedOff {
    tool: Tool,
    at: PxPosition,
}

/// Where the tools a person arranges stand in the window.
#[derive(Default)]
struct ToolPlaces {
    slots: HashMap<String, FloatRect>,
    bar: FloatRect,
    more: FloatRect,
}

/// Where the tools a person arranges stand, and which of them is carried.
#[derive(Clone, Copy, PartialEq)]
struct ToolCarrying {
    carried: State<Option<CarriedOff>>,
    places: State<Rc<RefCell<ToolPlaces>>>,
}

/// Where a carried tool would come to.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Landing {
    /// Before so many of the group.
    Before(usize),
    /// Under the button for the rest.
    UnderMore,
}

impl ToolCarrying {
    fn remember() -> Self {
        Self {
            carried: remember(|| None),
            places: remember(Rc::default),
        }
    }

    fn places<R>(self, does: impl FnOnce(&mut ToolPlaces) -> R) -> R {
        does(&mut self.places.get().borrow_mut())
    }

    /// Where the carried one would come to in `group`, or none where nothing would change.
    fn landing(self, group: &[Tool], upright: bool) -> Option<Landing> {
        let held = self.carried.get()?;
        let from = group.iter().position(|tool| tool.name == held.tool.name);
        let near = |place: FloatRect, by: f64| {
            let by = Dp(by).to_pixels_f32();
            let wider = FloatRect {
                x: place.x - by,
                y: place.y - by,
                width: place.width + by * 2.0,
                height: place.height + by * 2.0,
            };
            wider.contains(held.at)
        };
        self.places(|places| {
            if near(places.more, 10.0) {
                return (from.is_some() && group.len() > 1).then_some(Landing::UnderMore);
            }
            if from.is_none() && !near(places.bar, 24.0) {
                return None;
            }
            let passed = |tool: &&Tool| {
                places.slots.get(&tool.name).is_some_and(|slot| {
                    if upright {
                        slot.y + slot.height / 2.0 < held.at.y
                    } else {
                        slot.x + slot.width / 2.0 < held.at.x
                    }
                })
            };
            let before = group.iter().filter(passed).count();
            let stays = from.is_some_and(|from| before == from || before == from + 1);
            (!stays).then_some(Landing::Before(before))
        })
    }
}

/// The first group of a bar that has a `stock`, with the button for the rest at its end and a line where a carried tool
/// lands.
fn stocked_group(
    group: &[Tool],
    stock: &ToolStock,
    carrying: ToolCarrying,
    upright: bool,
    side: Side,
) {
    let landing = carrying.landing(group, upright);
    let open = remember(|| false);
    let on_drop = {
        let (group, on_place) = (group.to_vec(), stock.on_place.clone());
        Handler::new(move |tool: Tool| {
            let Some(to) = carrying.landing(&group, upright) else {
                return;
            };
            let from = group.iter().position(|one| one.name == tool.name);
            let before = match to {
                Landing::UnderMore => None,
                Landing::Before(to) => Some(to - usize::from(from.is_some_and(|from| from < to))),
            };
            on_place.call((tool, before));
            open.set(false);
        })
    };
    for (at, tool) in group.iter().enumerate() {
        key(tool.name.clone(), || {
            if landing == Some(Landing::Before(at)) {
                landing_line(upright);
            }
            let lifted = carrying.carried.with(|held| {
                held.as_ref()
                    .is_some_and(|held| held.tool.name == tool.name)
            });
            let name = tool.name.clone();
            let stands = Modifier::new()
                .on_layout_coordinates(move |here: LayoutCoordinates| {
                    let slot = here.bounds_in_window();
                    carrying.places(|places| places.slots.insert(name.clone(), slot));
                })
                .alpha(if lifted { 0.35 } else { 1.0 });
            let stands = carries_tool(stands, tool.clone(), carrying, on_drop.clone());
            let offers = (stock.tool_menu.clone()).filter(|_| tool.menu.is_none());
            let (tool, asked) = (tool.clone(), tool.clone());
            context_menu(
                move || {
                    let offers = offers.as_ref();
                    offers.map_or_else(Vec::new, |offers| offers.call(asked.clone()))
                },
                move || {
                    held_tool(tool.clone(), side, true, IconSize::Tool).modifier(stands.clone());
                },
            );
        });
    }
    if landing == Some(Landing::Before(group.len())) {
        landing_line(upright);
    }
    let drops = landing == Some(Landing::UnderMore);
    more_stock(stock.clone(), carrying, open, on_drop, drops, side);
}

#[compost]
fn landing_line(upright: bool) {
    let [across, down] = if upright {
        [Dp(24.0), Dp(2.0)]
    } else {
        [Dp(2.0), Dp(24.0)]
    };
    spacer().modifier(
        Modifier::new()
            .size(across, down)
            .background_with_shape(Ditto::colors().primary, rounded(Dp(1.0))),
    );
}

/// The button for the tools that are not on the bar, and what it opens.
#[compost]
fn more_stock(
    stock: ToolStock,
    carrying: ToolCarrying,
    open: State<bool>,
    on_drop: Handler<Tool>,
    drops: bool,
    side: Side,
) {
    let mut stands = Modifier::new().on_layout_coordinates(move |here: LayoutCoordinates| {
        carrying.places(|places| places.more = here.bounds_in_window());
    });
    if drops {
        stands = stands.inside_line(Dp(2.0), Ditto::colors().primary, rounded(Dp(8.0)));
    }
    boxed().modifier(stands).children(move || {
        icon_button(DittoIcons::MORE_HORIZ, stock.name.clone(), move || {
            open.set(!open.get());
        })
        .size(IconSize::Tool)
        .menu_open(open.get())
        .on(open.get() || drops || stock.rest.iter().any(|tool| tool.on))
        .tip_side(side);
        let place = Beside::new(side, Along::Middle, Dp(10.0).into());
        if drops {
            let says = stock.drop.clone();
            layer(place, move || tooltip_body(says.clone(), Vec::new()));
        }
        if open.get() {
            let (stock, on_drop) = (stock.clone(), on_drop.clone());
            layer(place, move || {
                stock_list(stock.clone(), carrying, open, on_drop.clone());
            })
            .on_close(move || open.set(false))
            .focusable(true);
        }
    });
}

/// The tools that are not on the bar, each carried from its row, and what else can be done with them.
#[compost]
fn stock_list(stock: ToolStock, carrying: ToolCarrying, open: State<bool>, on_drop: Handler<Tool>) {
    let keys = remember(FocusRequester::new).get();
    launch((), async move { keys.request_focus() });
    let mut entries: Vec<_> = stock.rest.iter().flat_map(Tool::entries).collect();
    if entries.is_empty() {
        entries.push(MenuEntry::Note(stock.none));
    }
    let more = stock.menu.map_or_else(Vec::new, |menu| menu.call(()));
    if !more.is_empty() {
        entries.push(MenuEntry::Line);
        entries.extend(more);
    }
    let rest = stock.rest;
    let on_row = move |row: MenuItem| {
        let tool = rest.iter().find(|tool| tool.name == row.words).cloned();
        tool.map_or_else(Modifier::new, |tool| {
            carries_tool(Modifier::new(), tool, carrying, on_drop.clone())
        })
    };
    menu_body(entries, move || open.set(false))
        .modifier(Modifier::new().focus_requester(keys))
        .least(Dp(230.0))
        .on_row(Handler::new(on_row));
}

/// Lets `tool` be carried from what is `under` this, and says to `on_drop` when it is let go.
fn carries_tool(
    under: Modifier,
    tool: Tool,
    carrying: ToolCarrying,
    on_drop: Handler<Tool>,
) -> Modifier {
    under.push_build(CarriesTool {
        tool,
        carrying,
        on_drop,
    })
}

struct CarriesTool {
    tool: Tool,
    carrying: ToolCarrying,
    on_drop: Handler<Tool>,
}

impl BuildModifierNode for CarriesTool {
    fn materialize(&self, context: &mut ModifierBuildContext) -> Option<Modifier> {
        let carrying = self.carrying;
        let now = (self.tool.clone(), self.on_drop.clone());
        let latest = context.state(|| now.clone());
        latest.set_if_changed(now);
        let here = context.state(|| None::<LayoutCoordinates>);
        let escapes = Escapes::current();
        let carried = Modifier::new()
            .on_layout_coordinates(move |now: LayoutCoordinates| {
                here.set_if_changed(Some(now));
            })
            .pointer_input(carrying, move |scope| {
                let on_move = move |by: PxPosition, press: PxPosition| {
                    let Some(here) = here.get() else { return };
                    let at = here.local_to_window.map_point(press) + by;
                    let tool = latest.with(|(tool, _)| tool.clone());
                    carrying.carried.set(Some(CarriedOff { tool, at }));
                };
                let on_end = move |kept: bool| {
                    if kept {
                        let (tool, on_drop) = latest.get();
                        on_drop.call(tool);
                    }
                    carrying.carried.set(None);
                };
                carries(scope, escapes.clone(), true, false, on_move, on_end)
            });
        Some(carried)
    }
}

/// The tile of the tool that is carried, off the pointer so that the line where it lands shows.
#[compost]
fn carried_tool(carrying: ToolCarrying, view: Option<LayoutCoordinates>) {
    let (Some(held), Some(view)) = (carrying.carried.get(), view) else {
        return;
    };
    let corner = view.window_bounds();
    let off = |by: f64| Dp(by).to_pixels_f32();
    let middle = [
        held.at.x - corner.x - off(22.0),
        held.at.y - corner.y - off(12.0),
    ];
    let symbol = held.tool.icon;
    floating_content(move || {
        layout(CenteredAt(middle)).child(move || {
            boxed()
                .modifier(
                    Modifier::new()
                        .size(Dp(36.0), Dp(36.0))
                        .floating(Floating::Tooltip),
                )
                .alignment(Alignment::Center)
                .children(move || {
                    icon(symbol).size(Dp(20.0)).tint(Ditto::colors().on_surface);
                });
        });
    });
}

/// Takes no room, and stands what it holds with its middle at a point.
#[derive(Clone, Copy, PartialEq)]
struct CenteredAt([f32; 2]);

impl LayoutPolicy for CenteredAt {
    fn measure(&self, scope: &mut MeasureScope<'_>) -> Result<LayoutResult, MeasurementError> {
        let held = scope.children()[0];
        let free = Constraint::new(AxisConstraint::NONE, AxisConstraint::NONE);
        let size = held.measure(scope, &free)?.size();
        let from = |middle: f32, long: Px| Px((middle - long.to_f32() / 2.0).round() as i32);
        let [x, y] = self.0;
        let mut result = LayoutResult::new(ComputedData::ZERO);
        result.place_child(
            held,
            PxPosition::new(from(x, size.width), from(y, size.height)),
        );
        Ok(result)
    }
}
