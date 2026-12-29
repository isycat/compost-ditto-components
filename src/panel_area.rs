//! The panels over a view.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
};

use compost_foundation::{
    modifier::LayoutId,
    pointer_gestures::{TapHandlers, detect_double_tap_gestures},
};
use compost_ui::{
    AxisConstraint, ComputedData, Constraint, DownRequirement, FloatRect, LayoutCoordinates,
    LayoutPolicy, LayoutResult, MeasurementError, PointerEventPass, PointerInputScope,
    PressKeyEventType, Px, PxPosition,
    layout::{MeasureScope, MeasuredChild, layout},
    modifier::{CursorModifierExt as _, FocusModifierExt as _},
    winit::window::CursorIcon,
};

use crate::{
    Edge, Escapes, MenuEntry, MenuItem,
    carry::carries,
    graph::density,
    kit::*,
    panel::{panel_frame, panel_name, panel_title, with_rename},
    popover,
    press::words_pressable,
};

/// One of the panels a [`panel_area`] places: a [`panel`](crate::panel()) by its key, under which its place is kept.
#[derive(Clone, PartialEq)]
pub struct PanelSpec {
    /// What its place is kept under.
    pub key: String,
    /// What its heading says.
    pub title: String,
    /// Hears a new title, typed in the heading: F2 in the panel begins that, and Rename in the heading's menu.
    pub on_rename: Option<Handler<String>>,
    /// Stands before its title.
    pub icon: Option<Symbol>,
    /// For an icon whose colour says its kind, as in a tree; without, the quiet ink.
    pub icon_color: Option<Color>,
    /// At most two small icon buttons in its heading.
    pub actions: Option<Handler>,
    /// The program's own entries, over what every panel's heading can do.
    pub menu: Option<Handler<(), Vec<MenuEntry>>>,
    /// It shows one named thing: its menu is that thing's own, and stands alone.
    pub named: bool,
    /// False for a list or table that scrolls by itself.
    pub scrolls: bool,
    /// What it holds.
    pub content: Handler,
}

impl PanelSpec {
    /// A panel that scrolls what it holds.
    pub fn new(
        key: impl Into<String>,
        title: impl Into<String>,
        content: impl Fn() + 'static,
    ) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            on_rename: None,
            icon: None,
            icon_color: None,
            actions: None,
            menu: None,
            named: false,
            scrolls: true,
            content: Handler::new(move |()| content()),
        }
    }

    /// Lets its title be typed anew in the heading, by F2 or from its menu.
    pub fn on_rename(self, renames: impl Fn(String) + 'static) -> Self {
        Self {
            on_rename: Some(Handler::new(renames)),
            ..self
        }
    }

    /// Puts a picture before its title.
    pub fn icon_color(self, color: Color) -> Self {
        Self {
            icon_color: Some(color),
            ..self
        }
    }

    /// Its icon.
    pub fn icon(self, icon: Symbol) -> Self {
        Self {
            icon: Some(icon),
            ..self
        }
    }

    /// Puts at most two small icon buttons in its heading.
    pub fn actions(self, actions: impl Fn() + 'static) -> Self {
        Self {
            actions: Some(Handler::new(move |()| actions())),
            ..self
        }
    }

    /// Puts the program's own entries over what every panel's heading can do.
    pub fn menu(self, menu: impl Fn() -> Vec<MenuEntry> + 'static) -> Self {
        Self {
            menu: Some(Handler::new(move |()| menu())),
            ..self
        }
    }

    /// Says that it shows one named thing, whose own menu stands alone.
    pub fn named(self, named: bool) -> Self {
        Self { named, ..self }
    }

    /// Leaves the scrolling to what it holds.
    pub fn scrolls(self, scrolls: bool) -> Self {
        Self { scrolls, ..self }
    }
}

/// Panels that share one place, as tabs in one heading.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Slot {
    pub keys: Vec<String>,
    pub side: Edge,
    /// Where it floats, in dp.
    pub at: Option<[f32; 2]>,
    pub folded: bool,
    pub height: Option<f32>,
    /// The one that shows.
    pub front: String,
}

impl Slot {
    fn of(key: &str, side: Edge) -> Self {
        Self {
            keys: vec![key.to_owned()],
            side,
            at: None,
            folded: false,
            height: None,
            front: key.to_owned(),
        }
    }

    fn has(&self, key: &str) -> bool {
        self.keys.iter().any(|one| one == key)
    }

    /// With only these keys; none where that leaves no panel.
    fn keeping(&self, keeps: impl Fn(&String) -> bool) -> Option<Self> {
        let keys: Vec<String> = self.keys.iter().filter(|key| keeps(key)).cloned().collect();
        let first = keys.first()?;
        let front = if keys.contains(&self.front) {
            &self.front
        } else {
            first
        };
        Some(Self {
            front: front.clone(),
            keys,
            ..self.clone()
        })
    }
}

/// Where a panel carried by its heading would come to if it were let go.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Landing {
    /// In the column at a side, before the slot of a panel, or last.
    Beside(Edge, Option<String>),
    Onto(String),
    Free([f32; 2]),
}

