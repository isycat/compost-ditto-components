//! A window for tests, with something in it that is pressed, dragged and typed at.

use compost_components::CompostComponents;
use compost_ui::{
    CursorEventContent, KeyboardEvent, MOUSE_POINTER_ID, PointerEventPass, PressKeyEventType,
    PxPosition,
    accesskit::{self, Action, Node, NodeId, Role},
    modifier::FocusModifierExt as _,
    testing::UiTest,
    winit::{
        event::ElementState,
        keyboard::{Key, KeyCode, ModifiersState, NativeKeyCode, PhysicalKey},
    },
};

use crate::{ditto_theme, kit::*};

/// What was heard, in order.
pub(crate) type Heard = std::rc::Rc<std::cell::RefCell<Vec<String>>>;

pub(crate) struct Room {
    pub ui: UiTest<'static>,
}

impl Room {
    /// `content` in the corner of a room of 400 by 500, dark, for a pointer, without motion.
    pub(crate) fn of(content: impl Fn() + 'static) -> Self {
        Self::sized(400, 500, content)
    }

    /// `content` in a room that can have the keys, and has them.
    pub(crate) fn keyed(width: u32, height: u32, content: impl Fn() + 'static) -> Self {
        let content = std::rc::Rc::new(content);
        let mut room = Self::sized(width, height, move || {
            let content = content.clone();
            let focus = remember(FocusRequester::new).get();
            launch((), async move { focus.request_focus() });
            boxed()
                .modifier(
                    Modifier::new()
                        .fill_max_size()
                        .focus_requester(focus)
                        .focusable(),
                )
                .children(move || content());
        });
        room.ui.frames(2);
        room
    }

    pub(crate) fn sized(width: u32, height: u32, content: impl Fn() + 'static) -> Self {
        // Clips are heeded once they are drawn, as in a window.
        Self::on(UiTest::new().record_scene(), width, height, content)
    }

    /// [`Room::sized`] without clips, where what is out of sight is measured too.
    pub(crate) fn unclipped(width: u32, height: u32, content: impl Fn() + 'static) -> Self {
        Self::on(UiTest::new(), width, height, content)
    }

    fn on(ui: UiTest<'static>, width: u32, height: u32, content: impl Fn() + 'static) -> Self {
        let _ = CompostComponents;
        let content = std::rc::Rc::new(content);
        let mut ui = ui
            .viewport(width, height)
            .scale_factor(1.0)
            .content(move || {
                let content = content.clone();
                ditto_theme(move || {
                    let content = content.clone();
                    boxed()
                        .modifier(Modifier::new().fill_max_size())
                        .children(move || content());
                })
                .reduce_motion(true);
            });
        ui.frames(3);
        Self { ui }
    }

    pub(crate) fn move_to(&mut self, x: f32, y: f32) {
        self.ui
            .pointer_move(MOUSE_POINTER_ID, PxPosition::from_f32_xy(x, y));
        self.ui.frames(1);
    }

    fn button(&mut self, x: f32, y: f32, content: fn(PressKeyEventType) -> CursorEventContent) {
        self.button_of(PressKeyEventType::Left, x, y, content);
    }

    fn button_of(
        &mut self,
        left: PressKeyEventType,
        x: f32,
        y: f32,
        content: fn(PressKeyEventType) -> CursorEventContent,
    ) {
        let at = PxPosition::from_f32_xy(x, y);
        match content(left) {
            CursorEventContent::Pressed(_) => self.ui.pointer_press(MOUSE_POINTER_ID, at, left),
            _ => self.ui.pointer_release(MOUSE_POINTER_ID, at, left),
        }
        self.ui.frames(1);
    }

    pub(crate) fn press(&mut self, x: f32, y: f32) {
        self.move_to(x, y);
        self.button(x, y, CursorEventContent::Pressed);
    }

    pub(crate) fn let_go(&mut self, x: f32, y: f32) {
        self.button(x, y, CursorEventContent::Released);
        self.ui.frames(2);
    }

