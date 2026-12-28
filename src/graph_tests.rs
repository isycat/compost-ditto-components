//! Wiring and arranging nodes with a mouse. A at 0,0, B at 300,0 and C, wired to nothing, at 120,200.

use std::{cell::Cell, collections::HashSet, rc::Rc};

use compost_ui::{
    MOUSE_POINTER_ID, PressKeyEventType, PxPosition, winit::keyboard::ModifiersState,
};

use crate::{
    GraphActions, GraphLook, GraphNode, Key, MenuItem, NodeRow, NodeWork, Socket, SocketKind,
    SocketShape, Wire,
    kit::*,
    node_card, node_graph,
    room::{Heard, Kept, Room, takes_moves},
};

struct Graphs(Heard);

impl Graphs {
    fn say(&self, words: String) {
        self.0.borrow_mut().push(words);
    }
}

fn joined(keys: HashSet<Key>) -> String {
    let mut keys: Vec<String> = keys.iter().map(Key::to_string).collect();
    keys.sort();
    keys.concat()
}

impl GraphActions for Graphs {
    fn on_choose(&self, nodes: HashSet<Key>) {
        self.say(format!("choose {}", joined(nodes)));
    }
    fn on_move(&self, nodes: HashSet<Key>, by: PxPosition) {
        self.say(format!(
            "move {} {},{}",
            joined(nodes),
            by.x as i32,
            by.y as i32
        ));
    }
    fn on_wire(&self, wire: Wire, instead: Option<Wire>) {
        let (from, to) = (wire.from.node, wire.to);
        let instead = if instead.is_some() { " instead" } else { "" };
        self.say(format!("wire {from}{}.{}{instead}", to.node, to.row));
    }
    fn on_cut(&self, wires: Vec<Wire>) {
        self.say(format!("cut {}", wires.len()));
    }
    fn on_insert(&self, node: Key, _: Wire, _: PxPosition) {
        self.say(format!("insert {node}"));
    }
    fn on_take_out(&self, node: Key, _: PxPosition) {
        self.say(format!("out {node}"));
    }
    fn on_search(&self, at: PxPosition, from: Socket) {
        self.say(format!(
            "search {} {},{}",
            from.node, at.x as i32, at.y as i32
        ));
    }
    fn on_open(&self, node: Key) {
        self.say(format!("open {node}"));
    }
    fn on_add(&self, at: PxPosition, on: Option<Wire>, bend: bool) {
        let on = if on.is_some() { " on" } else { "" };
        let bend = if bend { " bend" } else { "" };
        self.say(format!("add {},{}{on}{bend}", at.x as i32, at.y as i32));
    }
    fn refuses(&self, _: &Socket, to: &Socket) -> Option<String> {
        (to.row == Key::from("pic")).then(|| "A number is no picture".into())
    }
    fn fits(&self, node: &Key, _: &Wire) -> bool {
        *node == Key::from("C")
    }
}

struct Shown {
    room: Room,
    heard: Heard,
    look: GraphLook,
}

impl Shown {
    fn last(&self) -> String {
        self.heard.borrow().last().cloned().unwrap_or_default()
    }
}

fn nodes() -> Vec<GraphNode> {
    let number = SocketKind::new("Number", Color::GREEN).shaped(SocketShape::Diamond);
    let picture = SocketKind::new("Picture", Color::BLUE);
    let out = NodeRow::output("out", "Out", &number);
    let into = NodeRow::input("in", "In", &number);
    let pic = NodeRow::input("pic", "Picture", &picture);
    let node =
        |name: &str, at, work, rows| GraphNode::new(name, name, at, work, rows).width(Dp(160.0));
    vec![
        node("A", [0.0, 0.0], NodeWork::Makes, vec![out.clone()]),
        node(
            "B",
            [300.0, 0.0],
            NodeWork::Changes,
            vec![into.clone(), pic],
        ),
        node("C", [120.0, 200.0], NodeWork::Maths, vec![into, out]),
    ]
}

fn a_graph(wired: bool) -> Shown {
    a_graph_in(wired, &[], Rc::default())
}

/// The graph in something that takes each movement for its own while it is `taken`.
fn a_graph_in(wired: bool, chosen: &[&str], taken: Rc<Cell<bool>>) -> Shown {
    let chosen: HashSet<Key> = chosen.iter().map(|&key| key.into()).collect();
    let heard = Heard::default();
    let actions: Rc<dyn GraphActions> = Rc::new(Graphs(heard.clone()));
    let look = Rc::new(Cell::new(None));
    let kept = look.clone();
    let room = Room::keyed(700, 500, move || {
        let look = GraphLook::remember_at(PxPosition::from_f32_xy(50.0, 50.0), 1.0);
        kept.set(Some(look));
        let wire = Wire::new(Socket::new("A", "out"), Socket::new("B", "in"));
        let wires = if wired { vec![wire] } else { Vec::new() };
        let taken = taken.clone();
        let around = takes_moves(Modifier::new().fill_max_size(), move || taken.get());
        node_graph(nodes(), wires, chosen.clone(), actions.clone())
            .modifier(around)
            .look(look)
            .menu(|(_, node, wire): (PxPosition, Option<Key>, Option<Wire>)| {
                let on = match (node, wire) {
                    (Some(node), _) => node.to_string(),
                    (None, Some(_)) => "wire".into(),
                    (None, None) => "ground".into(),
                };
                vec![MenuItem::new(format!("On {on}"), || {}).into()]
            })
            .socket_menu(|socket: Socket| {
                vec![MenuItem::new(format!("Socket {}", socket.node), || {}).into()]
            });
    });
    Shown {
        room,
        heard,
        look: look.get().expect("a look"),
    }
}

