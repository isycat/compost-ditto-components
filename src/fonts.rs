//! The fonts the parts write in.

use compost_components::md3::text::{read_font_system, write_font_system};

/// The families the parts write in. Roboto Flex is variable: titles are set wider, not bigger, so each width it is
/// drawn at is a family of its own here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DittoFonts {
    /// The family of everything that has none of its own below.
    pub sans: Option<&'static str>,
    /// [`sans`](Self::sans) a little wider, for a panel's title.
    pub sans_wide: Option<&'static str>,
    /// [`sans`](Self::sans) wider still, for the large headings.
    pub sans_wider: Option<&'static str>,
    /// Keys, ids and paths.
    pub mono: Option<&'static str>,
    /// Code.
    pub code: Option<&'static str>,
}

impl DittoFonts {
    /// The library's own fonts, which it carries.
    pub const CARRIED: Self = Self {
        sans: Some("Ditto Sans"),
        sans_wide: Some("Ditto Sans Wide"),
        sans_wider: Some("Ditto Sans Wider"),
        mono: Some("JetBrains Mono"),
        code: Some("Source Code Pro ExtraLight"),
    };

    /// The system's own families.
    pub const SYSTEM: Self = Self {
        sans: None,
        sans_wide: None,
        sans_wider: None,
        mono: Some("monospace"),
        code: Some("monospace"),
    };
}

const FILES: [&[u8]; 6] = [
    include_bytes!("../fonts/ditto-sans.ttf"),
    include_bytes!("../fonts/ditto-sans-wide.ttf"),
    include_bytes!("../fonts/ditto-sans-wider.ttf"),
    include_bytes!("../fonts/jetbrains-mono.ttf"),
    include_bytes!("../fonts/source-code-pro.ttf"),
    include_bytes!("../fonts/source-code-pro-italic.ttf"),
];

/// Makes the carried fonts known to the window's text, once.
pub(crate) fn carry() {
    let known = read_font_system().db().faces().any(|face| {
        face.families
            .iter()
            .any(|(name, _)| Some(name.as_str()) == DittoFonts::CARRIED.sans)
    });
    if known {
        return;
    }
    let mut fonts = write_font_system();
    for file in FILES {
        fonts.db_mut().load_font_data(file.to_vec());
    }
}
