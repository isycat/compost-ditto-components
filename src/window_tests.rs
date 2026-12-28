//! Where panels and bars go when they are dragged, and what a held tool and a question do.

use std::{cell::RefCell, rc::Rc};

use compost_ui::PressKeyEventType;

use crate::{
    Answer, BarEdge, BarPlace, DittoIcons, Edge, MenuEntry, MenuItem, MenuPart, MenuSetting,
    PanelPlaces, PanelSpec, Pickable, Side, Tool, ToolStock, ViewBarGroup, action_bar, check_row,
    field, icon_button,
    kit::*,
    number_field, one_off_panel, panel_area,
    panel_area::{Landing, Placed, Slot},
    prompt,
    room::{Heard, Kept, Room, notes},
    select_field, snap_field, tool_button, view_bar,
};

type Says = Rc<dyn Fn(String)>;

fn shown(content: impl Fn(Says) + 'static) -> (Room, Heard) {
    let (heard, says) = notes();
    let says: Says = Rc::new(says);
    let room = Room::sized(1000, 700, move || content(says.clone()));
    (room, heard)
}

/// Panels a and b at the left and c at the right, each saying what it is.
fn panels() -> (Room, Rc<RefCell<Option<PanelPlaces>>>) {
    let kept = Rc::new(RefCell::new(None));
    let keeps = kept.clone();
    let room = Room::sized(1000, 700, move || {
        let places = PanelPlaces::remember(&["a", "b"], &["c"], None);
        *keeps.borrow_mut() = Some(places);
        let specs = ["a", "b", "c"].map(|key| {
            let content = move || {
                text(format!("In {key}"));
            };
            PanelSpec::new(key, format!("Panel {key}"), content)
        });
        panel_area(places, specs.to_vec());
    });
    (room, kept)
}

fn slot_of(places: &Rc<RefCell<Option<PanelPlaces>>>, key: &str) -> Slot {
    let slots = places.borrow().expect("a place").slots();
    let has = |slot: &Slot| slot.keys.iter().any(|one| one == key);
    slots.into_iter().find(has).expect("a slot")
}

#[test]
fn a_heading_dragged_to_the_other_side_docks_there() {
    let (mut room, places) = panels();
    room.drag([100.0, 34.0], [930.0, 600.0]);
    let slots = places.borrow().expect("a place").slots();
    let right = slots.iter().filter(|slot| slot.side == Edge::Right);
    let keys: Vec<&str> = right
        .flat_map(|slot| &slot.keys)
        .map(String::as_str)
        .collect();
    assert_eq!(keys, ["c", "a"]);
    assert!(room.middle("Panel a")[0] > 600.0);
}

#[test]
fn a_heading_let_go_in_the_middle_floats_there() {
    let (mut room, places) = panels();
    room.drag([100.0, 34.0], [500.0, 400.0]);
    let [x, y] = slot_of(&places, "a").at.expect("it floats");
    assert!((x - 416.0).abs() < 2.0, "{x}");
    assert!((y - 382.0).abs() < 2.0, "{y}");
}

#[test]
fn a_heading_let_go_on_another_joins_it_as_a_tab() {
    let (mut room, places) = panels();
    room.drag([100.0, 34.0], [750.0, 34.0]);
    assert_eq!(slot_of(&places, "a").keys, ["c", "a"]);
    assert!(room.says("In a"));
    room.click_on("Panel c");
    assert!(room.says("In c"));
}

#[test]
fn a_tab_is_dragged_out_of_its_heading() {
    let (mut room, places) = panels();
    room.drag([100.0, 34.0], [750.0, 34.0]);
    let tab = room.middle("Panel a");
    room.drag(tab, [500.0, 400.0]);
    let [x, y] = slot_of(&places, "a").at.expect("it floats");
    // The pointer counts from the row of tabs, which stands a little inside the heading.
    assert!(
        (x - 500.0).abs() < 13.0 && (y - 400.0).abs() < 10.0,
        "{x} {y}"
    );
    assert_eq!(slot_of(&places, "c").keys, ["c"]);
}

