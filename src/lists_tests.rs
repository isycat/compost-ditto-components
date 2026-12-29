//! Choosing, folding, dragging and editing in trees, lists and tables.

use std::{cell::RefCell, collections::HashSet, rc::Rc};

use compost_components::md3::{
    lazy_list::{LazyListState, lazy_column, remember_lazy_list_state},
    scrollable::ScrollBarBehavior,
};
use compost_ui::winit::keyboard::ModifiersState;

use crate::{
    ListItem, MenuItem, Moved, ScrollKind, Shared, TableColumn, TreeItem, button, context_menu,
    ditto_theme, item_list,
    kit::*,
    room::{Heard, Room, notes},
    scroll_hints,
    scroll_hints::barred,
    scrollbar, table, tree,
};

/// Rows are 32 high and 1 apart: a at 0, b at 33, c at 66, d at 99.
fn a_tree(chosen: &[&'static str]) -> (Room, Heard) {
    let (heard, says) = notes();
    let first: HashSet<&'static str> = chosen.iter().copied().collect();
    let room = Room::of(move || {
        let chosen = remember(|| first.clone());
        let items = vec![
            TreeItem::new("a", "Alpha").open(true),
            TreeItem::new("b", "Beta").level(1),
            TreeItem::new("c", "Gamma").level(1).open(false),
            TreeItem::new("d", "Delta"),
        ];
        let (opens, enters, renames, moves, chooses) = (
            says.clone(),
            says.clone(),
            says.clone(),
            says.clone(),
            says.clone(),
        );
        tree(items, chosen.get(), move |now: HashSet<&'static str>| {
            let mut names: Vec<_> = now.iter().copied().collect();
            names.sort_unstable();
            chooses(format!("chosen {}", names.join(" ")));
            chosen.set(now);
        })
        .on_open(move |(key, open)| opens(format!("{key} {open}")))
        .on_enter(move |key| enters(format!("enter {key}")))
        .on_rename(move |(key, name)| renames(format!("{key}={name}")))
        .on_move(move |moved: Moved<&'static str>| {
            let rows = moved.rows.join(" ");
            moves(format!("{rows} {:?} {}", moved.to.side, moved.to.at));
        });
    });
    (room, heard)
}

fn last(heard: &Heard) -> String {
    heard.borrow().last().cloned().unwrap_or_default()
}

fn moves(heard: &Heard) -> Vec<String> {
    let heard = heard.borrow();
    let moved = heard.iter().filter(|said| {
        ["Before", "Into", "After"]
            .iter()
            .any(|side| said.contains(side))
    });
    moved.cloned().collect()
}

#[test]
fn a_tree_is_walked_by_its_keys() {
    let (mut room, heard) = a_tree(&[]);
    room.click(100.0, 43.0);
    assert_eq!(last(&heard), "chosen b");
    room.key(NamedKey::ArrowDown);
    assert_eq!(last(&heard), "chosen c");
    room.key(NamedKey::ArrowRight);
    assert_eq!(last(&heard), "c true");
    room.key(NamedKey::ArrowLeft);
    assert_eq!(last(&heard), "chosen a");
    room.holding(ModifiersState::SHIFT, |room| room.key(NamedKey::ArrowDown));
    assert_eq!(last(&heard), "chosen a b");
    room.letter("d");
    assert_eq!(last(&heard), "chosen d");
    room.key(NamedKey::Enter);
    assert_eq!(last(&heard), "enter d");
}

#[test]
fn f2_renames_where_it_stands() {
    let (mut room, heard) = a_tree(&[]);
    room.click(100.0, 43.0);
    room.key(NamedKey::F2);
    room.typed("Bore");
    room.key(NamedKey::Enter);
    assert_eq!(last(&heard), "b=Bore");
    room.key(NamedKey::ArrowDown);
    assert_eq!(last(&heard), "chosen c");
}

