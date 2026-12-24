//! The colours of the ditto design standard (its `tokens.json`), and the only file of the parts with a colour in it.

use std::sync::LazyLock;

use compost_ui::Color;

/// Every colour the parts are drawn in, by what it is for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DittoColors {
    /// The one main action, the chosen option, focus rings, links and panel headings. Text or icons on any surface token.
    pub primary: Color,
    /// Text and icons on primary.
    pub on_primary: Color,
    /// The active tool, the lit row in a popup, the filled part of a number field. The same as `secondary_container`: everything chosen has one colour.
    pub primary_container: Color,
    /// Text and icons on primaryContainer.
    pub on_primary_container: Color,
    /// Selected rows, selected chips, the rail's pill.
    pub secondary_container: Color,
    /// Text and icons on secondaryContainer.
    pub on_secondary_container: Color,
    /// Second voice: things that come from outside, such as a board, a remote, a linked document.
    pub tertiary: Color,
    /// Ground of tertiary badges.
    pub tertiary_container: Color,
    /// Text on tertiary-container.
    pub on_tertiary_container: Color,
    /// The icon family's violet. Icons, splash art and glow only, never text or controls.
    pub violet: Color,
    /// Window ground, viewport, the front tab.
    pub surface: Color,
    /// Wells: every field, slider track, code block.
    pub surface_lowest: Color,
    /// Docked panels, page cards. Under floating.
    pub surface_low: Color,
    /// The title bar. Under bar and popup.
    pub surface_container: Color,
    /// Hover on surface-low. Popups in Contrast.
    pub surface_high: Color,
    /// Hover on raised things, unselected segments, tooltips.
    pub surface_highest: Color,
    /// The lifted row or tab while it is dragged.
    pub surface_bright: Color,
    /// Body text, values, titles on every surface token.
    pub on_surface: Color,
    /// Labels, captions, resting icons on every surface token.
    pub on_surface_variant: Color,
    /// Borders that carry meaning: unchecked boxes, hovered fields. 3:1 on every surface token.
    pub outline: Color,
    /// Hairlines: rules, the outline of a resting chip, a divider between sections.
    pub outline_variant: Color,
    /// Snackbars on pages.
    pub inverse_surface: Color,
    /// Text on inverse-surface.
    pub inverse_on_surface: Color,
    /// Something failed. Never for a warning.
    pub error: Color,
    /// Ground of error badges and the recording state.
    pub error_container: Color,
    /// Text on error-container.
    pub on_error_container: Color,
    /// Worth knowing, nothing failed. Drivable and changed marks.
    pub warning: Color,
    /// Ground of warning notices and badges.
    pub warning_container: Color,
    /// Text on warning-container.
    pub on_warning_container: Color,
    /// Done, connected, up to date. Always with a word or an icon.
    pub success: Color,
    /// Ground of success badges.
    pub success_container: Color,
    /// X: gizmo, grid axis, the letter of an X field.
    pub axis_x: Color,
    /// Y, as above.
    pub axis_y: Color,
    /// Z, as above.
    pub axis_z: Color,
    /// Selection outline in a viewport full of coloured things (moonshine). Lavender elsewhere.
    pub pick: Color,
    /// What a cut takes away, drawn see-through.
    pub cut: Color,
    /// Construction geometry and constraints.
    pub constructing: Color,
    /// Code: the ground behind it. isycat.
    pub syntax_ground: Color,
    /// Code: the line the caret is on. isycat.
    pub syntax_line: Color,
    /// Code: plain text and operators. isycat.
    pub syntax_text: Color,
    /// Code: keywords, bold. isycat.
    pub syntax_keyword: Color,
    /// Code: the name where a function is declared. isycat.
    pub syntax_declaration: Color,
    /// Code: a function where it is called. isycat.
    pub syntax_function: Color,
    /// Code: static and companion functions, in italics. isycat.
    pub syntax_static: Color,
    /// Code: fields and properties. isycat.
    pub syntax_field: Color,
    /// Code: local variables. isycat.
    pub syntax_local: Color,
    /// Code: parameters. isycat.
    pub syntax_parameter: Color,
    /// Code: annotations. isycat.
    pub syntax_annotation: Color,
    /// Code: types and type parameters. isycat.
    pub syntax_type: Color,
    /// Code: strings. isycat.
    pub syntax_string: Color,
    /// Code: numbers. isycat.
    pub syntax_number: Color,
    /// Code: comments, in italics. isycat.
    pub syntax_comment: Color,
    /// Code: ground of an added line. isycat.
    pub syntax_added: Color,
    /// Code: ground of a changed line. isycat.
    pub syntax_modified: Color,
    /// Laid over any surface under the pointer.
    pub state_hover: Color,
    /// Laid over any surface while pressed.
    pub state_pressed: Color,
    /// The one ground of every panel, bar, menu and popup: 90%, never blurred. Solid in Contrast.
    pub glass: Color,
    /// The ground of every dialog, 80%, with what lies behind it blurred (`backdrop`). Where nothing blurs, dialogs take `glass`.
    pub dialog: Color,
    /// A card on the window's own ground.
    pub card: Color,
    /// The thin line round what floats over a viewport or canvas, and round menus and dialogs. Never round a card, a page area or a docked panel.
    pub line: Color,
    /// The 2 px line round a panel, bar or box that ends in an answer: the full accent, with an 18 px glow of the accent at 22%. Takes the place of line.
    pub line_tool: Color,
    /// Fields, tracks and segment troughs inside a see-through panel.
    pub well: Color,
    /// A resting button inside a see-through panel.
    pub raised: Color,
    /// Words and icons on primaryContainer, and the word of the current tab.
    pub accent_text: Color,
    /// The outline of a resting field. Clear in Dark, a breath in Light, drawn in Contrast.
    pub edge: Color,
    /// Behind a dialog that must be answered.
    pub scrim: Color,
    /// The halo of expression level 3. Nowhere else.
    pub glow: Color,
}

