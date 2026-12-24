//! The tools of a place, over its view.

use std::{cell::Cell, rc::Rc, time::Duration};

use compost_components::boxed::box_with_constraints;
use compost_foundation::modifier::Padding;
use compost_ui::{
    AxisConstraint, ComputedData, Constraint, CursorEventContent, LayoutCoordinates, LayoutPolicy,
    LayoutResult, MeasurementError, PointerEventPass, PressKeyEventType, Px, PxPosition,
    layout::{MeasureScope, layout},
    modifier::{CursorModifierExt as _, FocusModifierExt as _},
    popup::popup,
    winit::window::CursorIcon,
};

use crate::{
    Along, DittoMotion, Escapes, Handler, IconSize, MenuEntry, MenuItem, Side,
    carry::carries,
    floating_content, icon_button,
    kit::*,
    menu::{menu, menu_body},
    place::Beside,
    tooltip,
};

/// A tool of an [`action_bar`].
#[derive(Clone, PartialEq)]
pub struct Tool {
    /// Its name.
    pub name: String,
    /// Its picture.
    pub icon: Symbol,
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
            keys: Vec::new(),
            on: false,
            enabled: true,
            why: String::new(),
            family: Vec::new(),
            color: None,
            on_pick: Handler::new(move |()| on_pick()),
        }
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
            .keys(self.keys.join("+"))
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
            .map(|tool| tool.entry().checked(tool.on).into())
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
#[compost]
pub fn action_bar(
    groups: Vec<Vec<Tool>>,
    place: BarPlace,
    modifier: Option<Modifier>,
    margins: Option<Padding>,
    end: Option<RenderSlot>,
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
            let tools = shown[..count].iter().map(Vec::len).sum::<usize>() + more;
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
        layout(Placing {
            place,
            standing,
            margins,
        })
        .child(move || {
            let bar = bar(shown.clone(), more.clone(), place, standing);
            let Some(end) = end else { return };
            bar.end(move || {
                boxed()
                    .modifier(Modifier::new().on_layout_size_changed(move |size: PxSize| {
                        ending.set_if_changed([size.width.to_f32(), size.height.to_f32()]);
                    }))
                    .children_shared(end);
            });
        });
    })
    .modifier(modifier.unwrap_or_default());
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
    end: Option<RenderSlot>,
) {
    let upright = place.upright();
    // A bar's menus open into the view, away from the edge it stands at.
    let side = match place.at() {
        BarEdge::Bottom => Side::Above,
        BarEdge::Top | BarEdge::Free => Side::Below,
        BarEdge::Left => Side::Right,
        BarEdge::Right => Side::Left,
    };
    let tools = move || {
        grip(place, standing);
        for (at, group) in groups.iter().enumerate() {
            key(at, || {
                if at > 0 {
                    rule(upright);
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
        let ground = Modifier::new().floating(Floating::Bar);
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
/// with Down opens the family beside it. A hold may slide to one of them and let go there.
///
/// ## Parameters
///
/// - `tool` — the tool.
/// - `modifier` — layout around it.
/// - `side` — where the family opens, above unless said otherwise.
#[compost]
pub fn tool_button(tool: Tool, modifier: Option<Modifier>, side: Option<Side>) {
    let side = side.unwrap_or(Side::Above);
    let holds = tool.family.len() > 1;
    let open = remember(|| false);
    let under = remember(|| None::<usize>);
    let list = remember(|| None::<LayoutCoordinates>);
    let mut stands = modifier.unwrap_or_default();
    if holds {
        let now = remember(|| tool.clone());
        now.set_if_changed(tool.clone());
        stands = on_hold(stands, now, open, under, list).on_preview_key_event(move |event| {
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
            .size(IconSize::Tool)
            .keys(tool.keys.clone())
            .on(tool.on || open.get())
            .enabled(tool.enabled)
            .opens_menu(holds)
            .tint_optional(tool.color)
            .tip_side(side);
        if open.get() {
            let tool = tool.clone();
            popup(Beside::new(side, Along::Start, Dp(10.0).into()))
                .isolate_keyboard_input(true)
                .on_dismiss_request(move || open.set(false))
                .child(move || {
                    let seen =
                        Modifier::new().on_layout_coordinates(move |here: LayoutCoordinates| {
                            list.set(Some(here));
                        });
                    hold_menu(tool.clone(), move || open.set(false))
                        .modifier(seen)
                        .under_optional(under.get());
                });
        }
    });
}

/// Opens the family of what is held, and runs the one the pointer is let go over.
fn on_hold(
    stands: Modifier,
    tool: State<Tool>,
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
                    if over || event.is_cancelled() {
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