#[test]
fn a_row_is_dragged_beside_another_or_into_it() {
    let (mut room, heard) = a_tree(&[]);
    room.drag([100.0, 115.0], [100.0, 36.0]);
    assert_eq!(moves(&heard), ["d Before b"]);
    room.drag([100.0, 115.0], [100.0, 82.0]);
    assert_eq!(moves(&heard)[1..], ["d Into c"]);
}

#[test]
fn a_row_never_goes_into_itself_and_escape_puts_it_back() {
    let (mut room, heard) = a_tree(&[]);
    room.drag([100.0, 14.0], [100.0, 43.0]);
    room.carry([100.0, 115.0], [100.0, 36.0]);
    room.key(NamedKey::Escape);
    room.let_go(100.0, 36.0);
    assert!(moves(&heard).is_empty());
}

#[test]
fn chosen_rows_are_dragged_together() {
    let (mut room, heard) = a_tree(&["b", "c"]);
    room.drag([100.0, 49.0], [100.0, 128.0]);
    assert_eq!(moves(&heard), ["b c After d"]);
}

#[test]
fn a_press_on_empty_space_clears_and_ctrl_adds() {
    let (mut room, heard) = a_tree(&[]);
    room.click(100.0, 14.0);
    room.holding(ModifiersState::CONTROL, |room| room.click(100.0, 101.0));
    assert_eq!(last(&heard), "chosen a d");
}

#[test]
fn an_eye_hides_its_row() {
    let (heard, says) = notes();
    let mut room = Room::of(move || {
        let says = says.clone();
        let items = ["a", "b", "c"].map(|key| TreeItem::new(key, key).hidden(false));
        tree(items.to_vec(), HashSet::new(), |_| {}).on_hide(
            move |(keys, hidden): (HashSet<&'static str>, bool)| {
                let keys: Vec<_> = keys.into_iter().collect();
                says(format!("{} {hidden}", keys.join(" ")));
            },
        );
    });
    room.click(384.0, 14.0);
    assert_eq!(*heard.borrow(), ["a true"]);
}

#[test]
fn inline_details_unfold_while_picked_and_fold_as_it_is_pressed_again() {
    let (heard, says) = notes();
    let mut room = Room::keyed(400, 500, move || {
        let picked = remember(|| false);
        let says = says.clone();
        column()
            .modifier(Modifier::new().fill_max_size())
            .children(move || {
                let (outside, picks, inside) = (says.clone(), says.clone(), says.clone());
                button("Outside", move || outside("outside".to_owned()));
                let item = ListItem::new("one", "Preview").settings(move || {
                    let inside = inside.clone();
                    button("Inside", move || inside("inside".to_owned()));
                });
                let selection = if picked.get() {
                    Shared::Same("one")
                } else {
                    Shared::Mixed
                };
                item_list(vec![item], selection, move |key: Option<&'static str>| {
                    picked.set(key.is_some());
                    if key.is_none() {
                        picks("closed".to_owned());
                    }
                });
            });
    });
    room.click_on("Preview");
    room.click_on("Inside");
    room.click_on("Outside");
    assert_eq!(*heard.borrow(), ["inside", "outside"]);
    assert!(room.says("Inside"));
    room.click_on("Preview");
    assert_eq!(heard.borrow().last().unwrap(), "closed");
    assert!(!room.says("Inside"));
}

#[test]
fn items_are_switched_and_picked_apart() {
    let (heard, says) = notes();
    let mut room = Room::of(move || {
        let on = remember(|| true);
        let (picks, removes, switches) = (says.clone(), says.clone(), says.clone());
        let items = vec![ListItem::new("m", "Mirror").on(on.get())];
        item_list(items, Shared::Mixed, move |key: Option<&'static str>| {
            picks(format!("picked {key:?}"));
        })
        .on_switch(move |(_, now)| {
            on.set(now);
            switches(format!("on {now}"));
        })
        .on_remove(move |key| removes(format!("removed {key}")));
    });
    room.click_on("Remove Mirror");
    let [x, y] = room.middle("Remove Mirror");
    room.click(x - 40.0, y);
    room.click(40.0, y);
    let heard = heard.borrow();
    assert_eq!(*heard, ["removed m", "on false", "picked Some(\"m\")"]);
}