/// A colour from its alpha, red, green and blue, two hexadecimal digits each.
pub(crate) fn argb(value: u32) -> Color {
    let [alpha, red, green, blue] = value.to_be_bytes();
    Color::from_srgba8(red, green, blue, alpha)
}

/// The colours of the Dark scheme.
pub static DARK_COLORS: LazyLock<DittoColors> = LazyLock::new(|| DittoColors {
    primary: argb(0xFFBCB1F1),
    on_primary: argb(0xFF1F1650),
    primary_container: argb(0xFF37364B),
    on_primary_container: argb(0xFFE4DDFF),
    secondary_container: argb(0xFF37364B),
    on_secondary_container: argb(0xFFE4DDFF),
    tertiary: argb(0xFF9FD0E0),
    tertiary_container: argb(0xFF1E4652),
    on_tertiary_container: argb(0xFFC7ECF9),
    violet: argb(0xFF8F63FF),
    surface: argb(0xFF111118),
    surface_lowest: argb(0xFF0D0C13),
    surface_low: argb(0xFF15151D),
    surface_container: argb(0xFF1D1C28),
    surface_high: argb(0xFF242330),
    surface_highest: argb(0xFF2B2A3A),
    surface_bright: argb(0xFF313040),
    on_surface: argb(0xFFECEBF5),
    on_surface_variant: argb(0xFFA9A7C1),
    outline: argb(0xFF7E7C96),
    outline_variant: argb(0xFF363545),
    inverse_surface: argb(0xFFECEBF5),
    inverse_on_surface: argb(0xFF1D1C28),
    error: argb(0xFFF2B8B5),
    error_container: argb(0xFF5C1A24),
    on_error_container: argb(0xFFFFD9DE),
    warning: argb(0xFFF2C14E),
    warning_container: argb(0xFF4A3B12),
    on_warning_container: argb(0xFFFFE3A3),
    success: argb(0xFF9FD9A8),
    success_container: argb(0xFF1F3D2B),
    axis_x: argb(0xFFE5534B),
    axis_y: argb(0xFF57AB5A),
    axis_z: argb(0xFF6B9CF6),
    pick: argb(0xFFFFB35C),
    cut: argb(0xFFDC5050),
    constructing: argb(0xFFDAAA3F),
    syntax_ground: argb(0xFF131212),
    syntax_line: argb(0xFF1F1E1F),
    syntax_text: argb(0xFFCCCCCC),
    syntax_keyword: argb(0xFF9A74B1),
    syntax_declaration: argb(0xFFDDDDDD),
    syntax_function: argb(0xFFC0A5DC),
    syntax_static: argb(0xFFD8CAF3),
    syntax_field: argb(0xFFDFD1FA),
    syntax_local: argb(0xFFC8B9EA),
    syntax_parameter: argb(0xFFE5E5E5),
    syntax_annotation: argb(0xFFA9A0E2),
    syntax_type: argb(0xFF4D9DC1),
    syntax_string: argb(0xFF9B8DC6),
    syntax_number: argb(0xFFAF9BD2),
    syntax_comment: argb(0xFF8A87BE),
    syntax_added: argb(0xFF1D2B1D),
    syntax_modified: argb(0xFF1F303B),
    state_hover: argb(0x1C968CD7),
    state_pressed: argb(0x2E968CD7),
    glass: argb(0xE615151D),
    dialog: argb(0xCC15151D),
    card: argb(0xC71D1C28),
    line: argb(0xB849475E),
    line_tool: argb(0xFFBCB1F1),
    well: argb(0x4C000000),
    raised: argb(0x1F756D9D),
    accent_text: argb(0xFFD3CAF5),
    edge: argb(0x00000000),
    scrim: argb(0x8F08080C),
    glow: argb(0x8C8F63FF),
});