/// Every panel's place, and how wide the columns stand where that was changed.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Placed {
    pub slots: Vec<Slot>,
    pub widths: HashMap<Edge, f32>,
}

impl Placed {
    pub(crate) fn first(left: &[&str], right: &[&str], folded: &[&str]) -> Self {
        let side = |keys: &[&str], side: Edge| -> Vec<Slot> {
            (keys.iter())
                .map(|key| Slot {
                    folded: folded.contains(key),
                    ..Slot::of(key, side)
                })
                .collect()
        };
        Self {
            slots: [side(left, Edge::Left), side(right, Edge::Right)].concat(),
            widths: HashMap::new(),
        }
    }

    pub(crate) fn saved(&self) -> String {
        let number =
            |value: Option<f32>| value.map_or_else(String::new, |value| format!("{value:?}"));
        let mut lines: Vec<String> = [Edge::Left, Edge::Right, Edge::Bottom]
            .iter()
            .filter_map(|side| Some((side, self.widths.get(side)?)))
            .map(|(side, width)| format!("width|{side:?}|{width:?}"))
            .collect();
        lines.extend(self.slots.iter().map(|slot| {
            let parts = [
                format!("{:?}", slot.side),
                number(slot.at.map(|at| at[0])),
                number(slot.at.map(|at| at[1])),
                slot.folded.to_string(),
                number(slot.height),
                slot.front.clone(),
                slot.keys.join(","),
            ];
            parts.join("|")
        }));
        lines.join("\n")
    }

    /// These places as `text` says, but for the panels it doesn't name and those it names that aren't among these.
    pub(crate) fn read(&self, text: &str) -> Self {
        let known = |key: &str| self.slots.iter().any(|slot| slot.has(key));
        let side_of = |name: &str| {
            [Edge::Left, Edge::Right, Edge::Bottom]
                .into_iter()
                .find(|side| format!("{side:?}") == name)
        };
        let mut read: Vec<Slot> = Vec::new();
        let mut widths = HashMap::new();
        for line in text.lines() {
            let parts: Vec<&str> = line.split('|').collect();
            let wide = parts[0] == "width";
            let Some(side) = parts.get(usize::from(wide)).and_then(|name| side_of(name)) else {
                continue;
            };
            let number = |at: usize| parts.get(at).and_then(|part| part.parse::<f32>().ok());
            if wide {
                if let Some(width) = number(2) {
                    widths.insert(side, width.clamp(LEAST, MOST));
                }
                continue;
            }
            if parts.len() != 7 {
                continue;
            }
            let keys: Vec<String> = (parts[6].split(','))
                .filter(|key| known(key) && !read.iter().any(|slot| slot.has(key)))
                .map(str::to_owned)
                .collect();
            let Some(first) = keys.first() else {
                continue;
            };
            let front = keys.iter().find(|key| *key == parts[5]).unwrap_or(first);
            read.push(Slot {
                front: front.clone(),
                side,
                at: number(1).zip(number(2)).map(|(x, y)| [x, y]),
                folded: parts[3] == "true",
                height: number(4),
                keys,
            });
        }
        let left = (self.slots.iter())
            .filter(|slot| !read.iter().any(|one| one.has(&slot.keys[0])))
            .cloned()
            .collect();
        Self {
            slots: [read, left].concat(),
            widths,
        }
    }

    /// Puts the panels of `keys`, all of one slot, where `landing` says.
    pub(crate) fn land(&mut self, keys: &[String], landing: &Landing) {
        let Some(from) = self.slots.iter().position(|slot| slot.has(&keys[0])) else {
            return;
        };
        let own = self.slots[from].clone();
        if matches!(landing, Landing::Onto(key) if own.has(key)) {
            return;
        }
        let mut left: Vec<Slot> = (self.slots.iter().enumerate())
            .filter_map(|(at, slot)| {
                if at == from {
                    slot.keeping(|key| !keys.contains(key))
                } else {
                    Some(slot.clone())
                }
            })
            .collect();
        let front = if keys.contains(&own.front) {
            own.front
        } else {
            keys[0].clone()
        };
        let moved = Slot {
            keys: keys.to_vec(),
            side: own.side,
            at: None,
            folded: own.folded,
            height: own.height,
            front: front.clone(),
        };
        match landing {
            Landing::Onto(key) => {
                for slot in left.iter_mut().filter(|slot| slot.has(key)) {
                    slot.keys.extend_from_slice(keys);
                    slot.front.clone_from(&front);
                }
            }
            Landing::Free(at) => left.push(Slot {
                at: Some(*at),
                ..moved
            }),
            Landing::Beside(side, before) => {
                let at = (before.as_ref())
                    .and_then(|before| left.iter().position(|slot| slot.has(before)))
                    .unwrap_or(left.len());
                left.insert(
                    at,
                    Slot {
                        side: *side,
                        ..moved
                    },
                );
            }
        }
        self.slots = left;
    }
}

const STANDARD: f32 = 288.0;
const LEAST: f32 = 220.0;
const MOST: f32 = 560.0;

