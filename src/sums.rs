//! What number fields work out.

use std::{borrow::Cow, f64::consts::PI, rc::Rc};

use compost_ui::{provide_context, use_context};

/// What a unit measures. One of a kind reads any other of that kind: `1in` in a field of millimetres.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[allow(missing_docs)]
pub enum Kind {
    Length,
    Angle,
    Time,
    Frequency,
    Mass,
    Share,
    Sound,
    Pixels,
    Other,
}

/// A unit a number stands in. Two units of [`Kind::Other`] are alike where their symbols are.
#[derive(Clone, Debug, PartialEq)]
pub struct Measure {
    symbol: Cow<'static, str>,
    kind: Kind,
    size: f64,
    also: &'static [&'static str],
}

#[allow(missing_docs)]
impl Measure {
    pub const MILLIMETRES: Self = Self::known("mm", Kind::Length, 0.001, &[]);
    pub const CENTIMETRES: Self = Self::known("cm", Kind::Length, 0.01, &[]);
    pub const METRES: Self = Self::known("m", Kind::Length, 1.0, &[]);
    pub const KILOMETRES: Self = Self::known("km", Kind::Length, 1000.0, &[]);
    pub const MICROMETRES: Self = Self::known("µm", Kind::Length, 1e-6, &["um", "μm"]);
    pub const INCHES: Self = Self::known("in", Kind::Length, 0.0254, &["\"", "″"]);
    pub const FEET: Self = Self::known("ft", Kind::Length, 0.3048, &["'", "′"]);
    pub const POINTS: Self = Self::known("pt", Kind::Length, 0.0254 / 72.0, &[]);
    pub const DEGREES: Self = Self::known("°", Kind::Angle, PI / 180.0, &["deg"]);
    pub const RADIANS: Self = Self::known("rad", Kind::Angle, 1.0, &[]);
    pub const SECONDS: Self = Self::known("s", Kind::Time, 1.0, &[]);
    pub const MILLISECONDS: Self = Self::known("ms", Kind::Time, 0.001, &[]);
    pub const HERTZ: Self = Self::known("Hz", Kind::Frequency, 1.0, &[]);
    pub const KILOHERTZ: Self = Self::known("kHz", Kind::Frequency, 1000.0, &[]);
    pub const KILOGRAMS: Self = Self::known("kg", Kind::Mass, 1.0, &[]);
    pub const GRAMS: Self = Self::known("g", Kind::Mass, 0.001, &[]);
    pub const PERCENT: Self = Self::known("%", Kind::Share, 0.01, &[]);
    pub const TIMES: Self = Self::known("×", Kind::Share, 1.0, &[]);
    pub const DECIBELS: Self = Self::known("dB", Kind::Sound, 1.0, &[]);
    pub const PIXELS: Self = Self::known("px", Kind::Pixels, 1.0, &[]);

    /// Every unit a sum may be written in, wherever its field's own unit is of the same kind.
    pub const ALL: [Self; 19] = [
        Self::MILLIMETRES,
        Self::CENTIMETRES,
        Self::METRES,
        Self::KILOMETRES,
        Self::MICROMETRES,
        Self::INCHES,
        Self::FEET,
        Self::POINTS,
        Self::DEGREES,
        Self::RADIANS,
        Self::SECONDS,
        Self::MILLISECONDS,
        Self::HERTZ,
        Self::KILOHERTZ,
        Self::KILOGRAMS,
        Self::GRAMS,
        Self::PERCENT,
        Self::DECIBELS,
        Self::PIXELS,
    ];
}

impl Measure {
    const fn known(
        symbol: &'static str,
        kind: Kind,
        size: f64,
        also: &'static [&'static str],
    ) -> Self {
        Self {
            symbol: Cow::Borrowed(symbol),
            kind,
            size,
            also,
        }
    }

    /// A unit shown as `symbol`, one of which is `size` of its `kind`'s own unit (metre, radian, second, hertz,
    /// kilogram).
    pub fn new(symbol: impl Into<Cow<'static, str>>, kind: Kind, size: f64) -> Self {
        Self {
            symbol: symbol.into(),
            kind,
            size,
            also: &[],
        }
    }

    /// How it is shown.
    pub fn symbol(&self) -> &str {
        &self.symbol
    }

    /// What it measures.
    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// How many of its kind's own unit one of it is.
    pub fn size(&self) -> f64 {
        self.size
    }

    /// Whether `written` is this unit's name.
    pub fn named(&self, written: &str) -> bool {
        written == self.symbol || self.also.contains(&written)
    }

    /// Whether a number in this unit can be said in `other`.
    pub fn fits(&self, other: &Self) -> bool {
        self.kind == other.kind && (self.kind != Kind::Other || self.symbol == other.symbol)
    }

    /// The symbol as it stands behind a number: a word after a space, `°`, `%` and `×` against it.
    pub(crate) fn behind(&self) -> String {
        let space = if self.symbol.starts_with(char::is_alphabetic) {
            " "
        } else {
            ""
        };
        format!("{space}{}", self.symbol)
    }
}

