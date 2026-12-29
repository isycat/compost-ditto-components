//! The row over a docked view.

use compost_ui::{
    AxisConstraint, ComputedData, Constraint, FocusProperties, LayoutPolicy, LayoutResult,
    MeasurementError, Px, PxPosition,
    layout::{MeasureScope, layout},
    modifier::FocusModifierExt as _,
};

use crate::{MenuEntry, icon_button, kit::*, menu};

/// Buttons of a [`view_bar`] that belong together, and the entries they are where the bar has no room for them.
#[derive(Clone, PartialEq)]
pub struct ViewBarGroup {
    entries: Handler<(), Vec<MenuEntry>>,
    content: Handler,
}

impl ViewBarGroup {
    /// The buttons that `content` draws, which `entries` stand for in the menu.
    pub fn new(
        entries: impl Fn() -> Vec<MenuEntry> + 'static,
        content: impl Fn() + 'static,
    ) -> Self {
        Self {
            entries: Handler::new(move |()| entries()),
            content: Handler::new(move |()| content()),
        }
    }
}

const GAP: Dp = Dp(2.0);
/// Between two groups.
const APART: Dp = Dp(16.0);

/// # view_bar
///
/// The one row over a docked view, with what is reached for all the time; how the view looks is in the
/// [`view_eye`](crate::view_eye())'s menu.
///
/// Its groups stand apart by a space, without rules. In a narrow window whole groups go into one menu at their end, the last
/// ones first. It has no ground of its own.
///
/// ## Parameters
///
/// - `groups` — its buttons.
/// - `modifier` — layout around it.
/// - `end` — stays at the right.
#[compost]
pub fn view_bar(groups: Vec<ViewBarGroup>, modifier: Option<Modifier>, end: Option<RenderSlot>) {
    let count = groups.len();
    let shown = remember(|| count);
    let open = remember(|| false);
    let tall = Dp(Ditto::sizes().control.0 + 8.0);
    // What is measured only, to know when there is room for it again, is not there for anyone.
    let there = |there: bool| {
        if there {
            Modifier::new()
        } else {
            (Modifier::new().clear_and_set_semantics(SemanticsArgs::default()))
                .focus_properties(FocusProperties::new().can_focus(false))
        }
    };
    layout(Groups { shown })
        .modifier(
            modifier
                .unwrap_or_default()
                .fill_max_width()
                .height(tall)
                .padding_symmetric(Dp(6.0), Dp::ZERO),
        )
        .child(move || {
            for (at, group) in groups.iter().enumerate() {
                let content = group.content.clone();
                row()
                    .modifier(there(at < shown.get()))
                    .item_spacing(GAP)
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .children(move || content.call(()));
            }
            let groups = groups.clone();
            boxed()
                .modifier(there(shown.get() < count))
                .children(move || {
                    icon_button(DittoIcons::MORE_HORIZ, Ditto::words().more(), move || {
                        open.set(!open.get());
                    })
                    .on(open.get())
                    .menu_open(open.get())
                    .opens_menu(true);
                    if open.get() {
                        let groups = groups.clone();
                        menu(
                            move || open.set(false),
                            move || {
                                let gone = groups.iter().skip(shown.get());
                                gone.flat_map(|group| {
                                    let entries = group.entries.call(());
                                    std::iter::once(MenuEntry::Line).chain(entries)
                                })
                                .collect::<Vec<_>>()
                            },
                        );
                    }
                });
            row()
                .item_spacing(GAP)
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children_shared(end.unwrap_or_else(RenderSlot::empty));
        });
}

/// As many of the groups as there is room for, the button of the menu for the others, and what stays at the right.
#[derive(Clone, PartialEq)]
struct Groups {
    shown: State<usize>,
}

impl LayoutPolicy for Groups {
    fn measure(&self, scope: &mut MeasureScope<'_>) -> Result<LayoutResult, MeasurementError> {
        let given = *scope.parent_constraint().as_ref();
        let most = |along: AxisConstraint| along.max.unwrap_or(along.min);
        let (width, height) = (most(given.width), most(given.height));
        let free = Constraint::new(AxisConstraint::NONE, AxisConstraint::at_most(height));
        let children = scope.children();
        let mut sizes = Vec::with_capacity(children.len());
        for child in &children {
            sizes.push(child.measure(scope, &free)?.size());
        }
        let rows = children.len() - 2;
        let (more, last) = (sizes[rows], sizes[rows + 1]);
        let apart = APART.to_px().0;
        let taken = if last.width.0 > 0 {
            last.width.0 + apart
        } else {
            0
        };
        let room = width.0 - taken;
        let long = |count: usize| {
            let groups: i32 = sizes[..count].iter().map(|size| size.width.0 + apart).sum();
            groups + if count < rows { more.width.0 } else { -apart }
        };
        let count = (1..=rows).rev().find(|&count| long(count) <= room);
        let count = count.unwrap_or(0);
        self.shown.set_if_changed(count);
        let middle = |tall: Px| Px((height.0 - tall.0) / 2);
        let mut result = LayoutResult::new(ComputedData { width, height });
        let mut x = 0;
        for at in 0..count {
            result.place_child(
                children[at],
                PxPosition::new(Px(x), middle(sizes[at].height)),
            );
            x += sizes[at].width.0 + apart;
        }
        if count < rows {
            result.place_child(children[rows], PxPosition::new(Px(x), middle(more.height)));
        }
        let end = Px(width.0 - last.width.0);
        result.place_child(
            children[rows + 1],
            PxPosition::new(end, middle(last.height)),
        );
        Ok(result)
    }
}
