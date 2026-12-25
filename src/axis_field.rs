//! Numbers that belong together: points, sizes, ranges, and the axes they lie along.

use compost_ui::{
    AxisConstraint, ComputedData, Constraint, LayoutPolicy, LayoutResult, MeasurementError, Px,
    PxPosition,
    layout::{MeasureScope, layout},
    remember_saveable_with_key,
};

use crate::{
    Choice, Handler, IconSize, LabelColumn, Limits, Measure, Shared, icon_button, kit::*,
    number_field, property_row, segmented_choice, segmented_toggles,
};

/// One of the numbers of an [`axis_field`] or a [`pair_field`]; see [`number_field`](crate::number_field()), which
/// each of them is.
#[derive(Clone, PartialEq)]
pub struct Part {
    /// The number, or that the chosen things disagree.
    pub value: Shared<f64>,
    /// Takes it once it is kept.
    pub on_set: Handler<f64>,
    /// Hears it while it changes.
    pub on_live: Option<Handler<f64>>,
    /// The sum as it was typed.
    pub sum: Option<String>,
    /// Keeps what was typed too.
    pub on_sum: Option<Handler<Option<String>>>,
    /// Where it goes from and to.
    pub limits: Option<Limits>,
    /// What is wrong with it.
    pub error: Option<String>,
}

impl Part {
    /// `value`, set by `on_set`.
    pub fn new(value: impl Into<Shared<f64>>, on_set: impl Fn(f64) + 'static) -> Self {
        Self {
            value: value.into(),
            on_set: Handler::new(on_set),
            on_live: None,
            sum: None,
            on_sum: None,
            limits: None,
            error: None,
        }
    }

    /// Hears it while it changes.
    pub fn on_live(mut self, hears: impl Fn(f64) + 'static) -> Self {
        self.on_live = Some(Handler::new(hears));
        self
    }

    /// The sum as it was typed, and what keeps the next.
    pub fn sum(mut self, sum: Option<String>, keeps: impl Fn(Option<String>) + 'static) -> Self {
        self.sum = sum;
        self.on_sum = Some(Handler::new(keeps));
        self
    }

    /// Where it goes from and to.
    pub fn limits(mut self, limits: Limits) -> Self {
        self.limits = Some(limits);
        self
    }

    /// What is wrong with it.
    pub fn error(mut self, error: impl Into<String>) -> Self {
        self.error = Some(error.into());
        self
    }
}

/// What the numbers of one row have alike.
#[derive(Clone, PartialEq)]
struct Alike {
    unit: Option<Measure>,
    step: f64,
    decimals: usize,
    written: bool,
    enabled: bool,
}

/// A number field of `part`, `named` for who cannot see its label.
#[compost]
fn part_field(
    part: Part,
    named: String,
    alike: Alike,
    modifier: Modifier,
    axis: Option<Color>,
    word: Option<String>,
) {
    let (set, live, sums) = (
        part.on_set.clone(),
        part.on_live.clone(),
        part.on_sum.clone(),
    );
    let on_sum = sums.map(|sums| CallbackWith::new(move |sum: Option<String>| sums.call(sum)));
    number_field(part.value, move |value| set.call(value), named)
        .modifier(modifier)
        .unit_optional(alike.unit)
        .on_live(move |value| {
            if let Some(live) = &live {
                live.call(value);
            }
        })
        .limits_optional(part.limits)
        .step(alike.step)
        .decimals(alike.decimals)
        .sum_optional(part.sum)
        .on_sum_optional(on_sum)
        .written(alike.written)
        .axis_optional(axis)
        .word_optional(word)
        .enabled(alike.enabled)
        .error_optional(part.error);
}

