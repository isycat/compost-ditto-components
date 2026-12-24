//! A window for tests, with something in it that is pressed, dragged and typed at.

use compost_components::CompostComponents;
use compost_ui::{
    CursorEventContent, KeyboardEvent, MOUSE_POINTER_ID, PressKeyEventType, PxPosition,
    accesskit::Node,
    testing::UiTest,
    winit::{
        event::ElementState,
        keyboard::{Key, ModifiersState},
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

    pub(crate) fn sized(width: u32, height: u32, content: impl Fn() + 'static) -> Self {
        let _ = CompostComponents;
        let content = std::rc::Rc::new(content);
        let mut ui = UiTest::new()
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
        let at = PxPosition::from_f32_xy(x, y);
        let left = PressKeyEventType::Left;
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

    /// What a screen reader is given with this label.
    pub(crate) fn labelled(&self, label: &str) -> Option<Node> {
        let tree = self.ui.accessibility_snapshot()?;
        (tree.nodes.into_iter())
            .map(|(_, node)| node)
            .find(|node| node.label() == Some(label) || node.value() == Some(label))
    }

    /// The middle of what has this label.
    pub(crate) fn middle(&self, label: &str) -> [f32; 2] {
        let node = self
            .labelled(label)
            .unwrap_or_else(|| panic!("nothing says {label:?}"));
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

/// Notes down what is heard.
pub(crate) fn notes() -> (Heard, impl Fn(String) + Clone + 'static) {
    let heard = Heard::default();
    let into = heard.clone();
    (heard, move |said| into.borrow_mut().push(said))
}
