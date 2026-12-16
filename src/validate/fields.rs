//! Per-field layout and font checks behind [`crate::validate::validate`].
//! One message per field so the score author knows exactly what to fix.

use crate::fonts;
use crate::model::{Layout, Pane, PaneKind};

/// Canvas dimensions: one `> 0` and one evenness message per field.
pub(super) fn check_canvas(problems: &mut Vec<String>, layout: &Layout) {
    if layout.width == 0 {
        problems.push(format!("layout.width must be > 0 (got {})", layout.width));
    }
    if layout.height == 0 {
        problems.push(format!("layout.height must be > 0 (got {})", layout.height));
    }
    if layout.width % 2 == 1 {
        problems.push(format!("layout.width must be even (got {})", layout.width));
    }
    if layout.height % 2 == 1 {
        problems.push(format!(
            "layout.height must be even (got {})",
            layout.height
        ));
    }
}

/// Pane rectangle: one `> 0` message per field that is zero.
pub(super) fn check_pane_size(problems: &mut Vec<String>, pane: &Pane) {
    if pane.width == 0 {
        problems.push(format!(
            "pane '{}': width must be > 0 (got {})",
            pane.id, pane.width
        ));
    }
    if pane.height == 0 {
        problems.push(format!(
            "pane '{}': height must be > 0 (got {})",
            pane.id, pane.height
        ));
    }
}

/// Layout `font_size`: `Some(0)` is rejected; absent stays valid (default 16).
/// Returns true when a problem was reported.
pub(super) fn check_layout_font_size(problems: &mut Vec<String>, layout: &Layout) -> bool {
    if layout.font_size == Some(0) {
        problems.push("layout.font_size must be > 0 (got 0)".to_string());
        return true;
    }
    false
}

/// Terminal pane `font_size`: same rule, pane-scoped. Browser panes ignore it.
/// Returns true when a problem was reported.
pub(super) fn check_pane_font_size(problems: &mut Vec<String>, pane: &Pane) -> bool {
    if pane.kind != PaneKind::Terminal {
        return false;
    }
    if pane.font_size == Some(0) {
        problems.push(format!("pane '{}': font_size must be > 0 (got 0)", pane.id));
        return true;
    }
    false
}

/// Layout `line_height`: any finite number above 0 is valid (no clamping —
/// values below 0.5 render as written). Returns true when reported.
pub(super) fn check_line_height(problems: &mut Vec<String>, layout: &Layout) -> bool {
    let value = layout.line_height;
    if !value.is_finite() || value <= 0.0 {
        problems.push(format!(
            "layout.line_height must be a number above 0 (got {value})"
        ));
        return true;
    }
    false
}

/// Whether the layout-level font settings already failed: terminal grid
/// checks stop, since the grid would be derived from a rejected value.
pub(super) fn layout_font_invalid(layout: &Layout) -> bool {
    layout.font_size == Some(0) || !layout.line_height.is_finite() || layout.line_height <= 0.0
}

/// Layout `font_family`: when set it must name a bundled font.
pub(super) fn check_layout_font_family(problems: &mut Vec<String>, layout: &Layout) {
    if let Some(name) = layout.font_family.as_deref() {
        if !fonts::is_bundled(name) {
            problems.push(fonts::layout_family_problem(name));
        }
    }
}

/// Terminal pane `font_family`: when set it must name a bundled font, even
/// when the pane also sets a `font_file`. Browser panes ignore it.
pub(super) fn check_pane_font_family(problems: &mut Vec<String>, pane: &Pane) {
    if pane.kind != PaneKind::Terminal {
        return;
    }
    if let Some(name) = pane.font_family.as_deref() {
        if !fonts::is_bundled(name) {
            problems.push(fonts::pane_family_problem(&pane.id, name));
        }
    }
}