/// The colours of the Light scheme.
pub static LIGHT_COLORS: LazyLock<DittoColors> = LazyLock::new(|| DittoColors {
    primary: argb(0xFF5D50A8),
    on_primary: argb(0xFFFFFFFF),
    primary_container: argb(0xFFE4DEF6),
    on_primary_container: argb(0xFF1D1A33),
    secondary_container: argb(0xFFE4DEF6),
    on_secondary_container: argb(0xFF1D1A33),
    tertiary: argb(0xFF2E6574),
    tertiary_container: argb(0xFFC7ECF9),
    on_tertiary_container: argb(0xFF001F27),
    violet: argb(0xFF7A4DF0),
    surface: argb(0xFFFCF8FF),
    surface_lowest: argb(0xFFFFFFFF),
    surface_low: argb(0xFFF6F2FC),
    surface_container: argb(0xFFF0ECF6),
    surface_high: argb(0xFFEBE6F1),
    surface_highest: argb(0xFFE5E0EB),
    surface_bright: argb(0xFFFFFFFF),
    on_surface: argb(0xFF1C1B22),
    on_surface_variant: argb(0xFF48454F),
    outline: argb(0xFF79767F),
    outline_variant: argb(0xFFCAC4D0),
    inverse_surface: argb(0xFF313037),
    inverse_on_surface: argb(0xFFF3EFF7),
    error: argb(0xFFBA1A1A),
    error_container: argb(0xFFFFDAD6),
    on_error_container: argb(0xFF410002),
    warning: argb(0xFF7A5900),
    warning_container: argb(0xFFFFDF9E),
    on_warning_container: argb(0xFF261A00),
    success: argb(0xFF1F6C3B),
    success_container: argb(0xFFC8EFD3),
    axis_x: argb(0xFFC62828),
    axis_y: argb(0xFF2E7D32),
    axis_z: argb(0xFF1D5FD6),
    pick: argb(0xFFB45F00),
    cut: argb(0xFFB3261E),
    constructing: argb(0xFF7A5900),
    syntax_ground: argb(0xFFFBFAFF),
    syntax_line: argb(0xFFF1EEFB),
    syntax_text: argb(0xFF33313C),
    syntax_keyword: argb(0xFF6D3F8A),
    syntax_declaration: argb(0xFF1C1B22),
    syntax_function: argb(0xFF6A3FA0),
    syntax_static: argb(0xFF57408F),
    syntax_field: argb(0xFF4B3A86),
    syntax_local: argb(0xFF53439A),
    syntax_parameter: argb(0xFF2B2933),
    syntax_annotation: argb(0xFF5A4BB0),
    syntax_type: argb(0xFF1F6787),
    syntax_string: argb(0xFF5F4FA0),
    syntax_number: argb(0xFF66509A),
    syntax_comment: argb(0xFF6360A0),
    syntax_added: argb(0xFFDCF3DC),
    syntax_modified: argb(0xFFD9ECF7),
    state_hover: argb(0x121C1B22),
    state_pressed: argb(0x1F1C1B22),
    glass: argb(0xE6F6F2FC),
    dialog: argb(0xCCF6F2FC),
    card: argb(0xC7F0ECF6),
    line: argb(0xB8B9B2CC),
    line_tool: argb(0xFF5849B8),
    well: argb(0x9EFFFFFF),
    raised: argb(0x171C1B22),
    accent_text: argb(0xFF3D3186),
    edge: argb(0x1A1C1B22),
    scrim: argb(0x661C1B22),
    glow: argb(0x597A4DF0),
});