/// What a sum comes to.
#[derive(Clone, Debug, PartialEq)]
pub enum Worked {
    /// A number in the field's own unit.
    Value {
        /// The number.
        value: f64,
        /// Whether it was a number and no sum, so there is nothing to keep but itself.
        plain: bool,
    },
    /// It cannot be worked out.
    Wrong(Refusal),
}

/// Why text typed in a field cannot be kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    /// What is wrong with it.
    pub why: String,
    /// Whether more typing could put it right, so nothing is red yet.
    pub unfinished: bool,
}

impl Refusal {
    /// It cannot be kept, and no typing on puts it right.
    pub fn new(why: impl Into<String>) -> Self {
        Self {
            why: why.into(),
            unfinished: false,
        }
    }

    /// It cannot be kept as it stands.
    pub fn unfinished(why: impl Into<String>) -> Self {
        Self {
            why: why.into(),
            unfinished: true,
        }
    }
}

/// Works out what is typed in a number field. A program with maths of its own (dittoCAD's exact ones) gives its own.
pub trait Maths {
    /// What `text` comes to in `unit`, or as a plain number where the field has none.
    fn work(&self, text: &str, unit: Option<&Measure>) -> Worked;
}

/// The maths number fields read.
#[derive(Clone)]
pub struct AnyMaths(Rc<dyn Maths>);

impl AnyMaths {
    /// `maths`, to be handed to fields.
    pub fn new(maths: impl Maths + 'static) -> Self {
        Self(Rc::new(maths))
    }

    /// The maths of the fields here.
    pub fn current() -> Self {
        use_context::<Self>().map_or_else(|| Self::new(Sums::default()), |maths| maths.get())
    }
}

impl PartialEq for AnyMaths {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Maths for AnyMaths {
    fn work(&self, text: &str, unit: Option<&Measure>) -> Worked {
        self.0.work(text, unit)
    }
}

/// Gives the number fields in `content` maths of their own, where a program has names or maths of its own.
pub fn with_maths(maths: AnyMaths, content: impl FnOnce()) {
    provide_context(maths, content);
}

/// What sums say when they are wrong.
#[allow(missing_docs)]
pub trait SumWords {
    fn missing_after(&self, what: &str) -> String {
        format!("Something is missing after {what}")
    }
    fn empty(&self) -> String {
        "Something is missing".into()
    }
    fn bracket_open(&self) -> String {
        "A bracket is open".into()
    }
    fn unexpected(&self, what: &str) -> String {
        format!("{what} doesn’t belong here")
    }
    fn unknown(&self, name: &str) -> String {
        format!("{name} is not known here")
    }
    fn other_kind(&self, unit: &str) -> String {
        format!("{unit} measures something else")
    }
    fn by_nought(&self) -> String {
        "This divides by nought".into()
    }
    fn no_number(&self) -> String {
        "This doesn’t come to a number".into()
    }
    fn arguments(&self, function: &str, count: usize) -> String {
        if count == 1 {
            format!("{function} takes one number")
        } else {
            format!("{function} takes {count} numbers or more")
        }
    }
}

struct EnglishSums;

impl SumWords for EnglishSums {}

type Names = dyn Fn(&str, Option<&Measure>) -> Option<f64>;

/// The maths every ditto number field reads: `+ − × ÷`, also `* /`, `^`, brackets, a comma or a point for decimals, units,
/// `pi`, and `sqrt`, `sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `min`, `max`, `round`, `floor`, `ceil` and `abs`.
/// Trigonometry takes an angle, or a plain number as radians.
///
/// A plain number beside a measured one takes the field's unit: in a field of millimetres, `1in + 2` is 27.4.
#[derive(Clone)]
pub struct Sums {
    words: Rc<dyn SumWords>,
    names: Rc<Names>,
}

impl Default for Sums {
    fn default() -> Self {
        Self::new(|_, _| None)
    }
}

impl Sums {
    /// Sums in which `names` gives a parameter's value in the field's unit, or none where there is none by that name.
    pub fn new(names: impl Fn(&str, Option<&Measure>) -> Option<f64> + 'static) -> Self {
        Self {
            words: Rc::new(EnglishSums),
            names: Rc::new(names),
        }
    }

