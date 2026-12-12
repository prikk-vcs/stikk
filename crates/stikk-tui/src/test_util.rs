//! Test-only helpers shared across the crate's render tests.

use ratatui::buffer::Buffer;

/// Flatten a rendered [`Buffer`] into a newline-separated string, for `contains`-style assertions in
/// render tests (design TS-01 uses `ratatui`'s `TestBackend`, so tests never need a real terminal).
pub(crate) fn buffer_text(buffer: &Buffer) -> String {
    let area = buffer.area;
    let mut out = String::new();
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            if let Some(cell) = buffer.cell((x, y)) {
                out.push_str(cell.symbol());
            }
        }
        out.push('\n');
    }
    out
}

/// **A surface already scrolled to `offset`**, for a test that draws one frame at a position.
///
/// The offsets live in the drawing now (RFC 067 decision 4), so a renderer test makes its own
/// instead of reaching into an `App` that no longer holds any.
pub(crate) fn scrolled_to(offset: usize) -> crate::overlay::Scroll {
    let scrolled = crate::overlay::Scroll::default();
    scrolled.set_offset(offset);
    scrolled
}

/// **A screen with its box border dropped and its whitespace collapsed**, so a sentence that
/// wrapped across rows still matches a `contains` assertion.
///
/// Every view wraps prose, so a test that asserts a phrase has to read the screen this way or
/// assert only the fragments that happen to fit one row -- which is an assertion about the
/// terminal's width, not about what the view said.
pub(crate) fn flattened(screen: &str) -> String {
    screen
        .chars()
        .filter(|c| {
            !matches!(
                c,
                '\u{2502}' | '\u{250c}' | '\u{2510}' | '\u{2518}' | '\u{2514}' | '\u{2500}'
            )
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