    /// A click here, long enough after the last to be no double one.
    pub(crate) fn click(&mut self, x: f32, y: f32) {
        self.wait(400);
        self.press(x, y);
        self.let_go(x, y);
    }

    /// A click of another button than the left.
    pub(crate) fn click_with(&mut self, button: PressKeyEventType, x: f32, y: f32) {
        self.move_to(x, y);
        self.button_of(button, x, y, CursorEventContent::Pressed);
        self.button_of(button, x, y, CursorEventContent::Released);
        self.ui.frames(2);
    }

    pub(crate) fn double_click(&mut self, x: f32, y: f32) {
        self.click(x, y);
        self.press(x, y);
        self.let_go(x, y);
    }

    /// [`drag`](Self::drag) with another button than the left.
    pub(crate) fn drag_with(&mut self, button: PressKeyEventType, from: [f32; 2], to: [f32; 2]) {
        self.move_to(from[0], from[1]);
        self.button_of(button, from[0], from[1], CursorEventContent::Pressed);
        self.move_to((from[0] + to[0]) / 2.0, (from[1] + to[1]) / 2.0);
        self.move_to(to[0], to[1]);
        self.button_of(button, to[0], to[1], CursorEventContent::Released);
        self.ui.frames(2);
    }

    /// Presses at `from`, and goes to `to`, holding it there.
    pub(crate) fn carry(&mut self, from: [f32; 2], to: [f32; 2]) {
        self.wait(400);
        self.press(from[0], from[1]);
        self.move_to((from[0] + to[0]) / 2.0, (from[1] + to[1]) / 2.0);
        self.move_to(to[0], to[1]);
    }

    pub(crate) fn drag(&mut self, from: [f32; 2], to: [f32; 2]) {
        self.carry(from, to);
        self.let_go(to[0], to[1]);
    }

    /// Presses the middle button at `from`, goes `by` down with it held and lets go: how far `what` went up meanwhile.
    pub(crate) fn pulled(&mut self, what: &str, [x, y]: [f32; 2], by: f32) -> f64 {
        let before = self.bounds(what).y0;
        self.move_to(x, y);
        self.button_of(PressKeyEventType::Middle, x, y, CursorEventContent::Pressed);
        self.ui.frames(1);
        self.move_to(x, y + by);
        for _ in 0..7 {
            self.ui.advance(std::time::Duration::from_millis(25));
            self.ui.frames(1);
        }
        self.button_of(
            PressKeyEventType::Middle,
            x,
            y + by,
            CursorEventContent::Released,
        );
        self.ui.frames(2);
        before - self.bounds(what).y0
    }

    /// A finger comes down here.
    pub(crate) fn finger_down(&mut self, [x, y]: [f32; 2]) {
        self.ui.touch_start(1, PxPosition::from_f32_xy(x, y));
        self.ui.frames(1);
    }

    pub(crate) fn finger_to(&mut self, [x, y]: [f32; 2]) {
        self.ui.touch_move(1, PxPosition::from_f32_xy(x, y));
        self.ui.frames(1);
    }

    pub(crate) fn finger_up(&mut self) {
        self.ui.touch_end(1);
        self.ui.frames(3);
    }

    pub(crate) fn wait(&mut self, millis: u64) {
        // Presses are timed by the clock on the wall.
        std::thread::sleep(std::time::Duration::from_millis(millis));
        self.ui.advance(std::time::Duration::from_millis(millis));
        self.ui.frames(1);
    }

    pub(crate) fn key(&mut self, key: NamedKey) {
        for state in [ElementState::Pressed, ElementState::Released] {
            self.ui.inject_key_event(KeyboardEvent::named(key, state));
            self.ui.frames(1);
        }
        self.ui.frames(1);
    }

    pub(crate) fn letter(&mut self, letter: &str) {
        for state in [ElementState::Pressed, ElementState::Released] {
            let event = KeyboardEvent {
                logical_key: Key::Character(letter.into()),
                physical_key: digit(letter),
                text: Some(letter.to_owned()),
                ..KeyboardEvent::named(NamedKey::F35, state)
            };
            self.ui.inject_key_event(event);
            self.ui.frames(1);
        }
    }