    /// Says what is wrong in these words.
    pub fn words(mut self, words: impl SumWords + 'static) -> Self {
        self.words = Rc::new(words);
        self
    }
}

impl Maths for Sums {
    fn work(&self, text: &str, unit: Option<&Measure>) -> Worked {
        let mut reader = Reader {
            sums: self,
            text: text.chars().collect(),
            unit,
            at: 0,
            depth: 0,
            plain: true,
        };
        match reader.answer() {
            Ok(value) => Worked::Value {
                value,
                plain: reader.plain,
            },
            Err(refusal) => Worked::Wrong(refusal),
        }
    }
}

/// A number, to the `power` of a unit like `of`: in the field's own unit where that is of its kind, else in its kind's
/// own.
#[derive(Clone)]
struct Amount {
    number: f64,
    of: Option<Measure>,
    power: i32,
}

impl Amount {
    fn plain(number: f64) -> Self {
        Self {
            number,
            of: None,
            power: 0,
        }
    }

    fn symbol(&self) -> &str {
        self.of.as_ref().map_or("", Measure::symbol)
    }
}

type Reading = Result<Amount, Refusal>;

struct Reader<'a> {
    sums: &'a Sums,
    text: Vec<char>,
    unit: Option<&'a Measure>,
    at: usize,
    depth: usize,
    /// Whether it was a number alone, perhaps with its sign and its unit.
    plain: bool,
}