#[test]
fn an_edge_sizes_its_column_until_a_double_press() {
    let (mut room, places) = panels();
    let width = |places: &Rc<RefCell<Option<PanelPlaces>>>| {
        places.borrow().expect("a place").width(Edge::Left)
    };
    room.drag([301.0, 60.0], [341.0, 60.0]);
    assert_eq!(width(&places), Dp(328.0));
    room.double_click(341.0, 60.0);
    assert_eq!(width(&places), Dp(288.0));
}

#[test]
fn what_is_saved_comes_back_and_unknown_panels_are_left_out() {
    let first = Placed::first(&["a", "b"], &["c"], &[]);
    let mut places = first.clone();
    places.land(&["a".to_owned()], &Landing::Onto("c".to_owned()));
    places.land(&["b".to_owned()], &Landing::Free([40.0, 50.0]));
    assert_eq!(first.read(&places.saved()), places);
    let fewer = Placed::first(&["a"], &["d"], &[]).read(&places.saved());
    let mut keys: Vec<String> = (fewer.slots.into_iter())
        .flat_map(|slot| slot.keys)
        .collect();
    keys.sort();
    assert_eq!(keys, ["a", "d"]);
    assert_eq!(first.read("nonsense\nwidth|Left\n|||"), first);
}

fn tool(name: &'static str, says: &Says, as_what: &'static str) -> Tool {
    let says = says.clone();
    Tool::new(name, DittoIcons::EDIT, move || says(as_what.to_owned()))
}

#[test]
fn a_bar_dragged_by_its_grip_docks_at_the_nearest_edge() {
    let (mut room, heard) = shown(|says| {
        let place = BarPlace::remember(None);
        action_bar(
            vec![vec![tool("One", &says, "One"), tool("Two", &says, "Two")]],
            place,
        );
        let docked = place.at() == BarEdge::Left;
        let again = BarPlace::remember(Some("Left|0|0")).at() == BarEdge::Left;
        if docked && again && place.saved().starts_with("Left|") {
            says("docked".to_owned());
        }
    });
    let one = room
        .labelled("One")
        .expect("a tool")
        .bounds()
        .expect("a place");
    let grip = [one.x0 as f32 - 16.0, f64::midpoint(one.y0, one.y1) as f32];
    room.drag(grip, [20.0, 350.0]);
    assert!(heard.borrow().contains(&"docked".to_owned()));
    let bounds = |label: &str| {
        room.labelled(label)
            .expect("a tool")
            .bounds()
            .expect("a place")
    };
    assert!(
        bounds("Two").y0 > bounds("One").y1 - 1.0,
        "it stands upright"
    );
}

#[test]
fn a_bar_too_long_puts_its_last_groups_under_more() {
    let (mut room, _) = shown(|says| {
        boxed()
            .modifier(Modifier::new().width(Dp(200.0)).height(Dp(300.0)))
            .children(move || {
                let group = |one, other| vec![tool(one, &says, one), tool(other, &says, other)];
                let groups = vec![group("One", "Two"), group("Three", "Four")];
                action_bar(groups, BarPlace::remember(None));
            });
    });
    assert!(!room.says("Three"));
    room.click_on("More");
    assert!(room.says("Three"));
}

#[test]
fn a_held_tool_opens_its_family_and_sliding_picks_from_it() {
    let (mut room, heard) = shown(|says| {
        let family = ["Fillet", "Chamfer", "Draft"].map(|name| tool(name, &says, name));
        tool_button(tool("Fillet", &says, "button").family(family.to_vec())).side(Side::Below);
    });
    room.click_on("Fillet");
    assert_eq!(*heard.borrow(), ["button"]);
    let [x, y] = room.middle("Fillet");
    room.press(x, y);
    room.wait(400);
    let row = room.middle("Chamfer")[1];
    room.move_to(30.0, row);
    room.let_go(30.0, row);
    room.wait(200);
    assert_eq!(*heard.borrow(), ["button", "Chamfer"]);
    assert!(!room.says("Chamfer"));
}