    pub(crate) fn holding(&mut self, held: ModifiersState, does: impl FnOnce(&mut Self)) {
        self.ui.set_key_modifiers(held);
        does(self);
        self.ui.set_key_modifiers(ModifiersState::empty());
    }

    pub(crate) fn typed(&mut self, words: &str) {
        self.ui.inject_text(words);
        self.ui.frames(2);
    }

    /// Writes over all that stands in the field with the keys.
    pub(crate) fn written_over(&mut self, words: &str) {
        self.holding(ModifiersState::CONTROL, |room| room.letter("a"));
        self.typed(words);
    }

    pub(crate) fn says(&self, words: &str) -> bool {
        self.labelled(words).is_some()
    }

    /// What a screen reader is given with this label.
    pub(crate) fn labelled(&self, label: &str) -> Option<Node> {
        self.all(label).into_iter().next()
    }

    /// Everything a screen reader is given with this label.
    pub(crate) fn all(&self, label: &str) -> Vec<Node> {
        let tree = self.ui.accessibility_snapshot();
        let nodes = tree.into_iter().flat_map(|tree| tree.nodes);
        nodes
            .map(|(_, node)| node)
            .filter(|node| node.label() == Some(label) || node.value() == Some(label))
            .collect()
    }

    /// What has the keys or can take them, and holds this label.
    fn holder(&self, label: &str) -> (NodeId, accesskit::Rect) {
        let [x, y] = self.middle(label).map(f64::from);
        let tree = self.ui.accessibility_snapshot().expect("a tree");
        let round = (tree.nodes.iter())
            .filter(|(_, node)| node.supports_action(Action::Focus))
            .filter_map(|(id, node)| Some((*id, node.bounds()?)))
            .filter(|(_, at)| (at.x0..at.x1).contains(&x) && (at.y0..at.y1).contains(&y));
        let size = |at: &accesskit::Rect| (at.x1 - at.x0) * (at.y1 - at.y0);
        round
            .min_by(|(_, one), (_, other)| size(one).total_cmp(&size(other)))
            .unwrap_or_else(|| panic!("nothing round {label:?} takes the keys"))
    }

    /// Where the button or row stands that holds this label.
    pub(crate) fn around(&self, label: &str) -> accesskit::Rect {
        self.holder(label).1
    }

    /// Clicks what has this name and is no field, where a field beside it is called the same.
    pub(crate) fn press_button(&mut self, label: &str) {
        let tree = self.ui.accessibility_snapshot().expect("a tree");
        let at = (tree.nodes.iter())
            .find(|(_, node)| node.label() == Some(label) && node.role() != Role::TextInput)
            .and_then(|(_, node)| node.bounds())
            .unwrap_or_else(|| panic!("no button is called {label:?}, only {:?}", self.words()));
        self.click(at.x0 as f32 + 4.0, at.y0 as f32 + 4.0);
    }

    /// Clicks the end of the field of this name, where something beside it is called the same.
    pub(crate) fn click_field(&mut self, name: &str) {
        let fields = self.all(name).into_iter();
        let at = fields
            .filter(|node| !matches!(node.role(), Role::Label | Role::RadioButton))
            .find_map(|node| node.bounds())
            .unwrap_or_else(|| panic!("no field is called {name:?}, only {:?}", self.words()));
        self.click(at.x1 as f32 - 4.0, f64::midpoint(at.y0, at.y1) as f32);
    }

    /// Clicks this far from the corner of what is pressed as `label`.
    pub(crate) fn click_in(&mut self, label: &str, across: f32, down: f32) {
        let (_, at) = self.holder(label);
        self.click(at.x0 as f32 + across, at.y0 as f32 + down);
    }

    /// Gives the keys to what has this label, as a screen reader does.
    pub(crate) fn focus_on(&mut self, label: &str) {
        let (id, _) = self.holder(label);
        assert!(self.ui.accessibility_action(id, Action::Focus));
        self.ui.frames(2);
    }