/// # axis_field
///
/// A point, a turn, a size or a direction: three numbers in one row behind the name, each known by the colour of its
/// left edge alone.
///
/// Where they don't fit beside the name they stand on the line under it. A press on the name unfolds a whole row for
/// each, and another folds it again.
///
/// ## Parameters
///
/// - `name` — what they are.
/// - `x`, `y`, `z` — the numbers.
/// - `modifier` — layout around them.
/// - `unit` — what they are measured in.
/// - `step` — what the arrows and 4 dp of dragging change them by, 1 unless said otherwise.
/// - `decimals` — the most digits shown after the point, 2 unless said otherwise.
/// - `written` — makes the unit a part of the text.
/// - `enabled` — whether they can be changed.
#[compost]
pub fn axis_field(
    #[prop(into)] name: String,
    x: Part,
    y: Part,
    z: Part,
    modifier: Option<Modifier>,
    unit: Option<Measure>,
    step: Option<f64>,
    decimals: Option<usize>,
    written: Option<bool>,
    enabled: Option<bool>,
) {
    let alike = Alike {
        unit,
        step: step.unwrap_or(1.0),
        decimals: decimals.unwrap_or(2),
        written: written.unwrap_or(false),
        enabled: enabled.unwrap_or(true),
    };
    let parts = [x, y, z];
    let called = name.clone();
    let field = move |at: usize, place: Modifier| {
        let colors = Ditto::colors();
        part_field(
            parts[at].clone(),
            format!("{called} {}", ["X", "Y", "Z"][at]),
            alike.clone(),
            place,
        )
        .axis([colors.axis_x, colors.axis_y, colors.axis_z][at]);
    };
    let open = remember_saveable_with_key(name.clone(), || false);
    let names = LabelColumn::current().map_or(Ditto::sizes().label, |column| column.width());
    let modifier = modifier.unwrap_or_default().fill_max_width();
    if open.get() {
        column()
            .modifier(modifier)
            .item_spacing(Dp(6.0))
            .children(move || {
                fold_label(name.clone(), names, open);
                let start = if Ditto::touch() { 0.0 } else { names.0 };
                for at in 0..3 {
                    let field = field.clone();
                    boxed()
                        .modifier(Modifier::new().padding(Padding::new(
                            Dp(start),
                            Dp::ZERO,
                            Dp::ZERO,
                            Dp::ZERO,
                        )))
                        .children(move || field(at, Modifier::new().fill_max_width()));
                }
            });
        return;
    }
    layout(Folded).modifier(modifier).child(move || {
        fold_label(name.clone(), names, open);
        for at in 0..3 {
            field(at, Modifier::new());
        }
    });
}

#[compost]
fn fold_label(name: String, names: Dp, open: State<bool>) {
    let words = Ditto::words();
    let says = if open.get() {
        words.fold_named(&name)
    } else {
        words.unfold(&name)
    };
    let look = Pressable::new(rounded(Dp(4.0)));
    let sized = Modifier::new()
        .size_in(Some(names), None, None, None)
        .height(Ditto::sizes().control);
    row()
        .modifier(
            pressable(sized, look, move || open.set(!open.get()))
                .semantics(SemanticsArgs::labelled(says))
                .padding(Padding::new(Dp::ZERO, Dp::ZERO, Dp(4.0), Dp::ZERO)),
        )
        .item_spacing(Dp(1.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            let quiet = Ditto::colors().on_surface_variant;
            text(name.clone()).color(quiet);
            icon(if open.get() {
                DittoIcons::KEYBOARD_ARROW_DOWN
            } else {
                DittoIcons::KEYBOARD_ARROW_RIGHT
            })
            .size(Dp(14.0))
            .tint(quiet);
        });
}

/// A name and its numbers: beside the name where all fit, else on the line under it, else a line for each.
#[derive(Clone, Copy, PartialEq)]
struct Folded;

impl LayoutPolicy for Folded {
    fn measure(&self, scope: &mut MeasureScope<'_>) -> Result<LayoutResult, MeasurementError> {
        let (gap, under) = (Dp(6.0).to_px().0, Dp(4.0).to_px().0);
        let most = scope.parent_constraint().width().max.map(|most| most.0);
        let children = scope.children();
        let Some((label, boxes)) = children.split_first() else {
            return Ok(LayoutResult::new(ComputedData::ZERO));
        };
        let narrowed = AxisConstraint::new(Px::ZERO, most.map(Px));
        let named = label
            .measure(scope, &Constraint::new(narrowed, AxisConstraint::NONE))?
            .size();
        let mut needs = Vec::with_capacity(boxes.len());
        for each in boxes {
            needs.push(each.max_intrinsic_width(scope, None)?.0);
        }

        let gaps = |count: usize| gap * (count as i32 - 1).max(0);
        let together = needs.iter().sum::<i32>() + gaps(needs.len());
        let room = most.unwrap_or(named.width.0 + together);
        // Alike where all fit alike, else each as wide as it needs with what is left shared out.
        let line = |width: i32, which: &[usize]| -> Vec<i32> {
            let count = which.len() as i32;
            let each = (width - gaps(which.len())) / count;
            if which.iter().all(|&at| needs[at] <= each) {
                return vec![each; which.len()];
            }
            let needed: i32 = which.iter().map(|&at| needs[at]).sum();
            let spare = (width - gaps(which.len()) - needed).max(0) / count;
            which
                .iter()
                .map(|&at| width.min(needs[at] + spare))
                .collect()
        };
        let beside = named.width.0 + together <= room;
        let lines: Vec<Vec<usize>> = if together <= room {
            vec![(0..boxes.len()).collect()]
        } else {
            (0..boxes.len()).map(|at| vec![at]).collect()
        };
        let mut result = LayoutResult::new(ComputedData::ZERO);
        result.place_child(*label, PxPosition::ZERO);
        let start = if beside { named.width.0 } else { 0 };
        let mut y = if beside { 0 } else { named.height.0 + under };
        let mut bottom = named.height.0;
        for which in &lines {
            let mut x = start;
            let mut height = 0;
            for (&at, width) in which.iter().zip(line(room - start, which)) {
                let size = boxes[at]
                    .measure(
                        scope,
                        &Constraint::new(
                            AxisConstraint::exact(Px(width.max(0))),
                            AxisConstraint::NONE,
                        ),
                    )?
                    .size();
                result.place_child(boxes[at], PxPosition::new(Px(x), Px(y)));
                x += size.width.0 + gap;
                height = height.max(size.height.0);
            }
            bottom = bottom.max(y + height);
            y += height + under;
        }
        result.size = ComputedData {
            width: Px(room),
            height: Px(bottom),
        };
        Ok(result)
    }
}