/// Where a program's panels stand. A program keeps [`saved`](Self::saved) and hands it back at the next start, which
/// changes nothing about panels it doesn't name.
#[derive(Clone, Copy, PartialEq)]
pub struct PanelPlaces {
    first: State<Rc<Placed>>,
    /// How wide a column is until it is sized.
    wide: State<HashMap<Edge, f32>>,
    now: State<Placed>,
    hidden: State<bool>,
}

impl PanelPlaces {
    /// Keeps places for as long as what calls this stands: `left` and `right` at first, from the top, or as `saved`
    /// says.
    pub fn remember(left: &[&str], right: &[&str], saved: Option<&str>) -> Self {
        Self::remember_as(left, right, &[], &[], saved)
    }

    /// As [`remember`](Self::remember), with those of `folded` folded at first, and a column as wide as `wide` says
    /// until it is sized.
    pub fn remember_as(
        left: &[&str],
        right: &[&str],
        folded: &[&str],
        wide: &[(Edge, Dp)],
        saved: Option<&str>,
    ) -> Self {
        let first = remember(|| Rc::new(Placed::first(left, right, folded)));
        Self {
            first,
            wide: remember(|| {
                (wide.iter())
                    .map(|&(side, width)| (side, width.0 as f32))
                    .collect()
            }),
            now: remember(|| {
                let first = first.get();
                saved.map_or_else(|| (*first).clone(), |saved| first.read(saved))
            }),
            hidden: remember(|| false),
        }
    }

    /// Whether they are all hidden while the view needs the room.
    pub fn hidden(self) -> bool {
        self.hidden.get()
    }

    /// Hides them all while the view needs the room: Tab, in programs built round a view.
    pub fn hide(self, hidden: bool) {
        self.hidden.set_if_changed(hidden);
    }

    /// Everything about their places, as text to keep.
    pub fn saved(self) -> String {
        self.now.with(Placed::saved)
    }

    /// Puts every panel back where it was at first.
    pub fn put_back(self) {
        self.now.set((*self.first.get()).clone());
    }

    /// Opens the panel of `key` and brings it to the front of those it shares its place with.
    pub fn show(self, key: &str) {
        self.hide(false);
        self.change(key, |slot| {
            key.clone_into(&mut slot.front);
            slot.folded = false;
        });
    }

    /// How wide the column at `side` stands.
    pub fn width(self, side: Edge) -> Dp {
        let set = self.now.with(|now| now.widths.get(&side).copied());
        let first = || self.wide.with(|wide| wide.get(&side).copied());
        dp(set.or_else(first).unwrap_or(STANDARD))
    }

    /// Whether the column at `side` has any of `panels` in it now, folded or not, for what else lies over the view to
    /// keep clear of.
    pub fn docked(self, side: Edge, panels: &[&str]) -> bool {
        !self.hidden()
            && self.now.with(|now| {
                (now.slots.iter()).any(|slot| {
                    slot.side == side
                        && slot.at.is_none()
                        && panels.iter().any(|panel| slot.has(panel))
                })
            })
    }

    pub(crate) fn slots(self) -> Vec<Slot> {
        self.now.with(|now| now.slots.clone())
    }

    fn change(self, key: &str, to: impl Fn(&mut Slot)) {
        self.now.with_mut(|now| {
            now.slots
                .iter_mut()
                .filter(|slot| slot.has(key))
                .for_each(to);
        });
    }

    fn land(self, keys: &[String], landing: &Landing) {
        self.now.with_mut(|now| now.land(keys, landing));
    }

    fn widen(self, side: Edge, width: Option<f32>) {
        self.now.with_mut(|now| match width {
            Some(width) => now.widths.insert(side, width.clamp(LEAST, MOST)),
            None => now.widths.remove(&side),
        });
    }
}

/// What is carried now.
#[derive(Clone, PartialEq)]
struct Carried {
    keys: Vec<String>,
    whole: bool,
    /// How far it has gone.
    by: PxPosition,
    pointer: PxPosition,
    landing: Landing,
}

impl Carried {
    fn lifts(&self, slot: &Slot) -> bool {
        self.whole && slot.has(&self.keys[0])
    }
}

/// Where the panels are drawn, for a drag to find what it is over.
#[derive(Default)]
struct Bounds {
    slots: HashMap<String, FloatRect>,
    room: FloatRect,
}

type Drawn = Rc<RefCell<Bounds>>;