    fn words(&self) -> Vec<String> {
        let tree = self.ui.accessibility_snapshot();
        let nodes = tree.into_iter().flat_map(|tree| tree.nodes);
        let said = nodes
            .map(|(_, node)| format!("{:?} {:?} {:?}", node.role(), node.label(), node.value()));
        said.collect()
    }

    /// Types `words` and presses Enter before anything is drawn again.
    pub(crate) fn entered_at_once(&mut self, words: &str) {
        self.ui.inject_text(words);
        let enter = KeyboardEvent::named(NamedKey::Enter, ElementState::Pressed);
        self.ui.inject_key_event(enter);
        self.ui.frames(2);
    }

    /// What is typed in now, where something is.
    pub(crate) fn typed_in(&self) -> Option<String> {
        let tree = self.ui.accessibility_snapshot()?;
        let (_, node) = (tree.nodes.iter()).find(|(id, _)| *id == tree.focus)?;
        (node.role() == Role::TextInput).then(|| node.value().unwrap_or_default().to_owned())
    }

    /// Where what has this label stands.
    pub(crate) fn bounds(&self, label: &str) -> accesskit::Rect {
        let node = self
            .labelled(label)
            .unwrap_or_else(|| panic!("nothing says {label:?}, only {:?}", self.words()));
        node.bounds().expect("a place")
    }

    /// The middle of what has this label.
    pub(crate) fn middle(&self, label: &str) -> [f32; 2] {
        let node = self
            .labelled(label)
            .unwrap_or_else(|| panic!("nothing says {label:?}, only {:?}", self.words()));
        let bounds = node.bounds().expect("a place");
        [
            f64::midpoint(bounds.x0, bounds.x1) as f32,
            f64::midpoint(bounds.y0, bounds.y1) as f32,
        ]
    }

    pub(crate) fn click_on(&mut self, label: &str) {
        let [x, y] = self.middle(label);
        self.click(x, y);
    }
}

/// The key a digit stands on, for what goes by that and not by what it writes.
fn digit(letter: &str) -> PhysicalKey {
    let code = match letter {
        "1" => KeyCode::Digit1,
        "2" => KeyCode::Digit2,
        "3" => KeyCode::Digit3,
        _ => return PhysicalKey::Unidentified(NativeKeyCode::Unidentified),
    };
    PhysicalKey::Code(code)
}

/// A state of the room that a test sees, and changes from outside.
pub(crate) struct Kept<T: 'static>(std::rc::Rc<std::cell::RefCell<Option<State<T>>>>);

impl<T> Clone for Kept<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T: Clone + 'static> Kept<T> {
    pub(crate) fn new() -> Self {
        Self(std::rc::Rc::default())
    }

    /// The state itself, `first` to begin with, for what draws the room.
    pub(crate) fn here(&self, first: T) -> State<T> {
        let state = remember(move || first);
        *self.0.borrow_mut() = Some(state);
        state
    }

    fn state(&self) -> State<T> {
        self.0.borrow().expect("the room is drawn")
    }

    pub(crate) fn get(&self) -> T {
        self.state().get()
    }

    /// Changes it, and draws the room again.
    pub(crate) fn set(&self, room: &mut Room, to: T) {
        self.state().set(to);
        room.ui.frames(4);
    }
}

/// Notes down what is heard.
pub(crate) fn notes() -> (Heard, impl Fn(String) + Clone + 'static) {
    let heard = Heard::default();
    let into = heard.clone();
    (heard, move |said| into.borrow_mut().push(said))
}

/// Something around a part that takes each movement of a press for its own while `taking`, before the part hears it.
pub(crate) fn takes_moves(
    around: Modifier,
    taking: impl Fn() -> bool + Clone + 'static,
) -> Modifier {
    around.pointer_input_once(move |mut scope| {
        let taking = taking.clone();
        async move {
            loop {
                let mut event = scope.await_pointer_event(PointerEventPass::Initial).await;
                let begins = |content: &CursorEventContent| {
                    matches!(content, CursorEventContent::Pressed(_))
                };
                if taking() {
                    for change in event
                        .changes
                        .iter_mut()
                        .filter(|change| !begins(&change.content))
                    {
                        change.consume();
                    }
                }
            }
        }
    })
}