#[derive(Clone, PartialEq)]
struct Card(&'static str, i32);

#[test]
fn a_cell_is_edited_and_enter_goes_down() {
    let (heard, says) = notes();
    let now = Rc::new(RefCell::new(HashSet::new()));
    let shown = now.clone();
    let mut room = Room::of(move || {
        let chosen = remember(HashSet::<&'static str>::new);
        *shown.borrow_mut() = chosen.get();
        let (names, costs) = (says.clone(), says.clone());
        let columns = vec![
            TableColumn::new("name", "name", |card: &Card| card.0.to_owned())
                .on_edit(move |_, typed| names(typed)),
            TableColumn::new("cost", "cost", |card: &Card| card.1.to_string())
                .on_edit(move |_, typed| costs(typed)),
        ];
        let rows = vec![Card("Tide", 10), Card("Ember", 9)];
        table(rows, columns, |card: Card| card.0)
            .chosen(chosen.get())
            .on_choose(move |now| chosen.set(now));
    });
    // The head is 24 high and each row 32.
    room.click(40.0, 38.0);
    room.key(NamedKey::Enter);
    room.typed("Tidal");
    room.key(NamedKey::Tab);
    room.typed("11");
    room.key(NamedKey::Enter);
    assert_eq!(*heard.borrow(), ["Tidal", "11"]);
    assert_eq!(*now.borrow(), HashSet::from(["Ember"]));
}

#[test]
fn the_lane_of_a_scrollbar_goes_where_it_is_pressed() {
    let seen = Rc::new(RefCell::new(None));
    let kept = seen.clone();
    let mut room = Room::sized(400, 290, move || {
        let list = remember_lazy_list_state();
        *kept.borrow_mut() = Some(list);
        row().children(move || {
            let rows = (0..100).map(|at| TreeItem::new(at, format!("Row {at}")));
            tree(rows.collect(), HashSet::new(), |_| {})
                .modifier(Modifier::new().weight(1.0))
                .lazy(list);
            scrollbar(list);
        });
    });
    room.click(394.0, 285.0);
    room.ui.frames(3);
    let list = seen.borrow().expect("a list");
    let shown = room.ui.run(|| list.visible_items());
    let (first, last) = (shown[0].index, shown[shown.len() - 1].index);
    assert!(first > 80 && last == 99, "{first} {last}");
}

/// A plain press is told besides, at once where nothing can be dragged; one with Ctrl or another button is not.
#[test]
fn a_press_is_heard_once_and_only_without_ctrl_or_shift() {
    let (heard, says) = notes();
    let mut room = Room::of(move || {
        let chosen = remember(HashSet::new);
        let items = [
            ("a", "Alpha"),
            ("b", "Beta"),
            ("c", "Gamma"),
            ("d", "Delta"),
        ]
        .map(|(key, name)| TreeItem::new(key, name));
        let (presses, chooses) = (says.clone(), says.clone());
        tree(
            items.to_vec(),
            chosen.get(),
            move |now: HashSet<&'static str>| {
                let mut names: Vec<_> = now.iter().copied().collect();
                names.sort_unstable();
                chooses(format!("chosen {}", names.join(" ")));
                chosen.set(now);
            },
        )
        .on_press(move |key| presses(format!("press {key}")));
    });
    let [x, y] = room.middle("Beta");
    room.press(x, y);
    assert_eq!(*heard.borrow(), ["chosen b", "press b"]);
    room.let_go(x, y);
    room.key(NamedKey::ArrowDown);
    room.holding(ModifiersState::CONTROL, |room| room.click_on("Delta"));
    room.click_with(compost_ui::PressKeyEventType::Middle, x, y);
    assert_eq!(heard.borrow()[2..], ["chosen c", "chosen c d"]);
}

#[test]
fn the_program_says_whose_name_is_typed() {
    let kept = Rc::new(RefCell::new(None));
    let keeps = kept.clone();
    let (heard, says) = notes();
    let mut room = Room::of(move || {
        let (chosen, naming) = (remember(HashSet::new), remember(|| None::<&'static str>));
        *keeps.borrow_mut() = Some(naming);
        let items = vec![
            TreeItem::new("a", "Alpha").open(true),
            TreeItem::new("new", "").level(1).asks("Name it"),
            TreeItem::new("b", "Beta").level(1),
        ];
        let says = says.clone();
        tree(items, chosen.get(), move |now| chosen.set(now))
            .on_rename(move |(key, name)| says(format!("{key}={name}")))
            .on_naming(move |next| naming.set(next))
            .naming_optional(naming.get().map(Shared::Same))
            .files(true);
    });
    let naming = kept.borrow().expect("a state");
    let names = |naming: State<Option<&'static str>>, room: &mut Room| {
        naming.set(Some("new"));
        room.ui.frames(3);
    };
    room.click_on("Beta");
    room.key(NamedKey::F2);
    assert_eq!(naming.get(), None);
    names(naming, &mut room);
    assert!(room.says("Name it"));
    room.typed("Iota");
    room.key(NamedKey::Enter);
    assert_eq!(*heard.borrow(), ["new=Iota"]);
    assert_eq!(naming.get(), None);
    names(naming, &mut room);
    room.key(NamedKey::Escape);
    assert_eq!(naming.get(), None);
    assert_eq!(heard.borrow().len(), 1);
}

#[test]
fn a_row_cut_off_at_the_edge_comes_in_by_what_is_missing() {
    let kept = Rc::new(RefCell::new(None));
    let keeps = kept.clone();
    let mut room = Room::of(move || {
        let list = remember_lazy_list_state();
        *keeps.borrow_mut() = Some(list);
        boxed()
            .modifier(Modifier::new().height(Dp(320.0)))
            .children(move || {
                let chosen = remember(HashSet::new);
                let rows = (0..100).map(|at| TreeItem::new(at, format!("Row {at}")));
                tree(rows.collect(), chosen.get(), move |now| chosen.set(now)).lazy(list);
            });
    });
    let list = kept.borrow().expect("a list");
    let scrolled = || {
        let first = &list.visible_items()[0];
        first.index as f32 * 33.0 - first.offset
    };
    // Ten rows and nine gaps are 329 high: the tenth lacks its last 9.
    room.click(100.0, 310.0);
    room.wait(16);
    assert_eq!(scrolled(), 9.0);
    // By the keys the next is 32 and a gap further down, and clear of a fade of 40.
    room.key(NamedKey::ArrowDown);
    room.wait(16);
    assert_eq!(scrolled(), 9.0 + 33.0 + 40.0);
}

#[test]
fn what_is_long_has_a_bar_and_what_ends_soon_fades() {
    assert!(!barred(false, 300.0, 100.0, 10));
    assert!(barred(false, 301.0, 100.0, 10));
    assert!(barred(false, 250.0, 100.0, 201));
    // Back only under 2 heights.
    assert!(barred(true, 200.0, 100.0, 200));
    assert!(!barred(true, 199.0, 100.0, 200));
    // Nothing known yet: as it was.
    assert!(!barred(false, 900.0, 0.0, 900));
}

/// Rows 40 high in 200: 5 show at once.
struct Long {
    room: Room,
    heard: Heard,
    list: LazyListState,
    count: State<usize>,
}

impl Long {
    fn new(count: usize, touch: bool, kind: Option<ScrollKind>) -> Self {
        let (heard, says) = notes();
        let kept = Rc::new(RefCell::new(None));
        let keeps = kept.clone();
        let mut room = Room::of(move || {
            let (keeps, says) = (keeps.clone(), says.clone());
            ditto_theme(move || {
                let (list, count) = (remember_lazy_list_state(), remember(|| count));
                *keeps.borrow_mut() = Some((list, count));
                let says = says.clone();
                scroll_hints(list, move || {
                    let says = says.clone();
                    lazy_column()
                        .state(list)
                        .scrollbar_behavior(ScrollBarBehavior::Hidden)
                        .modifier(Modifier::new().fill_max_width())
                        .items(count.get(), move |at| {
                            let says = says.clone();
                            let look = Pressable::new(Shape::RECTANGLE);
                            let row = Modifier::new().fill_max_width().height(Dp(40.0));
                            boxed().modifier(pressable(row, look, move || says(at.to_string())));
                        });
                })
                .modifier(Modifier::new().fill_max_width().height(Dp(200.0)))
                .kind_optional(kind);
            })
            .touch(touch)
            .reduce_motion(true);
        });
        room.wait(300);
        let (list, count) = kept.borrow().expect("a list");
        Self {
            room,
            heard,
            list,
            count,
        }
    }

    /// Whether a press low at the right edge goes there, as where a bar is, or reaches the row, where none is.
    fn lane_takes_the_press(&mut self) -> bool {
        let (before, from) = (
            self.heard.borrow().len(),
            self.list.first_visible_item_index(),
        );
        self.room.press(394.0, 150.0);
        self.room.let_go(394.0, 150.0);
        let row_heard = self.heard.borrow().len() > before;
        let scrolled = self.list.first_visible_item_index() > from;
        assert_ne!(row_heard, scrolled);
        !row_heard
    }

    fn has(&mut self, count: usize) {
        self.list.scroll_to_item(0);
        self.count.set(count);
        self.room.ui.frames(3);
        self.room.wait(300);
        self.room.ui.frames(2);
    }
}

#[test]
fn a_list_opens_with_the_fade_or_the_bar_by_its_length() {
    assert!(!Long::new(12, false, None).lane_takes_the_press());
    assert!(Long::new(40, false, None).lane_takes_the_press());
    // A finger scrolls anywhere.
    assert!(!Long::new(40, true, None).lane_takes_the_press());
}

#[test]
fn an_app_fixes_the_fade_or_the_bar() {
    assert!(Long::new(12, false, Some(ScrollKind::Bar)).lane_takes_the_press());
    assert!(!Long::new(40, false, Some(ScrollKind::Fade)).lane_takes_the_press());
}

#[test]
fn a_growing_list_takes_the_bar_only_once_no_one_scrolls() {
    let mut long = Long::new(12, false, None);
    long.room.move_to(100.0, 100.0);
    long.room.press(100.0, 100.0);
    long.has(40);
    long.room.let_go(100.0, 100.0);
    assert!(!long.lane_takes_the_press(), "held still");
    long.room.wait(300);
    assert!(long.lane_takes_the_press(), "at rest");
    // Shorter again, but not under 2 heights: the bar stays.
    long.has(12);
    assert!(long.lane_takes_the_press(), "12 rows, the bar kept");
    long.has(9);
    assert!(!long.lane_takes_the_press(), "9 rows");
}

#[test]
fn a_rows_cross_shows_under_the_pointer_and_takes_only_that_row_out() {
    let (heard, says) = notes();
    let mut room = Room::of(move || {
        let (removes, chooses) = (says.clone(), says.clone());
        let rows = vec![
            TreeItem::new("a", "Alpha"),
            TreeItem::new("b", "Beta").on_remove(move || removes("remove b".into())),
        ];
        tree(rows, HashSet::new(), move |_| chooses("chosen".into()));
    });
    assert!(!room.says("Remove Beta"));
    let [x, y] = room.middle("Alpha");
    room.move_to(x, y);
    room.ui.frames(1);
    assert!(!room.says("Remove Alpha"));
    let [x, y] = room.middle("Beta");
    room.move_to(x, y);
    room.ui.frames(1);
    room.click_on("Remove Beta");
    assert_eq!(*heard.borrow(), ["remove b"]);
}

/// On a wide touch screen: the buttons that come under a pointer are on the chosen row, and a long press is a right press.
#[test]
fn a_finger_reaches_what_a_mouse_does() {
    let (heard, says) = notes();
    let mut room = Room::of(move || {
        let (around, asked) = (says.clone(), says.clone());
        context_menu(
            move || {
                around("around".into());
                vec![]
            },
            move || {
                let chosen = remember(HashSet::new);
                let rows = [("a", "Alpha"), ("b", "Beta")]
                    .map(|(key, name)| TreeItem::new(key, name).on_remove(|| {}).hidden(false))
                    .to_vec();
                let asked = asked.clone();
                tree(rows, chosen.get(), move |now| chosen.set(now)).menu(move |key: &str| {
                    asked(key.to_owned());
                    vec![MenuItem::new(format!("Rename {key}"), || {}).into()]
                });
            },
        );
    });
    let beta = room.middle("Beta");
    room.finger_down(beta);
    room.finger_up();
    assert!(room.says("Hide Beta") && room.says("Remove Beta"));
    assert!(!room.says("Hide Alpha"));
    let alpha = room.middle("Alpha");
    room.finger_down(alpha);
    room.wait(600);
    room.finger_up();
    assert!(room.says("Rename a"));
    assert_eq!(*heard.borrow(), ["a"], "only the row's own menu");
    room.key(NamedKey::Escape);
    assert!(!room.says("Rename a"));
    assert!(room.says("Hide Alpha") && !room.says("Hide Beta"));
}

#[test]
fn a_finger_that_rests_on_a_button_opens_its_menu_and_does_not_press_it() {
    let (heard, says) = notes();
    let mut room = Room::of(move || {
        let says = says.clone();
        let copy = || vec![MenuItem::new("Copy", || {}).into()];
        context_menu(copy, move || {
            let says = says.clone();
            button("Send", move || says("sent".into()));
        });
    });
    let [x, y] = room.middle("Send");
    room.finger_down([x, y]);
    room.finger_to([x + 60.0, y]);
    room.wait(800);
    room.finger_up();
    assert!(!room.says("Copy"));
    heard.borrow_mut().clear();
    room.finger_down([x, y]);
    room.wait(600);
    room.finger_up();
    assert!(room.says("Copy"));
    assert!(heard.borrow().is_empty());
}

/// It is what presses that counts, not the size the parts have.
#[test]
fn a_finger_carries_a_row_once_it_has_rested_and_scrolls_before() {
    let (mut room, heard) = a_tree(&[]);
    let (beta, below) = (room.middle("Beta"), room.middle("Delta"));
    let end = [below[0], below[1] + 12.0];
    room.finger_down(beta);
    room.finger_to(end);
    room.finger_up();
    assert_eq!(moves(&heard), [""; 0]);
    room.finger_down(beta);
    room.wait(300);
    room.finger_to(end);
    room.finger_up();
    room.wait(400);
    assert_eq!(moves(&heard), ["b After d"]);
}

#[test]
fn a_rows_lock_locks_without_choosing_and_one_press_on_the_row_still_chooses() {
    let (heard, says) = notes();
    let mut room = Room::of(move || {
        let locked = remember(|| false);
        let (locks, chooses) = (says.clone(), says.clone());
        let row = TreeItem::new("a", "Alpha")
            .locked(locked.get())
            .on_lock(move |to| {
                locked.set(to);
                locks(format!("locked {to}"));
            });
        tree(
            vec![row],
            HashSet::new(),
            move |now: HashSet<&'static str>| {
                chooses(format!("chosen {}", now.len()));
            },
        );
    });
    room.click_on("Lock Alpha");
    room.click_on("Alpha");
    room.click_on("Unlock Alpha");
    assert_eq!(*heard.borrow(), ["locked true", "chosen 1", "locked false"]);
}

#[test]
fn a_row_that_can_be_locked_shows_its_eye_without_the_pointer_too() {
    let room = Room::of(|| {
        let rows = vec![
            TreeItem::new("a", "Alpha").hidden(false),
            TreeItem::new("b", "Beta").locked(false).hidden(false),
        ];
        tree(rows, HashSet::new(), |_| {});
    });
    assert!(room.labelled("Hide Alpha").is_none());
    assert!(room.labelled("Hide Beta").is_some());
}