/// # panel_area
///
/// The panels over a view, which fills it: in a column at each side, 16 from the window's edge and 8 apart, or floating
/// where they were let go.
///
/// A column too tall for the window lets its last panel scroll. Dragging a heading moves the panel, its edge sizes it,
/// and what it can do is on a right press. Only panels that are given show, and the others keep their places.
///
/// ## Parameters
///
/// - `places` — keeps where they stand.
/// - `panels` — those that show.
/// - `modifier` — layout around it.
/// - `margins` — keep clear what lies along the window's edges: the status text below, a bar above. 16 unless said
///   otherwise.
/// - `one_off` — the [`one_off_panel`](crate::one_off_panel()) open now, on top of the right-hand column.
#[compost]
pub fn panel_area(
    places: PanelPlaces,
    panels: Vec<PanelSpec>,
    modifier: Option<Modifier>,
    margins: Option<Padding>,
    one_off: Option<RenderSlot>,
) {
    let bounds: Drawn = remember(Rc::default).get();
    let carried = remember(|| None::<Carried>);
    let asks = remember(HashMap::new);
    let slots = if places.hidden() {
        Vec::new()
    } else {
        places.slots()
    };
    let given = |key: &String| panels.iter().any(|panel| panel.key == *key);
    let shown: Rc<Vec<Slot>> = Rc::new(
        (slots.iter())
            .filter_map(|slot| slot.keeping(given))
            .collect(),
    );
    let area = Area {
        places,
        shown: shown.clone(),
        carried,
        bounds: bounds.clone(),
        asks,
        margins: margins.unwrap_or(Padding::all(Dp(16.0))),
    };
    layout(area)
        .modifier(modifier.unwrap_or_default())
        .child(move || {
            let held = carried.get();
            for slot in shown.iter() {
                let id = slot.keys[0].clone();
                let lifted = held.as_ref().is_some_and(|held| held.lifts(slot));
                let over = match (lifted, slot.at) {
                    (true, _) => 5.0,
                    (false, Some(_)) => 2.0,
                    (false, None) => 1.0,
                };
                let specs: Vec<PanelSpec> = (slot.keys.iter())
                    .filter_map(|key| panels.iter().find(|panel| panel.key == *key).cloned())
                    .collect();
                let (slot, bounds) = (slot.clone(), bounds.clone());
                key(id.clone(), || {
                    boxed()
                        .modifier(Modifier::new().z_index(over).layout_id(id))
                        .children(move || {
                            let (specs, bounds) = (specs.clone(), bounds.clone());
                            placed_panel(slot.clone(), specs, places, bounds.clone(), carried);
                            if !slot.folded {
                                sizers(slot.clone(), places, bounds);
                            }
                        });
                });
            }
            if let Some(one_off) = one_off {
                boxed()
                    .modifier(Modifier::new().z_index(3.0).layout_id(ONE_OFF))
                    .children(move || one_off.render());
            }
            if let Some(Landing::Beside(..)) = held.as_ref().map(|held| &held.landing) {
                boxed().modifier(
                    Modifier::new()
                        .layout_id(GAP)
                        .clip_shape(rounded(Dp(12.0)))
                        .background(Ditto::colors().primary.with_alpha(0.14)),
                );
            }
            if let Some(tab) = held.filter(|held| !held.whole) {
                let spec = panels.iter().find(|panel| panel.key == tab.keys[0]);
                let title = spec.map_or_else(String::new, |spec| spec.title.clone());
                boxed()
                    .modifier(Modifier::new().z_index(6.0).layout_id(TAB))
                    .children(move || {
                        let title = title.clone();
                        popover(move || {
                            panel_title(title.clone(), Modifier::new());
                        });
                    });
            }
        });
}

/// Lays the panels out.
#[derive(Clone)]
struct Area {
    places: PanelPlaces,
    shown: Rc<Vec<Slot>>,
    carried: State<Option<Carried>>,
    bounds: Drawn,
    /// How high each panel is where nothing holds it: what a short one leaves goes to those above it.
    asks: State<HashMap<String, i32>>,
    margins: Padding,
}

impl PartialEq for Area {
    fn eq(&self, other: &Self) -> bool {
        self.places == other.places
            && self.shown == other.shown
            && self.carried == other.carried
            && self.margins == other.margins
    }
}

/// What a column and the floating panels are laid out in.
struct Laying<'a, 'b> {
    area: &'a Area,
    held: Option<Carried>,
    scope: &'a mut MeasureScope<'b>,
    children: HashMap<String, MeasuredChildOf>,
    result: LayoutResult,
    left: i32,
    top: i32,
    right: i32,
    foot: i32,
    lanes: i32,
    drawn: HashMap<String, FloatRect>,
}

type MeasuredChildOf = compost_ui::layout::LayoutChild;

fn dp(side: f32) -> Dp {
    Dp(f64::from(side))
}

fn px(side: f32) -> i32 {
    dp(side).to_px().0
}

fn exactly(side: i32) -> AxisConstraint {
    AxisConstraint::exact(Px(side))
}

fn between(least: i32, most: i32) -> AxisConstraint {
    AxisConstraint::new(Px(least), Some(Px(most)))
}

impl Laying<'_, '_> {
    fn child(
        &mut self,
        id: &str,
        within: &Constraint,
    ) -> Result<Option<(MeasuredChild, i32)>, MeasurementError> {
        let Some(child) = self.children.get(id) else {
            return Ok(None);
        };
        let measured = child.measure(self.scope, within)?;
        let tall = measured.size().height.0;
        Ok(Some((measured, tall)))
    }

    fn wide(&self, side: Edge) -> i32 {
        self.area
            .places
            .width(side)
            .to_px()
            .0
            .min(self.lanes.max(0))
    }