#[test]
fn a_right_press_opens_the_family_and_picks_nothing() {
    let (mut room, heard) = shown(|says| {
        let family = ["Fillet", "Chamfer"].map(|name| tool(name, &says, name));
        tool_button(tool("Fillet", &says, "button").family(family.to_vec())).side(Side::Below);
    });
    let [x, y] = room.middle("Fillet");
    room.click_with(PressKeyEventType::Right, x, y);
    assert!(room.says("Chamfer"));
    assert!(heard.borrow().is_empty());
}

#[test]
fn a_question_is_answered_by_enter_and_escape() {
    for (pressed, said) in [(NamedKey::Enter, "Yes"), (NamedKey::Escape, "No")] {
        let (mut room, heard) = shown(|says| {
            let answers = ["No", "Yes"].map(|answer| {
                let says = says.clone();
                Answer::new(answer, move || says(answer.to_owned()))
            });
            prompt("Create link?", answers.to_vec());
        });
        room.wait(50);
        room.key(pressed);
        assert_eq!(*heard.borrow(), [said]);
    }
}

#[test]
fn a_one_off_panel_applies_by_enter_and_cancels_by_its_button() {
    let (mut room, heard) = shown(|says| {
        let cancels = says.clone();
        let content = || {
            field("x", |_| {}, "Name");
        };
        one_off_panel("Bevel", move || says("apply".to_owned()), content)
            .on_cancel(move || cancels("cancel".to_owned()));
    });
    room.click_on("x");
    room.key(NamedKey::Enter);
    room.click_on("Cancel");
    assert_eq!(heard.borrow().last().map(String::as_str), Some("cancel"));
}

#[test]
fn a_slow_second_press_on_a_headings_name_types_another() {
    let (heard, says) = notes();
    let kept = Rc::new(RefCell::new(None));
    let keeps = kept.clone();
    let mut room = Room::sized(1000, 700, move || {
        let places = PanelPlaces::remember(&["a"], &[], None);
        *keeps.borrow_mut() = Some(places);
        let cube = PanelSpec::new("a", "Cube", || {}).on_rename(says.clone());
        panel_area(places, vec![cube]);
    });
    room.wait(400);
    room.press(50.0, 34.0);
    room.let_go(50.0, 34.0);
    room.press(50.0, 34.0);
    room.let_go(50.0, 34.0);
    assert!(slot_of(&kept, "a").folded, "two quick presses fold it");
    assert_eq!(room.typed_in(), None);
    room.wait(2000);
    room.click_on("Cube");
    room.wait(600);
    room.click_on("Cube");
    room.wait(600);
    room.written_over("Crate");
    room.key(NamedKey::Enter);
    assert_eq!(*heard.borrow(), ["Crate"]);
    assert_eq!(room.typed_in(), None);
}

#[test]
fn a_one_off_panel_names_its_way_out() {
    let (mut room, heard) = shown(|says| {
        let leaves = says.clone();
        one_off_panel("Audit", move || says("mend".into()), || {})
            .on_cancel(move || leaves("leave".into()))
            .cancel("Close")
            .main("Mend");
    });
    room.click_on("Close");
    room.click_on("Mend");
    assert_eq!(*heard.borrow(), ["leave", "mend"]);
}

/// Panels a and b at the left and c at the right, c folded at first and its column 316 wide.
fn folded_places() -> (Room, PanelPlaces) {
    let kept = Rc::new(RefCell::new(None));
    let keeps = kept.clone();
    let room = Room::of(move || {
        let wide = [(Edge::Right, Dp(316.0))];
        let places = PanelPlaces::remember_as(&["a", "b"], &["c"], &["c"], &wide, None);
        *keeps.borrow_mut() = Some(places);
    });
    let places = kept.borrow().expect("places");
    (room, places)
}