impl<'a> Reader<'a> {
    fn words(&self) -> &'a dyn SumWords {
        &*self.sums.words
    }

    fn other_kind(&self, unit: &str) -> Refusal {
        Refusal::new(self.words().other_kind(unit))
    }

    fn no_number(&self) -> Refusal {
        Refusal::new(self.words().no_number())
    }

    fn answer(&mut self) -> Result<f64, Refusal> {
        let value = self.whole()?;
        if !(0..=1).contains(&value.power) {
            return Err(self.no_number());
        }
        // An angle in a field of lengths, and the like: only what the field measures, or a plain number, stands there.
        if let Some(of) = value.of.as_ref().filter(|_| value.power == 1)
            && !self.unit.is_some_and(|unit| of.fits(unit))
        {
            return Err(self.other_kind(of.symbol()));
        }
        if !value.number.is_finite() {
            return Err(self.no_number());
        }
        Ok(value.number)
    }

    fn whole(&mut self) -> Reading {
        self.blank();
        if self.ended() {
            return Err(Refusal::unfinished(self.words().empty()));
        }
        let sum = self.sum()?;
        if self.ended() {
            return Ok(sum);
        }
        let rest: String = self.text[self.at..].iter().collect();
        let rest: String = rest.trim().chars().take(12).collect();
        Err(Refusal::new(self.words().unexpected(&rest)))
    }

    fn ended(&self) -> bool {
        self.at == self.text.len()
    }

    fn here(&self) -> Option<char> {
        self.text.get(self.at).copied()
    }

    fn written(&self, from: usize) -> String {
        self.text[from..self.at].iter().collect()
    }

    fn pass(&mut self, passes: impl Fn(char) -> bool) {
        while self.here().is_some_and(&passes) {
            self.at += 1;
        }
    }

    fn blank(&mut self) {
        self.pass(char::is_whitespace);
    }

    /// The next of `signs`, taken, or none.
    fn sign(&mut self, signs: &str) -> Option<char> {
        self.blank();
        let sign = self.here().filter(|&sign| signs.contains(sign))?;
        self.at += 1;
        Some(sign)
    }

    fn after(&mut self, sign: char, part: fn(&mut Self) -> Reading) -> Reading {
        self.blank();
        if self.ended() {
            return Err(Refusal::unfinished(
                self.words().missing_after(&sign.to_string()),
            ));
        }
        part(self)
    }

    fn sum(&mut self) -> Reading {
        let mut left = self.product()?;
        while let Some(sign) = self.sign("+-−") {
            self.plain = false;
            let right = self.after(sign, Self::product)?;
            left = if sign == '+' {
                self.alike(&left, &right, |a, b| a + b)?
            } else {
                self.alike(&left, &right, |a, b| a - b)?
            };
        }
        Ok(left)
    }

    fn product(&mut self) -> Reading {
        let mut left = self.signed()?;
        while let Some(sign) = self.sign("*×·/÷") {
            self.plain = false;
            let right = self.after(sign, Self::signed)?;
            let times = "*×·".contains(sign);
            if !times && right.number == 0.0 {
                return Err(Refusal::new(self.words().by_nought()));
            }
            if let (Some(one), Some(other)) = (&left.of, &right.of)
                && !one.fits(other)
            {
                return Err(self.other_kind(other.symbol()));
            }
            let (number, power) = if times {
                (left.number * right.number, left.power + right.power)
            } else {
                (left.number / right.number, left.power - right.power)
            };
            left = Amount {
                number,
                of: left.of.or(right.of).filter(|_| power != 0),
                power,
            };
        }
        Ok(left)
    }

    fn signed(&mut self) -> Reading {
        let Some(sign) = self.sign("+-−") else {
            return self.raised();
        };
        let mut amount = self.after(sign, Self::signed)?;
        if sign != '+' {
            amount.number = -amount.number;
        }
        Ok(amount)
    }

    fn raised(&mut self) -> Reading {
        let base = self.single()?;
        let Some(sign) = self.sign("^") else {
            return Ok(base);
        };
        self.plain = false;
        let exponent = self.after(sign, Self::signed)?;
        if exponent.power != 0 {
            return Err(self.other_kind(exponent.symbol()));
        }
        let whole = f64::from(base.power) * exponent.number;
        if whole != whole.round_ties_even() {
            return Err(self.no_number());
        }
        Ok(Amount {
            number: base.number.powf(exponent.number),
            of: base.of.filter(|_| whole != 0.0),
            power: whole as i32,
        })
    }

    fn single(&mut self) -> Reading {
        self.blank();
        let Some(here) = self.here() else {
            return Err(Refusal::unfinished(self.words().empty()));
        };
        match here {
            '(' => {
                self.at += 1;
                self.plain = false;
                let within = self.after(here, Self::sum)?;
                self.close()?;
                Ok(within)
            }
            '0'..='9' | '.' | ',' => self.number(),
            'π' => {
                self.at += 1;
                self.plain = false;
                Ok(Amount::plain(PI))
            }
            _ if here.is_alphabetic() || here == '_' => self.named(),
            _ => Err(Refusal::new(self.words().unexpected(&here.to_string()))),
        }
    }

    fn close(&mut self) -> Result<(), Refusal> {
        if self.sign(")").is_some() {
            return Ok(());
        }
        Err(match self.here() {
            None => Refusal::unfinished(self.words().bracket_open()),
            Some(here) => Refusal::new(self.words().unexpected(&here.to_string())),
        })
    }

    fn digit(&self, at: usize) -> bool {
        self.text.get(at).is_some_and(char::is_ascii_digit)
    }

    fn number(&mut self) -> Reading {
        let from = self.at;
        let digit = |here: char| here.is_ascii_digit();
        self.pass(digit);
        // Within a function's brackets a comma parts its numbers, unless a digit stands against it on both sides.
        let point = match self.here() {
            Some('.') => true,
            Some(',') => {
                self.depth == 0 || self.digit(self.at + 1) && self.at > from && !self.spaced_after()
            }
            _ => false,
        };
        if point {
            self.at += 1;
            self.pass(digit);
        }
        // 1e-3, but not the start of a unit or a name.
        if matches!(self.here(), Some('e' | 'E')) {
            let signed = matches!(self.text.get(self.at + 1), Some('+' | '-'));
            if self.digit(self.at + if signed { 2 } else { 1 }) {
                self.at += 2;
                self.pass(digit);
            }
        }
        let written = self.written(from).replace(',', ".");
        match written.parse() {
            Ok(value) => self.measured(value),
            Err(_) => Err(Refusal {
                why: self.words().unexpected(&written),
                unfinished: written == ".",
            }),
        }
    }

    /// Whether another argument follows further on, `max(1, 2)`: then the commas here part arguments.
    fn spaced_after(&self) -> bool {
        let end = (self.at..self.text.len())
            .find(|&at| self.text[at] == ')')
            .unwrap_or(self.text.len());
        let start = (0..=self.at)
            .rev()
            .find(|&at| self.text[at] == '(')
            .unwrap_or(0);
        let parts = (start..end)
            .filter(|&at| {
                self.text[at] == ','
                    && self.text[at + 1..end]
                        .iter()
                        .find(|here| !here.is_whitespace())
                        .is_some_and(char::is_ascii_digit)
            })
            .count();
        !self.text[self.at..end].contains(&';') && parts == 1
    }

    /// `value` with the unit written after it, if one is.
    fn measured(&mut self, value: f64) -> Reading {
        let before = self.at;
        self.blank();
        let from = self.at;
        match self.here() {
            Some(sign) if "°%\"″'′×".contains(sign) => {
                // 2 × 3 is a product; a × at the very end is the unit of a scale.
                let scale = self.unit == Some(&Measure::TIMES)
                    && self.text[self.at + 1..]
                        .iter()
                        .all(|here| here.is_whitespace());
                if sign != '×' || scale {
                    self.at += 1;
                }
            }
            _ => {
                while self.here().is_some_and(|here| {
                    here.is_alphabetic() || here == '_' || self.at > from && here.is_ascii_digit()
                }) {
                    self.at += 1;
                }
            }
        }
        let written = self.written(from);
        if written.is_empty() {
            self.at = before;
            return Ok(Amount::plain(value));
        }
        let own = self.unit.filter(|unit| unit.named(&written)).cloned();
        let Some(found) = own.or_else(|| {
            Measure::ALL
                .into_iter()
                .find(|measure| measure.named(&written))
        }) else {
            return Err(Refusal {
                why: self.words().unknown(&written),
                unfinished: self.ended(),
            });
        };
        // A share is a plain number everywhere but in a field of shares.
        if found.kind == Kind::Share && self.unit.map(Measure::kind) != Some(Kind::Share) {
            return Ok(Amount::plain(value * found.size));
        }
        let own = self
            .unit
            .filter(|unit| unit.fits(&found))
            .map_or(1.0, Measure::size);
        Ok(Amount {
            number: value * found.size / own,
            of: Some(found),
            power: 1,
        })
    }

    fn named(&mut self) -> Reading {
        let from = self.at;
        self.pass(|here| here.is_alphanumeric() || here == '_');
        let name = self.written(from);
        self.plain = false;
        let function = Function::named(&name.to_lowercase());
        if let Some(function) = function
            && self.sign("(").is_some()
        {
            self.depth += 1;
            let mut given = vec![self.after('(', Self::sum)?];
            while let Some(comma) = self.sign(",;") {
                given.push(self.after(comma, Self::sum)?);
            }
            self.close()?;
            self.depth -= 1;
            let least = function.least();
            if given.len() < least || least == 1 && given.len() > 1 {
                return Err(Refusal::new(self.words().arguments(&name, least)));
            }
            return self.work(function, given);
        }
        if let Some(value) = (self.sums.names)(&name, self.unit) {
            return Ok(Amount {
                number: value,
                of: self.unit.cloned(),
                power: i32::from(self.unit.is_some()),
            });
        }
        if name.to_lowercase() == "pi" {
            return Ok(Amount::plain(PI));
        }
        Err(Refusal {
            why: if function.is_some() {
                self.words().missing_after(&name)
            } else {
                self.words().unknown(&name)
            },
            unfinished: self.ended(),
        })
    }

    fn alike(&self, left: &Amount, right: &Amount, work: impl Fn(f64, f64) -> f64) -> Reading {
        if let (Some(one), Some(other)) = (&left.of, &right.of)
            && (left.power != right.power || !one.fits(other))
        {
            return Err(self.other_kind(other.symbol()));
        }
        let measured = if left.power != 0 { left } else { right };
        if !(0..=1).contains(&measured.power) && left.power != right.power {
            return Err(self.no_number());
        }
        Ok(Amount {
            number: work(left.number, right.number),
            of: measured.of.clone(),
            power: measured.power,
        })
    }

    /// The radians of an angle, or of a plain number.
    fn angle(&self, given: &Amount) -> Result<f64, Refusal> {
        let Some(of) = &given.of else {
            return Ok(given.number);
        };
        if of.kind != Kind::Angle || given.power != 1 {
            return Err(self.other_kind(of.symbol()));
        }
        let own = self
            .unit
            .filter(|unit| unit.fits(of))
            .map_or(1.0, Measure::size);
        Ok(given.number * own)
    }

    /// An angle whose radians `turn` gives, in the field's unit where it is one of angles.
    fn turned(&self, given: &Amount, turn: impl Fn(f64) -> f64) -> Reading {
        if given.power != 0 {
            return Err(self.other_kind(given.symbol()));
        }
        let own = self
            .unit
            .filter(|unit| unit.kind == Kind::Angle)
            .map_or(1.0, Measure::size);
        Ok(Amount {
            number: turn(given.number) / own,
            of: Some(Measure::RADIANS),
            power: 1,
        })
    }

    fn work(&self, function: Function, given: Vec<Amount>) -> Reading {
        let each = |work: fn(f64) -> f64| {
            Ok(Amount {
                number: work(given[0].number),
                ..given[0].clone()
            })
        };
        let of_angle = |work: fn(f64) -> f64| Ok(Amount::plain(work(self.angle(&given[0])?)));
        let among = |work: fn(f64, f64) -> f64| {
            given[1..]
                .iter()
                .try_fold(given[0].clone(), |one, other| self.alike(&one, other, work))
        };
        match function {
            Function::Sqrt => {
                let given = &given[0];
                if given.power % 2 != 0 {
                    return Err(self.no_number());
                }
                Ok(Amount {
                    number: given.number.sqrt(),
                    of: given.of.clone(),
                    power: given.power / 2,
                })
            }
            Function::Sin => of_angle(f64::sin),
            Function::Cos => of_angle(f64::cos),
            Function::Tan => of_angle(f64::tan),
            Function::Asin => self.turned(&given[0], f64::asin),
            Function::Acos => self.turned(&given[0], f64::acos),
            Function::Atan => self.turned(&given[0], f64::atan),
            Function::Min => among(f64::min),
            Function::Max => among(f64::max),
            Function::Round => each(f64::round_ties_even),
            Function::Floor => each(f64::floor),
            Function::Ceil => each(f64::ceil),
            Function::Abs => each(f64::abs),
        }
    }
}