/// # pair_field
///
/// Two numbers that belong together but have no axis: U and V, width and height.
///
/// ## Parameters
///
/// - `name` — what they are.
/// - `words` — the small grey letters that mark them.
/// - `first`, `second` — the numbers.
/// - `modifier` — layout around them.
/// - `unit` — what they are measured in.
/// - `step` — what the arrows and 4 dp of dragging change them by, 1 unless said otherwise.
/// - `decimals` — the most digits shown after the point, 2 unless said otherwise.
/// - `written` — makes the unit a part of the text.
/// - `enabled` — whether they can be changed.
/// - `linked` — whether they keep their proportions, where they can.
/// - `on_linked` — takes whether they shall.
#[compost]
pub fn pair_field(
    #[prop(into)] name: String,
    words: [&'static str; 2],
    first: Part,
    second: Part,
    modifier: Option<Modifier>,
    unit: Option<Measure>,
    step: Option<f64>,
    decimals: Option<usize>,
    written: Option<bool>,
    enabled: Option<bool>,
    linked: Option<bool>,
    on_linked: Option<CallbackWith<bool>>,
) {
    let enabled = enabled.unwrap_or(true);
    let alike = Alike {
        unit,
        step: step.unwrap_or(1.0),
        decimals: decimals.unwrap_or(2),
        written: written.unwrap_or(false),
        enabled,
    };
    let called = name.clone();
    property_row(name, move || {
        for (part, word) in [&first, &second].into_iter().zip(words) {
            part_field(
                part.clone(),
                format!("{called} {word}"),
                alike.clone(),
                Modifier::new().weight(1.0),
            )
            .word(word.to_owned());
        }
        if let Some(linked) = linked {
            let says = Ditto::words();
            let (symbol, tip) = if linked {
                (DittoIcons::LINK, says.proportions_kept())
            } else {
                (DittoIcons::LINK_OFF, says.keep_proportions())
            };
            icon_button(symbol, tip, move || {
                if let Some(on_linked) = on_linked {
                    on_linked.call(!linked);
                }
            })
            .size(IconSize::Small)
            .on(linked)
            .enabled(enabled);
        }
    })
    .modifier(modifier.unwrap_or_default());
}

/// # range_field
///
/// A least and a most in one row, named Range. A blank takes either away.
///
/// ## Parameters
///
/// - `min`, `max` — the least and the most: either may be missing, and then reads min or max.
/// - `on_min`, `on_max` — take them.
/// - `modifier` — layout around them.
/// - `name` — what they are, Range unless said otherwise.
/// - `unit` — what they are measured in.
/// - `step` — what the arrows and 4 dp of dragging change them by, 1 unless said otherwise.
/// - `decimals` — the most digits shown after the point, 2 unless said otherwise.
/// - `enabled` — whether they can be changed.
#[compost]
pub fn range_field(
    #[prop(into)] min: Shared<f64>,
    #[prop(into)] max: Shared<f64>,
    on_min: CallbackWith<Option<f64>>,
    on_max: CallbackWith<Option<f64>>,
    modifier: Option<Modifier>,
    #[prop(into)] name: Option<String>,
    unit: Option<Measure>,
    step: Option<f64>,
    decimals: Option<usize>,
    enabled: Option<bool>,
) {
    let says = Ditto::words();
    let name = name.unwrap_or_else(|| says.range());
    let ends = [(min, on_min, says.min()), (max, on_max, says.max())];
    property_row(name.clone(), move || {
        for (value, on_set, word) in &ends {
            let (on_set, word) = (*on_set, word.clone());
            number_field(
                value.clone(),
                move |to| on_set.call(Some(to)),
                format!("{name} {word}"),
            )
            .modifier(Modifier::new().weight(1.0))
            .unit_optional(unit.clone())
            .step(step.unwrap_or(1.0))
            .decimals(decimals.unwrap_or(2))
            .placeholder(word)
            .enabled(enabled.unwrap_or(true))
            .on_blank(move || on_set.call(None));
        }
    })
    .modifier(modifier.unwrap_or_default());
}

/// An axis, or a plane by the axis it is square to. A lone axis letter never names a plane.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Axis {
    /// The first, or the plane YZ.
    X,
    /// The second, or the plane XZ.
    Y,
    /// The third, or the plane XY.
    Z,
}