    fn put(&mut self, child: &MeasuredChild, x: i32, y: i32) {
        self.result
            .place_child(*child, PxPosition::new(Px(x), Px(y)));
    }

    fn gap(&mut self, x: i32, y: &mut i32, lane: i32) -> Result<(), MeasurementError> {
        let tall = px(HEADING);
        if let Some((gap, _)) = self.child(GAP, &Constraint::new(exactly(lane), exactly(tall)))? {
            self.put(&gap, x, *y);
        }
        *y += tall + px(BETWEEN);
        Ok(())
    }

    /// Lays `slot` out here, or as far from here as it was carried, and says how tall it is and whether it was.
    fn slot(
        &mut self,
        slot: &Slot,
        [x, y]: [i32; 2],
        lane: i32,
        room: i32,
    ) -> Result<(i32, bool), MeasurementError> {
        let id = &slot.keys[0];
        let asked = (slot.height.filter(|_| !slot.folded)).map(|height| px(height).min(room));
        let down = between(asked.unwrap_or(0), asked.unwrap_or(room));
        let Some((panel, tall)) = self.child(id, &Constraint::new(exactly(lane), down))? else {
            return Ok((0, false));
        };
        let by = self.held.as_ref().filter(|held| held.lifts(slot));
        let by = by.map(|held| held.by);
        if let Some(by) = by {
            self.put(&panel, x + by.x.round() as i32, y + by.y.round() as i32);
        } else {
            let at = FloatRect {
                x: x as f32,
                y: y as f32,
                width: lane as f32,
                height: tall as f32,
            };
            self.drawn.insert(id.clone(), at);
            self.put(&panel, x, y);
        }
        Ok((tall, by.is_some()))
    }

    fn column(&mut self, side: Edge) -> Result<(), MeasurementError> {
        let (shown, asks) = (self.area.shown.clone(), self.area.asks);
        let slots: Vec<&Slot> = (shown.iter())
            .filter(|slot| slot.side == side && slot.at.is_none())
            .collect();
        let (lane, apart) = (self.wide(side), px(BETWEEN));
        let x = if side == Edge::Left {
            self.left
        } else {
            self.right - lane
        };
        let mut y = self.top;
        if side == Edge::Right {
            let within = Constraint::new(exactly(lane), between(0, (self.foot - y).max(0)));
            if let Some((panel, tall)) = self.child(ONE_OFF, &within)? {
                self.put(&panel, x, y);
                y += tall + apart;
            }
        }
        let landing = self.held.as_ref().map(|held| held.landing.clone());
        let gap = match landing {
            Some(Landing::Beside(to, before)) if to == side => Some(before),
            _ => None,
        };
        let goes_before = |slot: &Slot| {
            let before = gap.as_ref().and_then(Option::as_ref);
            before.is_some_and(|before| slot.has(before))
        };
        for (at, slot) in slots.iter().enumerate() {
            if goes_before(slot) {
                self.gap(x, &mut y, lane)?;
            }
            // Each takes what it asks for as long as those after it keep enough to be read; so the last one scrolls.
            let after: i32 = (slots[at + 1..].iter())
                .map(|slot| {
                    let least = px(LEAST_HEIGHT);
                    let asked = asks.with(|asks| asks.get(&slot.keys[0]).copied());
                    let keeps = if slot.folded {
                        px(HEADING)
                    } else {
                        least.min(asked.unwrap_or(least))
                    };
                    keeps + apart
                })
                .sum();
            let room = (self.foot - y - after).max(px(HEADING));
            let (tall, lifted) = self.slot(slot, [x, y], lane, room)?;
            if !slot.folded {
                let id = &slot.keys[0];
                let asked = asks.with(|asks| asks.get(id).copied());
                if tall < room {
                    if asked != Some(tall) {
                        asks.with_mut(|asks| asks.insert(id.clone(), tall));
                    }
                } else if asked.is_some_and(|asked| tall > asked) {
                    asks.with_mut(|asks| asks.remove(id));
                }
            }
            if !lifted {
                y += tall + apart;
            }
        }
        if gap.is_some() && !slots.iter().any(|slot| goes_before(slot)) {
            self.gap(x, &mut y, lane)?;
        }
        Ok(())
    }
}