#[derive(Clone, Copy)]
enum Function {
    Sqrt,
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Min,
    Max,
    Round,
    Floor,
    Ceil,
    Abs,
}

impl Function {
    fn named(name: &str) -> Option<Self> {
        Some(match name {
            "sqrt" => Self::Sqrt,
            "sin" => Self::Sin,
            "cos" => Self::Cos,
            "tan" => Self::Tan,
            "asin" => Self::Asin,
            "acos" => Self::Acos,
            "atan" => Self::Atan,
            "min" => Self::Min,
            "max" => Self::Max,
            "round" => Self::Round,
            "floor" => Self::Floor,
            "ceil" => Self::Ceil,
            "abs" => Self::Abs,
            _ => return None,
        })
    }

    const fn least(self) -> usize {
        match self {
            Self::Min | Self::Max => 2,
            _ => 1,
        }
    }
}

/// `value` in the fewest digits that say it, with at most `decimals` after the point, a half rounding away from nought.
pub fn written_number(value: f64, decimals: usize) -> String {
    let steps = (value.abs() * 10_f64.powi(decimals as i32) + 0.5).floor();
    // Past what a double counts one by one there are no decimals to round.
    if value.is_nan() || steps >= 9e15 {
        return value.to_string();
    }
    let digits = format!("{:0>1$}", steps as u64, decimals + 1);
    let (whole, part) = digits.split_at(digits.len() - decimals);
    let part = part.trim_end_matches('0');
    let sign = if value < 0.0 && steps > 0.0 { "-" } else { "" };
    let point = if part.is_empty() { "" } else { "." };
    format!("{sign}{whole}{point}{part}")
}