#[test]
fn panels_may_start_folded_and_go_back_to_that() {
    let (_room, places) = folded_places();
    let folded = || {
        let slots = places.slots().into_iter();
        slots
            .filter(|slot| slot.folded)
            .flat_map(|slot| slot.keys)
            .collect::<Vec<_>>()
    };
    assert_eq!(places.width(Edge::Right), Dp(316.0));
    places.show("c");
    assert!(folded().is_empty());
    places.put_back();
    assert_eq!(folded(), ["c"]);
}

#[test]
fn a_side_is_taken_by_what_is_docked_there_alone() {
    let (mut room, places) = panels();
    let places = places.borrow().expect("a place");
    assert!(places.docked(Edge::Left, &["a"]));
    assert!(!places.docked(Edge::Right, &["a"]));
    room.drag([100.0, 34.0], [500.0, 400.0]);
    assert!(!places.docked(Edge::Left, &["a"]));
    assert!(places.docked(Edge::Left, &["b"]));
    places.hide(true);
    assert!(!places.docked(Edge::Left, &["b"]));
}

#[test]
fn short_panels_leave_their_room_to_the_ones_above() {
    let room = Room::sized(1000, 700, || {
        let tall = PanelSpec::new("a", "Panel a", || {
            boxed().modifier(Modifier::new().size(Dp(10.0), Dp(500.0)));
        });
        let short = ["b", "c"].map(|key| {
            PanelSpec::new(key, format!("Panel {key}"), move || {
                text(format!("In {key}"));
            })
        });
        let places = PanelPlaces::remember(&["a", "b", "c"], &[], None);
        panel_area(places, [vec![tall], short.to_vec()].concat());
    });
    assert!(room.bounds("Panel b").y0 > 500.0);
    assert!(room.bounds("In c").y1 < 700.0);
}

#[test]
fn a_blank_place_keeps_the_press_from_the_view() {
    let (mut room, heard) = shown(|says| {
        let under = pressable(
            Modifier::new().fill_max_size(),
            Pressable::new(Shape::RECTANGLE),
            move || says("under".into()),
        );
        boxed().modifier(under);
        let blank = PanelSpec::new("a", "Panel a", || {
            boxed().modifier(Modifier::new().size(Dp(10.0), Dp(200.0)));
        });
        panel_area(
            PanelPlaces::remember(&["a"], &[], None),
            vec![blank.scrolls(false)],
        );
    });
    room.click(150.0, 150.0);
    assert!(heard.borrow().is_empty());
    room.click(600.0, 150.0);
    assert_eq!(*heard.borrow(), ["under"]);
}

#[test]
fn a_tools_menu_opens_on_a_right_press_and_stays() {
    let (mut room, heard) = shown(|says| {
        let sets = says.clone();
        let entries = move || {
            let sets = sets.clone();
            vec![MenuItem::new("Invert", move || sets("invert".into())).into()]
        };
        tool_button(tool("Mask", &says, "Mask").menu(entries));
    });
    let [x, y] = room.middle("Mask");
    room.click_with(PressKeyEventType::Right, x, y);
    room.click_on("Invert");
    room.wait(200);
    assert_eq!(*heard.borrow(), ["invert"]);
    assert!(!room.says("Invert"));
}