impl LayoutPolicy for Area {
    fn measure(&self, scope: &mut MeasureScope<'_>) -> Result<LayoutResult, MeasurementError> {
        let most = scope.parent_constraint();
        let (width, height) = (most.width(), most.height());
        let size = ComputedData {
            width: width.max.unwrap_or(width.min),
            height: height.max.unwrap_or(height.min),
        };
        let (width, height) = (size.width.0, size.height.0);
        let mut children = HashMap::new();
        for child in scope.children() {
            if let Some(LayoutId(id)) = child.parent_data::<LayoutId>(scope) {
                children.insert(id.to_string(), child);
            }
        }
        let margins = self.margins;
        let [left, top, right, foot] =
            [margins.left, margins.top, margins.right, margins.bottom].map(|side| side.to_px().0);
        let mut laying = Laying {
            area: self,
            held: self.carried.get(),
            scope,
            children,
            result: LayoutResult::new(size),
            left,
            top,
            right: width - right,
            foot: height - foot,
            lanes: width - left - right,
            drawn: HashMap::new(),
        };
        laying.column(Edge::Left)?;
        laying.column(Edge::Right)?;
        for slot in self.shown.iter() {
            let Some([x, y]) = slot.at else {
                continue;
            };
            let lane = laying.wide(slot.side);
            // Kept where its heading can be reached, however small the window has become.
            let x = px(x).clamp(0, (width - lane).max(0));
            let y = px(y).clamp(0, (height - px(HEADING)).max(0));
            let room = (height - y).max(px(HEADING));
            laying.slot(slot, [x, y], lane, room)?;
        }
        let pointer = laying.held.as_ref().map(|held| held.pointer);
        if let (Some((tab, _)), Some(at)) = (laying.child(TAB, &Constraint::NONE)?, pointer) {
            let beside = px(8.0);
            laying.put(
                &tab,
                at.x.round() as i32 + beside,
                at.y.round() as i32 + beside,
            );
        }
        let Laying { drawn, result, .. } = laying;
        let mut bounds = self.bounds.borrow_mut();
        bounds.room = FloatRect {
            x: 0.0,
            y: 0.0,
            width: width as f32,
            height: height as f32,
        };
        // What is lifted stays where it was taken from.
        (bounds.slots).retain(|id, _| self.shown.iter().any(|slot| slot.keys[0] == *id));
        bounds.slots.extend(drawn);
        Ok(result)
    }
}

/// How the headings of a slot carry its panels.
#[derive(Clone)]
struct Carrying {
    id: String,
    places: PanelPlaces,
    bounds: Drawn,
    carried: State<Option<Carried>>,
    /// Kept here as well as told: letting go may come before the last move has been drawn.
    held: State<Option<Carried>>,
    escapes: Escapes,
}

impl Carrying {
    fn carry(&self, keys: &[String], whole: bool, by: PxPosition, pointer: PxPosition) {
        let bounds = self.bounds.borrow();
        let Some(from) = bounds.slots.get(&self.id) else {
            return;
        };
        let panel = FloatRect {
            x: from.x + by.x,
            y: from.y + by.y,
            ..*from
        };
        let landing = landing_of(
            keys,
            whole.then_some(panel),
            pointer,
            &self.places.slots(),
            &bounds,
        );
        let now = Carried {
            keys: keys.to_vec(),
            whole,
            by,
            pointer,
            landing,
        };
        self.held.set(Some(now.clone()));
        self.carried.set(Some(now));
    }

    fn handles(
        &self,
        under: Modifier,
        keys: Vec<String>,
        whole: bool,
        origin: impl Fn() -> f32 + Clone + 'static,
    ) -> Modifier {
        let own = self.clone();
        under.pointer_input((keys.clone(), whole, self.id.clone()), move |scope| {
            let (own, keys, origin) = (own.clone(), keys.clone(), origin.clone());
            let ends = own.clone();
            let escapes = own.escapes.clone();
            let on_move = move |by: PxPosition, press: PxPosition| {
                let corner = own
                    .bounds
                    .borrow()
                    .slots
                    .get(&own.id)
                    .map(|at| [at.x, at.y]);
                let [x, y] = corner.unwrap_or([0.0, 0.0]);
                let from = PxPosition::from_f32_xy(x + origin(), y);
                own.carry(&keys, whole, by, from + press + by);
            };
            let on_end = move |kept: bool| {
                let at = ends.held.get();
                ends.held.set(None);
                if let Some(at) = at.filter(|_| kept) {
                    ends.places.land(&at.keys, &at.landing);
                }
                ends.carried.set(None);
            };
            carries(scope, escapes, !whole, false, on_move, on_end)
        })
    }
}