/// The colours of the Contrast scheme.
pub static CONTRAST_COLORS: LazyLock<DittoColors> = LazyLock::new(|| DittoColors {
    primary: argb(0xFFD9D0FF),
    on_primary: argb(0xFF0B0430),
    primary_container: argb(0xFF45435F),
    on_primary_container: argb(0xFFFFFFFF),
    secondary_container: argb(0xFF45435F),
    on_secondary_container: argb(0xFFFFFFFF),
    tertiary: argb(0xFFBDEEFF),
    tertiary_container: argb(0xFF123C48),
    on_tertiary_container: argb(0xFFFFFFFF),
    violet: argb(0xFFB79BFF),
    surface: argb(0xFF08080C),
    surface_lowest: argb(0xFF000000),
    surface_low: argb(0xFF0D0D13),
    surface_container: argb(0xFF14131C),
    surface_high: argb(0xFF1C1B26),
    surface_highest: argb(0xFF262533),
    surface_bright: argb(0xFF33313F),
    on_surface: argb(0xFFFFFFFF),
    on_surface_variant: argb(0xFFD8D6EA),
    outline: argb(0xFFB9B7D0),
    outline_variant: argb(0xFF8D8BA6),
    inverse_surface: argb(0xFFFFFFFF),
    inverse_on_surface: argb(0xFF000000),
    error: argb(0xFFFFD2CF),
    error_container: argb(0xFF6B0F1C),
    on_error_container: argb(0xFFFFFFFF),
    warning: argb(0xFFFFD66E),
    warning_container: argb(0xFF4D3A00),
    on_warning_container: argb(0xFFFFFFFF),
    success: argb(0xFFB9F5C2),
    success_container: argb(0xFF133A22),
    axis_x: argb(0xFFFF8080),
    axis_y: argb(0xFF8DF07F),
    axis_z: argb(0xFF86B0FF),
    pick: argb(0xFFFFC98A),
    cut: argb(0xFFFF8A8A),
    constructing: argb(0xFFFFD66E),
    syntax_ground: argb(0xFF000000),
    syntax_line: argb(0xFF1C1B26),
    syntax_text: argb(0xFFFFFFFF),
    syntax_keyword: argb(0xFFD9B8F0),
    syntax_declaration: argb(0xFFFFFFFF),
    syntax_function: argb(0xFFDCC8F5),
    syntax_static: argb(0xFFECE2FF),
    syntax_field: argb(0xFFEFE6FF),
    syntax_local: argb(0xFFE2D7FB),
    syntax_parameter: argb(0xFFFFFFFF),
    syntax_annotation: argb(0xFFCFC8FF),
    syntax_type: argb(0xFF9ED8F2),
    syntax_string: argb(0xFFCBBFF0),
    syntax_number: argb(0xFFD8C9F5),
    syntax_comment: argb(0xFFBAB7EA),
    syntax_added: argb(0xFF0D2A0D),
    syntax_modified: argb(0xFF0C2A3D),
    state_hover: argb(0x24FFFFFF),
    state_pressed: argb(0x38FFFFFF),
    glass: argb(0xFF14131C),
    dialog: argb(0xFF14131C),
    card: argb(0xFF14131C),
    line: argb(0xFFB9B7D0),
    line_tool: argb(0xFFFFFFFF),
    well: argb(0xFF000000),
    raised: argb(0xFF262533),
    accent_text: argb(0xFFFFFFFF),
    edge: argb(0xFF8D8BA6),
    scrim: argb(0xBF000000),
    glow: argb(0x00000000),
});

fn oklab(color: Color) -> [f32; 4] {
    let Color { r, g, b, a } = color;
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
        a,
    ]
}

/// The colour `part` of the way from one to another, as Compose mixes them: in Oklab.
pub(crate) fn lerp(from: Color, to: Color, part: f32) -> Color {
    let [from, to] = [oklab(from), oklab(to)];
    let [light, green, blue, alpha] =
        std::array::from_fn(|i| from[i] + (to[i] - from[i]) * part);
    let l = (light + 0.396_337_78 * green + 0.215_803_76 * blue).powi(3);
    let m = (light - 0.105_561_346 * green - 0.063_854_17 * blue).powi(3);
    let s = (light - 0.089_484_18 * green - 1.291_485_5 * blue).powi(3);
    Color::new(
        (4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s).clamp(0.0, 1.0),
        (-1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s).clamp(0.0, 1.0),
        (-0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s).clamp(0.0, 1.0),
        alpha,
    )
}

/// X, Y and Z of the handles on a model and of the view cube, the same in every scheme as they lie on the model:
/// dittoCAD's own.
pub(crate) fn handle_axes() -> [Color; 3] {
    [0xFFE5534B, 0xFF57AB5A, 0xFF539BF5].map(argb)
}

/// What a node's title stands on: `of` the kind of work it does, deeper and greyer than any socket so the two are
/// never read as each other.
pub(crate) fn node_ground(of: Color) -> Color {
    lerp(argb(0xFF15151D), of, 0.62)
}

pub(crate) fn node_grounds() -> [Color; 7] {
    [
        0xFF1F8A70, 0xFF8A8433, 0xFF5F6885, 0xFFA8681E, 0xFFB0486B, 0xFF9E3FA8, 0xFF2E8B57,
    ]
    .map(argb)
}