// The first row's socket is 50 under its node's corner; the canvas starts 50,50 into the view.
const OUT_A: [f32; 2] = [210.0, 100.0];
const IN_B: [f32; 2] = [350.0, 100.0];
const PIC_B: [f32; 2] = [350.0, 128.0];
const IN_C: [f32; 2] = [170.0, 300.0];

#[test]
fn a_wire_is_pulled_from_either_end() {
    let mut shown = a_graph(false);
    shown.room.drag(OUT_A, IN_B);
    shown.room.drag(IN_C, OUT_A);
    assert_eq!(*shown.heard.borrow(), ["wire AB.in", "wire AC.in"]);
}

#[test]
fn what_does_not_fit_is_refused_with_its_reason() {
    let mut shown = a_graph(false);
    shown.room.carry(OUT_A, PIC_B);
    shown.room.ui.frames(2);
    assert!(shown.room.says("A number is no picture"));
    shown.room.let_go(PIC_B[0], PIC_B[1]);
    assert!(!shown.room.says("A number is no picture"));
    assert!(shown.heard.borrow().is_empty(), "{:?}", shown.heard);
}

#[test]
fn empty_ground_searches_for_a_new_wire_and_cuts_an_old_one() {
    let mut shown = a_graph(true);
    shown.room.drag(OUT_A, [250.0, 200.0]);
    shown.room.drag(IN_B, [300.0, 200.0]);
    shown.room.drag(IN_B, IN_C);
    let said = ["search A 200,150", "cut 1", "wire AC.in instead"];
    assert_eq!(*shown.heard.borrow(), said);
}

#[test]
fn nodes_move_and_go_in_between() {
    let mut shown = a_graph(true);
    shown.room.drag([80.0, 60.0], [80.0, 260.0]);
    assert_eq!(*shown.heard.borrow(), ["choose A", "move A 0,200"]);
    shown.room.drag([200.0, 260.0], [230.0, 90.0]);
    assert_eq!(shown.last(), "insert C");
}

#[test]
fn alt_takes_out_shift_cuts_and_the_ground_chooses() {
    let mut shown = a_graph(true);
    shown.room.drag([20.0, 20.0], [400.0, 90.0]);
    assert_eq!(shown.last(), "choose AB");
    shown.room.holding(ModifiersState::SHIFT, |room| {
        room.drag([280.0, 60.0], [280.0, 160.0]);
    });
    assert_eq!(shown.last(), "cut 1");
    shown.room.holding(ModifiersState::ALT, |room| {
        room.drag([200.0, 260.0], [500.0, 300.0]);
    });
    assert_eq!(shown.last(), "out C");
}

#[test]
fn the_wheel_zooms_at_the_pointer_and_the_right_button_pans_or_asks() {
    let mut shown = a_graph(true);
    let (look, at) = (shown.look, PxPosition::from_f32_xy(300.0, 300.0));
    let under = shown.room.ui.run(|| look.on_canvas(at));
    shown.room.move_to(at.x, at.y);
    shown
        .room
        .ui
        .pointer_scroll(MOUSE_POINTER_ID, at, 0.0, 300.0);
    shown.room.ui.frames(1);
    let (zoom, now, before) = (shown.room.ui).run(|| (look.zoom(), look.on_canvas(at), look.pan()));
    assert!(zoom > 1.2, "{zoom}");
    assert!(now.distance_to(under) < 0.01);
    let right = PressKeyEventType::Right;
    shown.room.drag_with(right, [300.0, 400.0], [340.0, 430.0]);
    let went = shown.room.ui.run(|| look.pan()) - before;
    assert!(went.distance_to(PxPosition::from_f32_xy(40.0, 30.0)) < 1e-3);
    shown.room.ui.run(|| {
        look.zoom_at(PxPosition::ZERO, 1.0 / look.zoom());
        look.set_pan(PxPosition::from_f32_xy(50.0, 50.0));
    });
    shown.room.ui.frames(2);
    shown.room.click_with(right, 280.0, 101.0);
    assert!(shown.room.says("On wire"));
}