#[test]
fn a_setting_in_a_menu_is_set_without_closing_it() {
    let (mut room, heard) = shown(|says| {
        let radius = remember(|| 24.0);
        let curve = remember(|| "Smooth");
        let sets = says.clone();
        let entries = move || -> Vec<MenuEntry> {
            let (removes, sizes, bends) = (sets.clone(), sets.clone(), sets.clone());
            let size = move || {
                let sizes = sizes.clone();
                let sets = move |to: f64| {
                    radius.set(to);
                    sizes(format!("radius {to}"));
                };
                number_field(radius.get(), sets, "Its radius");
            };
            let bend = move || {
                let bends = bends.clone();
                let names = ["Smooth", "Sharp"].map(|name| Pickable::new(name, name));
                let sets = move |to: &'static str| {
                    curve.set(to);
                    bends(to.to_owned());
                };
                select_field(names.to_vec(), curve.get(), sets, "Its falloff");
            };
            vec![
                MenuItem::new("Remove", move || removes("removed".into())).into(),
                MenuEntry::Setting(MenuSetting::new("Radius", size)),
                MenuEntry::Setting(MenuSetting::new("Falloff", bend)),
            ]
        };
        tool_button(tool("Move", &says, "Move").menu(entries)).side(Side::Below);
    });
    let [x, y] = room.middle("Move");
    room.click_with(PressKeyEventType::Right, x, y);
    room.click_on("Its falloff");
    room.click_on("Sharp");
    room.wait(200);
    assert_eq!(*heard.borrow(), ["Sharp"]);
    assert!(room.says("Remove"));
    room.click_on("Its radius");
    room.written_over("40");
    // The keys are the field's while it is typed in, not the menu's.
    room.key(NamedKey::Enter);
    assert_eq!(*heard.borrow(), ["Sharp", "radius 40"]);
    room.click_on("Remove");
    room.wait(200);
    assert_eq!(heard.borrow().last().map(String::as_str), Some("removed"));
    assert!(!room.says("Radius"));
}

#[test]
fn a_person_arranges_the_tools_of_a_stock_by_dragging() {
    let kept = Rc::new(RefCell::new(None));
    let keeps = kept.clone();
    let (mut room, heard) = shown(move |says| {
        let bar = remember(|| vec!["One", "Two", "Three"]);
        *keeps.borrow_mut() = Some(bar);
        let named = |name| tool(name, &says, name);
        let all = ["One", "Two", "Three", "Four", "Five"].into_iter();
        let rest = all.filter(|name| bar.with(|bar| !bar.contains(name)));
        let places = move |tool: Tool, before: Option<usize>| {
            bar.with_mut(|bar| {
                let from = bar.iter().position(|&name| name == tool.name);
                let name = from.map_or("Four", |from| bar.remove(from));
                if let Some(before) = before {
                    bar.insert(before, name);
                }
            });
        };
        let none = "All are on the bar";
        let stock = ToolStock::new(
            "More tools",
            rest.map(named).collect(),
            "Drop",
            none,
            places,
        )
        .menu(|| vec![MenuItem::new("Reset", || {}).into()]);
        let groups = vec![
            bar.get().into_iter().map(named).collect(),
            vec![named("Other")],
        ];
        action_bar(groups, BarPlace::remember(Some("Top|0|0"))).stock(stock);
    });
    let bar = kept.borrow().expect("a bar");
    let carried = |room: &mut Room, from: [f32; 2], over: [f32; 2], to: [f32; 2]| {
        room.wait(400);
        room.press(from[0], from[1]);
        room.move_to(over[0], over[1]);
        room.move_to(to[0], to[1]);
        room.let_go(to[0], to[1]);
        room.ui.frames(2);
    };
    let (one, two) = (room.middle("One"), room.middle("Two"));
    carried(&mut room, one, two, [two[0] + 6.0, two[1]]);
    assert_eq!(bar.get(), ["Two", "One", "Three"]);
    let (two, one) = (room.middle("Two"), room.middle("One"));
    let more = room.middle("More tools");
    carried(&mut room, two, one, more);
    assert_eq!(
        bar.get(),
        ["One", "Three"],
        "let go on More, it leaves the bar"
    );
    assert!(
        heard.borrow().is_empty(),
        "a tool that was carried was not pressed"
    );
    room.click_on("One");
    room.click_on("More tools");
    assert!(room.says("Reset"));
    let (four, three) = (room.bounds("Four"), room.middle("Three"));
    let from = [four.x0 as f32 + 8.0, room.middle("Four")[1]];
    carried(&mut room, from, three, [three[0] - 6.0, three[1]]);
    room.wait(200);
    assert_eq!(
        bar.get(),
        ["One", "Four", "Three"],
        "dragged out of More, it stands there"
    );
    assert!(!room.says("Reset"));
    assert_eq!(*heard.borrow(), ["One"]);
}