impl Axis {
    /// All three.
    pub const ALL: [Self; 3] = [Self::X, Self::Y, Self::Z];

    pub(crate) const fn letter(self) -> &'static str {
        match self {
            Self::X => "X",
            Self::Y => "Y",
            Self::Z => "Z",
        }
    }

    pub(crate) const fn plane(self) -> &'static str {
        match self {
            Self::X => "YZ",
            Self::Y => "XZ",
            Self::Z => "XY",
        }
    }

    pub(crate) fn color(self) -> Color {
        let colors = Ditto::colors();
        match self {
            Self::X => colors.axis_x,
            Self::Y => colors.axis_y,
            Self::Z => colors.axis_z,
        }
    }
}

fn axes(planes: bool) -> Vec<Choice<Option<Axis>>> {
    Axis::ALL
        .into_iter()
        .map(|axis| {
            let name = if planes { axis.plane() } else { axis.letter() };
            Choice::new(Some(axis), name).color(axis.color())
        })
        .collect()
}

/// # axis_choice
///
/// One axis of three, or one plane: YZ, XZ, XY.
///
/// ## Parameters
///
/// - `chosen` — the one that stands, or that the chosen things disagree.
/// - `on_choose` — takes the one pressed.
/// - `modifier` — layout around them.
/// - `planes` — names the planes instead.
/// - `fill` — shares out all the width there is.
#[compost]
pub fn axis_choice(
    #[prop(into)] chosen: Shared<Axis>,
    on_choose: CallbackWith<Axis>,
    modifier: Option<Modifier>,
    planes: Option<bool>,
    fill: Option<bool>,
) {
    segmented_choice(
        axes(planes.unwrap_or(false)),
        chosen.same(),
        move |axis: Option<Axis>| {
            if let Some(axis) = axis {
                on_choose.call(axis);
            }
        },
    )
    .modifier(modifier.unwrap_or_default())
    .fill(fill.unwrap_or(false));
}

/// # plane_choice
///
/// One plane of three, or one picked in the scene, which stands last as Picked.
///
/// ## Parameters
///
/// - `chosen` — the plane that stands, or that the chosen things disagree.
/// - `picked` — whether it is one picked in the scene.
/// - `on_choose` — takes the plane pressed.
/// - `on_pick` — starts picking one.
/// - `modifier` — layout around them.
/// - `fill` — shares out all the width there is.
#[compost]
pub fn plane_choice(
    #[prop(into)] chosen: Shared<Axis>,
    picked: bool,
    on_choose: CallbackWith<Axis>,
    on_pick: Callback,
    modifier: Option<Modifier>,
    fill: Option<bool>,
) {
    let mut planes = axes(true);
    planes.push(Choice::new(None, Ditto::words().picked()));
    segmented_choice(
        planes,
        if picked { None } else { chosen.same() },
        move |axis: Option<Axis>| match axis {
            Some(axis) => on_choose.call(axis),
            None => on_pick.call(),
        },
    )
    .modifier(modifier.unwrap_or_default())
    .fill(fill.unwrap_or(false));
}

/// # axis_toggles
///
/// Any of the three axes at once, or of the three planes, as symmetry has them.
///
/// ## Parameters
///
/// - `on` — the ones that are on.
/// - `on_change` — takes what a press makes of them.
/// - `modifier` — layout around them.
/// - `planes` — names the planes instead.
/// - `fill` — shares out all the width there is.
#[compost]
pub fn axis_toggles(
    on: Vec<Axis>,
    on_change: CallbackWith<Vec<Axis>>,
    modifier: Option<Modifier>,
    planes: Option<bool>,
    fill: Option<bool>,
) {
    segmented_toggles(
        axes(planes.unwrap_or(false)),
        on.into_iter().map(Some).collect::<Vec<_>>(),
        move |changed: Vec<Option<Axis>>| {
            on_change.call(changed.into_iter().flatten().collect());
        },
    )
    .modifier(modifier.unwrap_or_default())
    .fill(fill.unwrap_or(false));
}