/// `value` with no more digits than a sum of written numbers has.
pub(crate) fn settled(value: f64) -> f64 {
    written_number(value, 9).parse().unwrap_or(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sums() -> Sums {
        Sums::new(|name, _| (name == "width").then_some(48.0))
    }

    fn value(text: &str, unit: Option<&Measure>) -> f64 {
        match sums().work(text, unit) {
            Worked::Value { value, .. } => value,
            Worked::Wrong(refusal) => panic!("{text}: {}", refusal.why),
        }
    }

    fn wrong(text: &str, unit: Option<&Measure>) -> Refusal {
        match sums().work(text, unit) {
            Worked::Value { value, .. } => panic!("{text}: {value}"),
            Worked::Wrong(refusal) => refusal,
        }
    }

    fn near(expected: f64, actual: f64) {
        assert!((expected - actual).abs() < 1e-9, "{expected} {actual}");
    }

    const MM: Option<&Measure> = Some(&Measure::MILLIMETRES);

    #[test]
    fn works_out_sums() {
        for (expected, text) in [
            (24.0, "20 + 4"),
            (14.0, "2+3*4"),
            (20.0, "(2+3)×4"),
            (-2.0, "4 − 6"),
            (2.5, "5 ÷ 2"),
            (-9.0, "-3^2"),
            (512.0, "2^3^2"),
            (1.5, "1,5"),
            (0.5, ".5"),
            (0.001, "1e-3"),
            (2.0 * PI, "2*pi"),
            (2.0 * PI, "2*π"),
        ] {
            near(expected, value(text, None));
        }
    }

    #[test]
    fn reads_every_unit_of_its_kind() {
        near(25.4, value("1in", MM));
        near(27.4, value("1in + 2", MM));
        near(10.0, value("1 cm", MM));
        near(12.0, value("50% * 24", MM));
        for (expected, text, unit) in [
            (180.0, "3.141592653589793 rad", Measure::DEGREES),
            (90.0, "90°", Measure::DEGREES),
            (50.0, "50%", Measure::PERCENT),
            (1.5, "1500 ms", Measure::SECONDS),
            (2.0, "2×", Measure::TIMES),
            (6.0, "2 × 3", Measure::TIMES),
        ] {
            near(expected, value(text, Some(&unit)));
        }
    }

    #[test]
    fn functions() {
        near(4.0, value("sqrt(16)", None));
        near(5.0, value("sqrt(3mm*3mm + 4mm*4mm)", MM));
        near(5.0, value("10 * sin(30°)", MM));
        near(30.0, value("asin(0.5)", Some(&Measure::DEGREES)));
        near(3.0, value("max(1, 2, 3)", None));
        near(1.0, value("min(1,2)", None));
        near(2.5, value("min(2,5; 7)", None));
        near(25.4, value("max(1in, 2)", MM));
        near(3.0, value("round(2.6)", None));
        near(3.0, value("abs(-3)", None));
    }

    #[test]
    fn names_and_what_is_kept() {
        near(24.0, value("width / 2", MM));
        for (text, expected) in [("-24 mm", true), ("20 + 4", false)] {
            assert!(
                matches!(sums().work(text, MM), Worked::Value { plain, .. } if plain == expected)
            );
        }
    }

    #[test]
    fn says_what_is_wrong() {
        assert_eq!(
            wrong("20 +", MM),
            Refusal::unfinished("Something is missing after +")
        );
        assert_eq!(
            wrong("(2 + 3", MM),
            Refusal::unfinished("A bracket is open")
        );
        assert_eq!(wrong("4 / 0", MM), Refusal::new("This divides by nought"));
        assert_eq!(wrong("30°", MM), Refusal::new("° measures something else"));
        assert_eq!(
            wrong("heigth * 2", MM),
            Refusal::new("heigth is not known here")
        );
        assert!(wrong("wid", MM).unfinished);
        assert!(!wrong("2 3", MM).unfinished);
        assert!(!wrong("2mm * 3mm", MM).unfinished);
        assert!(!wrong("5mm", None).unfinished);
        assert!(wrong("", MM).unfinished);
    }

    #[test]
    fn writes_the_fewest_digits() {
        for (expected, value, decimals) in [
            ("24", 24.0, 4),
            ("0.2", 0.1 + 0.1, 4),
            ("12.4", 12.4000001, 4),
            ("0", -0.00001, 4),
            ("-8", -8.0, 4),
            ("3", 2.6, 0),
            ("0.0625", 0.0625, 4),
            ("1000000", 1e6, 4),
        ] {
            assert_eq!(expected, written_number(value, decimals));
        }
    }
}
