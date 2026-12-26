//! Rulers and the timeline, used with a pointer and keys.

use std::{collections::HashSet, rc::Rc};

use compost_ui::{PxPosition, winit::keyboard::ModifiersState};

use crate::{
    Guide, GuideActions, Key, Measure, Moment, TimelineActions, TimelineLook, Track,
    kit::*,
    room::{Heard, Room},
    rulers, timeline,
};

struct Guides(Heard);

impl GuideActions for Guides {
    fn on_add(&self, upright: bool, at: f64) {
        let how = if upright { "upright" } else { "level" };
        self.0.borrow_mut().push(format!("add {how} {at}"));
    }
    fn on_move(&self, guide: &Guide, to: f64) {
        self.0.borrow_mut().push(format!("move {} {to}", guide.key));
    }
    fn on_remove(&self, guide: &Guide) {
        self.0.borrow_mut().push(format!("remove {}", guide.key));
    }
}

/// 0,0 of the page is 100,100 into the view, at 2 pixels to a millimetre; an upright guide stands at 50.
fn a_page() -> (Room, Heard) {
    a_page_at(100.0)
}

fn a_page_at(x: f32) -> (Room, Heard) {
    let heard = Heard::default();
    let guides: Rc<dyn GuideActions> = Rc::new(Guides(heard.clone()));
    let room = Room::keyed(600, 400, move || {
        let origin = PxPosition::from_f32_xy(x, 100.0);
        rulers(origin, 2.0, Measure::MILLIMETRES)
            .guides(vec![Guide::new("g", true, 50.0)])
            .on_guides(guides.clone());
    });
    (room, heard)
}

#[test]
fn a_guide_is_dragged_out_of_either_ruler() {
    let (mut room, heard) = a_page();
    room.drag([300.0, 10.0], [320.0, 200.0]);
    room.drag([40.0, 300.0], [180.0, 310.0]);
    assert_eq!(*heard.borrow(), ["add level 50", "add upright 40"]);
}

#[test]
fn a_guide_moves_and_goes_back_into_its_ruler() {
    let (mut room, heard) = a_page();
    room.drag([200.0, 250.0], [240.0, 260.0]);
    assert_eq!(*heard.borrow(), ["move g 70"]);
    room.drag([200.0, 250.0], [10.0, 250.0]);
    assert_eq!(heard.borrow()[1..], ["remove g"]);
}

#[test]
fn with_the_page_out_of_sight_the_ruler_stays_at_the_views_edge() {
    let (mut room, heard) = a_page_at(-40.0);
    room.drag([10.0, 300.0], [180.0, 310.0]);
    assert_eq!(*heard.borrow(), ["add upright 110"]);
}

#[test]
fn a_guide_dropped_on_its_ruler_is_none() {
    let (mut room, heard) = a_page();
    room.drag([300.0, 10.0], [330.0, 30.0]);
    assert!(heard.borrow().is_empty(), "{heard:?}");
}

#[test]
fn escape_puts_a_guide_back() {
    let (mut room, heard) = a_page();
    room.carry([200.0, 250.0], [240.0, 250.0]);
    room.key(NamedKey::Escape);
    room.let_go(240.0, 250.0);
    assert!(heard.borrow().is_empty(), "{heard:?}");
}

#[test]
fn a_double_press_types_where_a_guide_is() {
    let (mut room, _) = a_page();
    assert!(!room.says("Guide"));
    room.double_click(200.0, 250.0);
    assert!(room.says("Guide"));
}

struct Moments(Heard);

impl Moments {
    fn say(&self, words: String) {
        self.0.borrow_mut().push(words);
    }
}

fn joined(keys: HashSet<Key>) -> String {
    let mut keys: Vec<String> = keys.iter().map(Key::to_string).collect();
    keys.sort();
    keys.concat()
}