#[compost]
fn placed_panel(
    slot: Slot,
    specs: Vec<PanelSpec>,
    places: PanelPlaces,
    #[prop(skip_eq)] bounds: Drawn,
    carried: State<Option<Carried>>,
) {
    let front = (specs.iter()).find(|spec| spec.key == slot.front);
    let Some(front) = front.or(specs.first()).cloned() else {
        return;
    };
    let carrying = Carrying {
        id: slot.keys[0].clone(),
        places,
        bounds: bounds.clone(),
        carried,
        held: remember(|| None),
        escapes: Escapes::current(),
    };
    let naming = remember_with_key(front.key.clone(), || false);
    let renames = specs.len() == 1 && front.on_rename.is_some();
    let headed = carrying.handles(Modifier::new(), slot.keys.clone(), true, || 0.0);
    let (words, now, spec) = (Ditto::words(), slot.clone(), front.clone());
    let menu = move || {
        let key = spec.key.clone();
        let folds = {
            let key = key.clone();
            move || places.change(&key, |slot| slot.folded = !slot.folded)
        };
        let lands = |name: String, landing: Landing| {
            let key = key.clone();
            let lands = move || places.land(std::slice::from_ref(&key), &landing);
            MenuEntry::from(MenuItem::new(name, lands))
        };
        let folded = if now.folded {
            words.open()
        } else {
            words.fold()
        };
        let mut every = vec![MenuItem::new(folded, folds).into()];
        if now.at.is_some() || now.side != Edge::Left {
            every.push(lands(words.dock_left(), Landing::Beside(Edge::Left, None)));
        }
        if now.at.is_some() || now.side != Edge::Right {
            every.push(lands(
                words.dock_right(),
                Landing::Beside(Edge::Right, None),
            ));
        }
        if now.at.is_none() {
            let (key, id, bounds) = (key.clone(), now.keys[0].clone(), bounds.clone());
            let away = if now.side == Edge::Left { 24.0 } else { -24.0 };
            let floats = move || {
                let from = bounds
                    .borrow()
                    .slots
                    .get(&id)
                    .copied()
                    .unwrap_or(FloatRect::ZERO);
                let at = [from.x / density() + away, from.y / density() + 24.0];
                places.land(std::slice::from_ref(&key), &Landing::Free(at));
            };
            every.push(MenuItem::new(words.float(), floats).into());
        }
        let own = spec
            .menu
            .as_ref()
            .map_or_else(Vec::new, |menu| menu.call(()));
        let own = if renames {
            with_rename(own, &words.rename(), move || naming.set(true))
        } else {
            own
        };
        if own.is_empty() {
            every
        } else if spec.named {
            own
        } else {
            [own, vec![MenuEntry::Line], every].concat()
        }
    };
    let (key_of, scrolls, content) = (front.key.clone(), front.scrolls, front.content.clone());
    let actions = front.actions.clone();
    let (shown, before, before_ink) = (front.key.clone(), front.icon, front.icon_color);
    let mut stands = Modifier::new().fill_max_width();
    if renames {
        stands = stands.on_key_event(move |event| {
            let begins = event.is(NamedKey::F2) && event.is_key_down() && !naming.get();
            if begins {
                naming.set(true);
            }
            begins
        });
    }
    panel_frame(
        front.title.clone(),
        move || {
            if let [lone] = &specs[..] {
                if let Some(before) = before {
                    icon(before)
                        .modifier(Modifier::new().padding(Padding::new(
                            Dp::ZERO,
                            Dp::ZERO,
                            Dp(6.0),
                            Dp::ZERO,
                        )))
                        .size(Ditto::sizes().small_icon)
                        .tint(before_ink.unwrap_or_else(Ditto::quiet_ink));
                }
                panel_name(lone.title.clone(), naming, Modifier::new().weight(1.0))
                    .on_rename_optional(lone.on_rename.clone());
                return;
            }
            let (specs, shown, carrying) = (specs.clone(), shown.clone(), carrying.clone());
            row()
                .modifier(Modifier::new().weight(1.0))
                .item_spacing(Dp(12.0))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    for spec in &specs {
                        key(spec.key.clone(), || {
                            let x = remember(|| 0.0);
                            let placed = Modifier::new()
                                .weight_with_fill(1.0, false)
                                .on_layout_coordinates(move |here: LayoutCoordinates| {
                                    if let Some(parent) = here.parent_layout_coordinates() {
                                        let at = parent.local_position_of(here, PxPosition::ZERO);
                                        x.set_if_changed(at.x);
                                    }
                                });
                            let own = vec![spec.key.clone()];
                            let carried = carrying.handles(placed, own, false, move || x.get());
                            let look = Pressable::new(rounded(Dp(4.0)));
                            let to = spec.key.clone();
                            let fronts = move || {
                                // The tab in front folds the panel, as its heading does; another comes to the front, open.
                                places.change(&to, |slot| {
                                    slot.folded = slot.front == to && !slot.folded;
                                    slot.front.clone_from(&to);
                                });
                            };
                            panel_title(spec.title.clone(), words_pressable(carried, look, fronts))
                                .quiet(spec.key != shown);
                        });
                    }
                });
        },
        move || content.call(()),
    )
    .modifier(stands)
    .folded(slot.folded)
    .on_fold(move |fold: bool| places.change(&key_of, |slot| slot.folded = fold))
    .headed(headed)
    .actions(move || {
        if let Some(actions) = &actions {
            actions.call(());
        }
    })
    .menu(menu)
    .scrolls(scrolls);
}