#[test]
fn everything_fits() {
    let mut shown = a_graph(true);
    let look = shown.look;
    let zoom = shown.room.ui.run(|| {
        look.fit(&nodes());
        look.zoom()
    });
    assert!((zoom - 1.0).abs() < 0.01, "{zoom}");
    assert!(shown.room.says("In"));
    shown.room.ui.run(|| look.zoom_at(PxPosition::ZERO, 0.2));
    shown.room.ui.frames(3);
    assert!(!shown.room.says("In"));
    assert!(shown.room.says("A"));
}

/// Neither moved, nor taken for a press that chooses A alone or nothing.
#[test]
fn what_is_around_takes_a_drag_or_a_press() {
    for from in [[80.0, 60.0], [20.0, 20.0], OUT_A] {
        for gone in [2.0, 40.0] {
            let taken = Rc::new(Cell::new(false));
            let mut shown = a_graph_in(true, &["A", "B"], taken.clone());
            let [x, y] = from;
            shown.room.press(x, y);
            shown.room.move_to(x + gone, y);
            taken.set(true);
            shown.room.move_to(x + 60.0, y);
            shown.room.let_go(x + 60.0, y);
            let heard = shown.heard.borrow();
            assert!(heard.is_empty(), "{from:?} after {gone}: {heard:?}");
        }
    }
}

#[test]
fn a_node_is_as_high_from_afar() {
    let far = Kept::new();
    let keeps = far.clone();
    let size = Rc::new(Cell::new(None));
    let sizes = size.clone();
    let mut room = Room::of(move || {
        let far = keeps.here(false);
        let number = SocketKind::new("Number", Color::GREEN);
        let rows = vec![NodeRow::output("out", "Out", &number)];
        let node = GraphNode::new("A", "A", [0.0, 0.0], NodeWork::Makes, rows)
            .trouble("Nothing reads it")
            .picture(|| {
                text("picture");
            });
        let sizes = sizes.clone();
        let hears = Modifier::new().on_layout_size_changed(move |size| sizes.set(Some(size)));
        node_card(node).modifier(hears).far(far.get());
    });
    let near = size.get();
    assert!(near.is_some() && room.says("picture"));
    far.set(&mut room, true);
    assert_eq!(size.get(), near);
    assert!(!room.says("picture"));
}

#[test]
fn a_node_says_how_much_room_its_names_have() {
    for names in [72.0, 130.0] {
        let room = Room::of(move || {
            let number = SocketKind::new("Number", Color::GREEN);
            let depth =
                NodeRow::input_with("depth", "Depth of what lets light through", &number, || {
                    text("field");
                });
            let node = GraphNode::new("A", "A", [0.0, 0.0], NodeWork::Makes, vec![depth])
                .width(Dp(240.0))
                .names(Dp(names));
            node_card(node);
        });
        assert_eq!(room.bounds("field").x0, 12.0 + names + 4.0);
    }
}

#[test]
fn a_second_press_opens_a_node_or_adds_one() {
    let mut shown = a_graph(true);
    shown.room.double_click(80.0, 60.0);
    assert_eq!(*shown.heard.borrow(), ["choose A", "open A"]);
    shown.room.double_click(20.0, 20.0);
    shown.room.double_click(280.0, 101.0);
    (shown.room).holding(ModifiersState::SHIFT, |room| {
        room.double_click(280.0, 101.0)
    });
    let added = ["add -30,-30", "add 230,51 on", "add 230,51 on bend"];
    assert_eq!(shown.heard.borrow()[2..], added);
}

#[test]
fn a_socket_has_a_menu_of_its_own() {
    let mut shown = a_graph(true);
    shown
        .room
        .click_with(PressKeyEventType::Right, IN_B[0], IN_B[1]);
    shown.room.ui.frames(2);
    assert!(shown.room.says("Socket B"));
}

#[test]
fn a_finger_chooses_moves_opens_and_rests_for_the_menu() {
    let mut shown = a_graph(true);
    let taps = |shown: &mut Shown, at: [f32; 2]| {
        shown.room.finger_down(at);
        shown.room.finger_up();
    };
    taps(&mut shown, [80.0, 60.0]);
    assert_eq!(shown.last(), "choose A");
    shown.room.wait(400);
    shown.room.finger_down([80.0, 60.0]);
    for down in [80.0, 110.0, 160.0] {
        shown.room.finger_to([80.0, down]);
    }
    shown.room.finger_up();
    assert_eq!(shown.last(), "move A 0,100");
    shown.room.wait(400);
    taps(&mut shown, [200.0, 260.0]);
    shown.room.wait(60);
    taps(&mut shown, [200.0, 260.0]);
    let last = shown.heard.borrow().len() - 2;
    assert_eq!(shown.heard.borrow()[last..], ["choose C", "open C"]);
    shown.room.wait(400);
    shown.room.finger_down([80.0, 60.0]);
    shown.room.wait(700);
    shown.room.finger_up();
    assert!(shown.room.says("On A"));
    assert_eq!(shown.last(), "open C");
}