impl TimelineActions for Moments {
    fn on_scrub(&self, to: f64) {
        self.say(format!("scrub {to}"));
    }
    fn on_play(&self) {
        self.say("play".into());
    }
    fn on_start(&self) {
        self.say("start".into());
    }
    fn on_choose(&self, moments: HashSet<Key>) {
        self.say(format!("choose {}", joined(moments)));
    }
    fn on_move(&self, moments: HashSet<Key>, by: f64) {
        self.say(format!("move {} {by}", joined(moments)));
    }
    fn on_stretch(&self, _: HashSet<Key>, from: f64, by: f64) {
        self.say(format!("stretch from {from} by {by}"));
    }
}

/// 10 pixels to a frame from 100 across; a at 10, b at 20 on the first track, a clip c from 5 to 15 on the second.
fn a_timeline(chosen: &[&str]) -> (Room, Heard) {
    let heard = Heard::default();
    let actions: Rc<dyn TimelineActions> = Rc::new(Moments(heard.clone()));
    let chosen: HashSet<Key> = chosen.iter().map(|key| Key::from(*key)).collect();
    let room = Room::keyed(600, 400, move || {
        let one = vec![Moment::new("a", 10.0), Moment::new("b", 20.0)];
        let two = vec![Moment::new("c", 5.0).until(15.0)];
        let tracks = vec![Track::new(1, "One", one), Track::new(2, "Two", two)];
        let look = TimelineLook::remember(0.0, 10.0);
        timeline(tracks, || 30.0, 48.0, chosen.clone(), actions.clone()).look(look);
    });
    (room, heard)
}

fn at(frame: f32, track: usize) -> [f32; 2] {
    [100.0 + frame * 10.0, 20.0 + 28.0 * track as f32 + 14.0]
}

#[test]
fn the_ruler_scrubs_within_its_length() {
    let (mut room, heard) = a_timeline(&[]);
    room.press(150.0, 10.0);
    room.move_to(250.0, 10.0);
    room.move_to(595.0, 10.0);
    room.let_go(595.0, 10.0);
    heard.borrow_mut().dedup();
    assert_eq!(*heard.borrow(), ["scrub 5", "scrub 15", "scrub 48"]);
}

#[test]
fn a_moment_is_chosen_and_moved_onto_a_tick() {
    let (mut room, heard) = a_timeline(&[]);
    // To 14.3, within 6 of the tick at 14.
    room.drag(at(10.0, 0), at(14.3, 0));
    assert_eq!(*heard.borrow(), ["choose a", "move a 4"]);
}

#[test]
fn alt_lets_go_of_the_ticks() {
    let (mut room, heard) = a_timeline(&[]);
    room.holding(ModifiersState::ALT, |room| {
        room.drag(at(10.0, 0), at(14.3, 0));
    });
    let last = heard.borrow().last().cloned().unwrap_or_default();
    assert!(last.starts_with("move a 4.3"), "{last}");
}

#[test]
fn nothing_goes_before_the_start() {
    let (mut room, heard) = a_timeline(&[]);
    room.drag(at(8.0, 1), at(-20.0, 1));
    assert_eq!(heard.borrow()[1..], ["move c -5"]);
}

#[test]
fn a_box_chooses_what_it_touches() {
    let (mut room, heard) = a_timeline(&[]);
    room.drag(at(17.0, 0), at(12.0, 1));
    room.drag(at(25.0, 0), at(12.0, 1));
    assert_eq!(*heard.borrow(), ["choose c", "choose bc"]);
}

#[test]
fn the_edge_of_what_is_chosen_stretches_it() {
    let (mut room, heard) = a_timeline(&["a", "b"]);
    // The band's right edge, beside the moment itself, is held on the track below.
    room.drag(at(20.0, 1), at(30.0, 1));
    assert_eq!(*heard.borrow(), ["stretch from 10 by 2"]);
}

#[test]
fn space_plays_and_shift_space_goes_to_the_start() {
    let (mut room, heard) = a_timeline(&[]);
    room.click(150.0, 10.0);
    heard.borrow_mut().clear();
    room.key(NamedKey::Space);
    room.holding(ModifiersState::SHIFT, |room| room.key(NamedKey::Space));
    assert_eq!(*heard.borrow(), ["play", "start"]);
}