#[test]
fn a_programs_own_part_of_a_submenu_is_used_without_closing_it() {
    let (snow, on) = (Kept::new(), Kept::new());
    let keeps = (snow.clone(), on.clone());
    let (mut room, _) = shown(move |_| {
        let (snow, on) = (keeps.0.here(0.2), keeps.1.here(false));
        let part = MenuPart::new(move || {
            column().children(move || {
                check_row("Snowfall", on.get(), move |now| on.set(now));
                if on.get() {
                    number_field(snow.get(), move |now| snow.set(now), "Snow");
                }
            });
        });
        let view = Tool::new("View", DittoIcons::CLOSE, || {}).menu(move || -> Vec<MenuEntry> {
            let part = part.clone();
            let within = move || vec![part.clone().into()];
            vec![
                MenuItem::new("Season", || {}).submenu(within).into(),
                MenuItem::new("Stats", || {}).into(),
            ]
        });
        tool_button(view);
    });
    room.click_with(PressKeyEventType::Right, 14.0, 14.0);
    room.ui.frames(3);
    room.click_on("Season");
    room.ui.frames(3);
    room.click_on("Snowfall");
    assert!(on.get());
    room.click_on("Snow");
    room.written_over("0.5");
    room.key(NamedKey::Enter);
    assert_eq!(snow.get(), 0.5);
    assert!(room.says("Snowfall"));
}

#[test]
fn a_narrow_view_bar_puts_its_last_groups_into_one_menu() {
    let wide = Kept::new();
    let keeps = wide.clone();
    let (mut room, heard) = shown(move |says| {
        let wide = keeps.here(400.0);
        let group = |names: &'static [&'static str]| {
            let (listed, pressed) = (says.clone(), says.clone());
            let entries = move || {
                let item = |name: &'static str| {
                    let says = listed.clone();
                    MenuItem::new(name, move || says(name.to_owned())).into()
                };
                names.iter().copied().map(item).collect()
            };
            ViewBarGroup::new(entries, move || {
                for &name in names {
                    let says = pressed.clone();
                    icon_button(DittoIcons::EDIT, name, move || says(name.to_owned()));
                }
            })
        };
        let groups = vec![
            group(&["Move", "Turn"]),
            group(&["Snap"]),
            group(&["Brush"]),
        ];
        let place = Modifier::new().width(Dp(wide.get()));
        boxed().modifier(place).children(move || {
            view_bar(groups.clone()).end(|| {
                icon_button(DittoIcons::SEARCH, "Help", || {});
            });
        });
    });
    room.click_on("Brush");
    assert!(!room.says("More"));
    wide.set(&mut room, 176.0);
    assert!(!room.says("Brush"));
    assert!(room.says("Move") && room.says("Help"));
    room.click_on("More");
    room.ui.frames(3);
    room.click_on("Brush");
    assert_eq!(*heard.borrow(), ["Brush", "Brush"]);
}

#[test]
fn a_snap_field_turns_its_magnet_and_picks_its_step() {
    let (on, step) = (Kept::new(), Kept::new());
    let keeps = (on.clone(), step.clone());
    let (mut room, _) = shown(move |_| {
        let (on, step) = (keeps.0.here(false), keeps.1.here("1 m"));
        let steps = move || -> Vec<MenuEntry> {
            let entry = |of: &'static str| {
                let item = MenuItem::new(of, move || step.set(of));
                item.checked(of == step.get()).into()
            };
            ["1 m", "2 m"].map(entry).into()
        };
        let (magnet, symbol) = (DittoIcons::LINK, DittoIcons::EDIT);
        let turns = move |now| on.set(now);
        snap_field(
            magnet,
            symbol,
            step.get(),
            on.get(),
            turns,
            "Step",
            "Snap",
            steps,
        );
    });
    room.click_on("Snap");
    room.click_on("Step: 1 m");
    room.ui.frames(3);
    room.click_on("2 m");
    assert_eq!((on.get(), step.get()), (true, "2 m"));
    assert!(!room.says("1 m"));
}