/// The free edge, which makes its column wider, and the bottom, which gives the panel a height of its own until a
/// double press.
#[compost]
fn sizers(slot: Slot, places: PanelPlaces, #[prop(skip_eq)] bounds: Drawn) {
    let id = slot.keys[0].clone();
    let side = slot.side;
    let (inner, sign) = if side == Edge::Right && slot.at.is_none() {
        (Alignment::CenterStart, -1.0)
    } else {
        (Alignment::CenterEnd, 1.0)
    };
    boxed()
        .modifier(Modifier::new().match_parent_size())
        .children(move || {
            let from = Rc::new(Cell::new(0.0));
            let across = Modifier::new()
                .align(inner)
                .width(Dp(6.0))
                .fill_max_height()
                .hover_cursor_icon(CursorIcon::EwResize);
            let across = resets((side, sign as i32), across, move || {
                places.widen(side, None)
            });
            let across = across.pointer_input((side, sign as i32), move |scope| {
                let from = from.clone();
                dragged(scope, move |first, by| {
                    if first {
                        from.set(places.width(side).0 as f32);
                    }
                    places.widen(side, Some(from.get() + by.x / density() * sign));
                })
            });
            boxed().modifier(across);
            let from = Rc::new(Cell::new(0.0));
            let down = Modifier::new()
                .align(Alignment::BottomCenter)
                .height(Dp(6.0))
                .fill_max_width()
                .hover_cursor_icon(CursorIcon::NsResize);
            let of = id.clone();
            let down = resets(id.clone(), down, move || {
                places.change(&of, |slot| slot.height = None);
            });
            let (of, bounds) = (id.clone(), bounds.clone());
            let down = down.pointer_input(id.clone(), move |scope| {
                let (of, bounds, from) = (of.clone(), bounds.clone(), from.clone());
                dragged(scope, move |first, by| {
                    if first {
                        let tall = bounds.borrow().slots.get(&of).map_or(0.0, |at| at.height);
                        from.set(tall / density());
                    }
                    let tall = (from.get() + by.y / density()).max(HEADING * 2.0);
                    places.change(&of, |slot| slot.height = Some(tall));
                })
            });
            boxed().modifier(down);
        });
}

/// Hears a double press on an edge that sizes.
fn resets<K: PartialEq + Clone + 'static>(
    key: K,
    under: Modifier,
    on_reset: impl Fn() + 'static,
) -> Modifier {
    let double = CallbackWith::new(move |_| on_reset());
    under.pointer_input(key, move |mut scope| async move {
        let taps = TapHandlers {
            on_double_tap: Some(double),
            ..TapHandlers::default()
        };
        detect_double_tap_gestures(&mut scope, taps).await;
    })
}

/// Hears how far a drag has gone since it began, and whether this is its first move.
async fn dragged(mut scope: PointerInputScope, on_drag: impl Fn(bool, PxPosition) + 'static) {
    let on_drag = &on_drag;
    scope
        .await_each_gesture(|mut scope| async move {
            let (pass, left) = (PointerEventPass::Main, PressKeyEventType::Left);
            let wanted = DownRequirement::Any;
            let Some(down) = scope.await_first_down(pass, Some(left), wanted).await else {
                return;
            };
            let mut by = PxPosition::ZERO;
            scope
                .drag(&down, |change| {
                    let first = by == PxPosition::ZERO;
                    by = by + change.position_change;
                    change.consume();
                    on_drag(first, by);
                })
                .await;
        })
        .await;
}

/// Where what is carried would come to: a tab of the panel whose heading `pointer` is over; a place in the column whose
/// edge of the room `panel` is within 48 of, or whose panels the pointer is among; or right there, floating.
///
/// `panel` is where the whole panel is held, and none when a tab is.
fn landing_of(
    keys: &[String],
    panel: Option<FloatRect>,
    pointer: PxPosition,
    slots: &[Slot],
    drawn: &Bounds,
) -> Landing {
    let near = NEAR * density();
    let heading = HEADING * density();
    let others: Vec<(&Slot, FloatRect)> = (slots.iter())
        .filter(|slot| panel.is_none() || slot.keys != keys)
        .filter_map(|slot| {
            let at = slot.keys.iter().find_map(|key| drawn.slots.get(key))?;
            Some((slot, *at))
        })
        .collect();
    let over = |at: &FloatRect| (at.x..=at.x + at.width).contains(&pointer.x);
    let onto = (others.iter())
        .filter(|(slot, _)| !keys.iter().any(|key| slot.has(key)))
        .find(|(_, at)| over(at) && (at.y..=at.y + heading).contains(&pointer.y));
    if let Some((slot, _)) = onto {
        return Landing::Onto(slot.keys[0].clone());
    }
    let docked = |side: Edge| {
        (others.iter()).filter(move |(slot, _)| slot.side == side && slot.at.is_none())
    };
    let among = |side: Edge| docked(side).any(|(_, at)| over(at));
    let (first, last) = panel.map_or((pointer.x, pointer.x), |at| (at.x, at.x + at.width));
    let room = drawn.room.x + drawn.room.width;
    let side = if first <= near {
        Edge::Left
    } else if last >= room - near {
        Edge::Right
    } else if among(Edge::Left) {
        Edge::Left
    } else if among(Edge::Right) {
        Edge::Right
    } else {
        let at = panel.map_or([pointer.x, pointer.y], |at| [at.x, at.y]);
        return Landing::Free(at.map(|side| side / density()));
    };
    let before = docked(side).find(|(_, at)| at.y + at.height / 2.0 > pointer.y);
    Landing::Beside(side, before.map(|(slot, _)| slot.keys[0].clone()))
}

/// How near a side a heading dragged there docks.
const NEAR: f32 = 48.0;
const BETWEEN: f32 = 8.0;
const HEADING: f32 = 36.0;
const LEAST_HEIGHT: f32 = 120.0;
const ONE_OFF: &str = "\0one-off";
const GAP: &str = "\0gap";
const TAB: &str = "\0tab";
