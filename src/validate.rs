//! Static validation of a [`Score`] — the engine behind CLI checks and the
//! pre-capture gate.
//!
//! Pure and dependency-free: returns the list of problems found (empty = valid)
//! so it is trivially unit-testable and reusable by `export`.

use crate::export::geometry;
use crate::model::{Pane, PaneKind, Score, Step};

/// Validate a score, returning a human-readable problem for each issue found.
/// An empty result means the score is valid.
pub fn validate(score: &Score) -> Vec<String> {
    let mut problems = Vec::new();
    check_env(&mut problems, score);
    check_layout(&mut problems, &score.layout);
    check_timeline(&mut problems, score);
    problems
}

/// Required environment (provided at export time, not stored).
fn check_env(problems: &mut Vec<String>, score: &Score) {
    if let Some(env) = &score.env {
        for var in &env.requires {
            if std::env::var(var).is_err() {
                problems.push(format!(
                    "env: required variable ${var} is not set (export reads it from your environment)"
                ));
            }
        }
    }
}

/// Canvas dimensions plus every pane on it.
fn check_layout(problems: &mut Vec<String>, layout: &crate::model::Layout) {
    if layout.width == 0 || layout.height == 0 {
        problems.push(format!(
            "layout: width and height must be > 0 (got {}x{})",
            layout.width, layout.height
        ));
    }
    if layout.width % 2 == 1 || layout.height % 2 == 1 {
        problems.push(format!(
            "layout: width and height must be even (got {}x{})",
            layout.width, layout.height
        ));
    }
    if layout.fps == 0 {
        problems.push("layout: fps must be > 0".to_string());
    }
    if layout.panes.is_empty() {
        problems.push("layout: at least one pane is required".to_string());
    }
    let mut seen = std::collections::HashSet::new();
    for pane in &layout.panes {
        check_pane(problems, pane, layout, &mut seen);
    }
}

/// One pane: identity, bounds, kind requirements and the terminal grid.
fn check_pane<'a>(
    problems: &mut Vec<String>,
    pane: &'a Pane,
    layout: &crate::model::Layout,
    seen: &mut std::collections::HashSet<&'a str>,
) {
    let id = &pane.id;
    if !seen.insert(id.as_str()) {
        problems.push(format!("pane '{id}': duplicate id"));
    }
    if pane.width == 0 || pane.height == 0 {
        problems.push(format!("pane '{id}': width and height must be > 0"));
    }
    // Use u64 math to avoid overflow on absurd values.
    let (right, bottom) = (
        pane.x as u64 + pane.width as u64,
        pane.y as u64 + pane.height as u64,
    );
    if right > layout.width as u64 || bottom > layout.height as u64 {
        problems.push(format!(
            "pane '{id}': extends beyond the {}x{} canvas (x={}, y={}, w={}, h={})",
            layout.width, layout.height, pane.x, pane.y, pane.width, pane.height
        ));
    }
    if pane.kind == PaneKind::Browser && pane.url.is_none() {
        problems.push(format!("pane '{id}': browser panes require a `url`"));
    }
    if pane.kind == PaneKind::Terminal {
        check_terminal_grid(problems, pane, layout);
    }
}

/// Timeline (focus state machine + pane references).
fn check_timeline(problems: &mut Vec<String>, score: &Score) {
    let layout = &score.layout;
    let kind_of = |id: &str| layout.panes.iter().find(|p| p.id == id).map(|p| p.kind);
    let mut focused: Option<&str> = None;
    for (i, step) in score.timeline.iter().enumerate() {
        check_step(
            problems,
            &format!("timeline[{i}]"),
            step,
            &mut focused,
            &kind_of,
        );
    }
}

/// One timeline step against the focus state machine.
fn check_step<'a>(
    problems: &mut Vec<String>,
    at: &str,
    step: &'a Step,
    focused: &mut Option<&'a str>,
    kind_of: &impl Fn(&str) -> Option<PaneKind>,
) {
    match step {
        Step::Focus { pane } => {
            if let Some(pane_id) = pane {
                match kind_of(pane_id) {
                    None => {
                        problems.push(format!("{at}: focus references unknown pane '{pane_id}'"))
                    }
                    Some(_) => *focused = Some(pane_id.as_str()),
                }
            } else {
                problems.push(format!("{at}: focus must reference a 'pane'"));
            }
        }
        Step::Type { .. } | Step::Keypress { .. } | Step::Secret { .. } => match *focused {
            None => problems.push(format!(
                "{at}: input with no focused pane (add a `focus` first)"
            )),
            Some(id) if kind_of(id) != Some(PaneKind::Terminal) => problems.push(format!(
                "{at}: input requires a focused terminal pane ('{id}' is a browser)"
            )),
            Some(_) => {}
        },
        Step::WaitForStdout { pane, .. } => {
            check_target(
                problems,
                at,
                "wait_for_stdout",
                pane.as_deref().or(*focused),
                kind_of,
                PaneKind::Terminal,
            );
        }
        Step::Scroll { pane, .. } => {
            check_target(
                problems,
                at,
                "scroll",
                pane.as_deref().or(*focused),
                kind_of,
                PaneKind::Browser,
            );
        }
        Step::Wait { .. }
        | Step::WaitForQuiet { .. }
        | Step::WaitForScreen { .. }
        | Step::Caption { .. }
        | Step::Terminate => {}
    }
}

/// Check a terminal pane's font and derived grid: a `font_file` must exist,
/// read and parse as a font, and the pane must fit at least one cell.
fn check_terminal_grid(problems: &mut Vec<String>, pane: &Pane, layout: &crate::model::Layout) {
    let font_bytes = match pane.font_file.as_ref() {
        None => crate::fonts::bytes(&crate::fonts::display_name(
            pane.font_family.as_deref(),
            layout.font_family.as_deref(),
        ))
        .to_vec(),
        Some(path) => match std::fs::read(path) {
            Err(e) => {
                problems.push(format!(
                    "pane '{}': font_file '{}' is unreadable: {e}",
                    pane.id,
                    path.display()
                ));
                return;
            }
            Ok(data) if !crate::fonts::is_font(&data) => {
                problems.push(format!(
                    "pane '{}': font_file '{}' is not a valid TrueType/OpenType font",
                    pane.id,
                    path.display()
                ));
                return;
            }
            Ok(data) => data,
        },
    };
    let px = geometry::pane_px(pane, layout);
    let (cell_w, cell_h) =
        geometry::cell_metrics(&font_bytes, px, geometry::line_height_of(layout));
    let (cols, rows) = geometry::raw_grid(pane.width, pane.height, cell_w, cell_h);
    if cols < 1 || rows < 1 {
        problems.push(format!(
            "pane '{}': {}x{} fits no cell (grid {cols}x{rows}) — grow the pane or shrink the font",
            pane.id, pane.width, pane.height
        ));
    }
}

/// Shared check for steps that target a pane of an expected kind.
fn check_target(
    problems: &mut Vec<String>,
    at: &str,
    action: &str,
    target: Option<&str>,
    kind_of: &impl Fn(&str) -> Option<PaneKind>,
    want: PaneKind,
) {
    match target {
        None => problems.push(format!(
            "{at}: {action} needs a pane (none given, none focused)"
        )),
        Some(id) => match kind_of(id) {
            None => problems.push(format!("{at}: {action} references unknown pane '{id}'")),
            Some(k) if k != want => {
                problems.push(format!(
                    "{at}: {action} target '{id}' must be a {want:?} pane"
                ));
            }
            Some(_) => {}
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn score_from(toml_str: &str) -> Score {
        toml::from_str(toml_str).expect("test score parses")
    }

    const VALID: &str = r##"
[demo]
name = "t"
[layout]
width = 200
height = 100
  [[layout.panes]]
  id = "c"
  type = "terminal"
  x = 0
  y = 0
  width = 100
  height = 100
  [[layout.panes]]
  id = "p"
  type = "browser"
  x = 100
  y = 0
  width = 100
  height = 100
  url = "file:///x.pdf"
[[timeline]]
action = "focus"
pane = "c"
[[timeline]]
action = "type"
text = "ls"
[[timeline]]
action = "keypress"
key = "enter"
[[timeline]]
action = "focus"
pane = "p"
[[timeline]]
action = "scroll"
direction = "down"
duration_ms = 1000
[[timeline]]
action = "terminate"
"##;

    #[test]
    fn valid_score_has_no_problems() {
        assert!(validate(&score_from(VALID)).is_empty());
    }

    #[test]
    fn flags_pane_outside_canvas() {
        let s = score_from(
            r#"
[demo]
name = "t"
[layout]
width = 100
height = 100
  [[layout.panes]]
  id = "c"
  type = "terminal"
  x = 50
  y = 0
  width = 100
  height = 100
"#,
        );
        assert!(validate(&s).iter().any(|p| p.contains("beyond the")));
    }

    #[test]
    fn flags_browser_without_url() {
        let s = score_from(
            r#"
[demo]
name = "t"
[layout]
width = 100
height = 100
  [[layout.panes]]
  id = "p"
  type = "browser"
  x = 0
  y = 0
  width = 100
  height = 100
"#,
        );
        assert!(validate(&s).iter().any(|p| p.contains("require a `url`")));
    }

    #[test]
    fn flags_input_without_focus() {
        let s = score_from(
            r#"
[demo]
name = "t"
[layout]
width = 100
height = 100
  [[layout.panes]]
  id = "c"
  type = "terminal"
  x = 0
  y = 0
  width = 100
  height = 100
[[timeline]]
action = "type"
text = "ls"
"#,
        );
        assert!(validate(&s).iter().any(|p| p.contains("no focused pane")));
    }

    #[test]
    fn flags_scroll_on_terminal() {
        let s = score_from(
            r#"
[demo]
name = "t"
[layout]
width = 100
height = 100
  [[layout.panes]]
  id = "c"
  type = "terminal"
  x = 0
  y = 0
  width = 100
  height = 100
[[timeline]]
action = "focus"
pane = "c"
[[timeline]]
action = "scroll"
direction = "down"
duration_ms = 1000
"#,
        );
        assert!(validate(&s).iter().any(|p| p.contains("must be a Browser")));
    }

    #[test]
    fn flags_missing_required_env() {
        let s = score_from(
            r#"
[demo]
name = "t"
[env]
requires = ["DEMOSTAGE_DEFINITELY_UNSET_VAR_XYZ"]
[layout]
width = 100
height = 100
  [[layout.panes]]
  id = "c"
  type = "terminal"
  x = 0
  y = 0
  width = 100
  height = 100
"#,
        );
        assert!(validate(&s)
            .iter()
            .any(|p| p.contains("DEMOSTAGE_DEFINITELY_UNSET")));
    }

    #[test]
    fn flags_duplicate_pane_id() {
        let s = score_from(
            r#"
[demo]
name = "t"
[layout]
width = 200
height = 100
  [[layout.panes]]
  id = "c"
  type = "terminal"
  x = 0
  y = 0
  width = 100
  height = 100
  [[layout.panes]]
  id = "c"
  type = "terminal"
  x = 100
  y = 0
  width = 100
  height = 100
"#,
        );
        assert!(validate(&s).iter().any(|p| p.contains("duplicate id")));
    }

    // ── Multiple overlapping panes ────────────────────────────────────────

    #[test]
    fn overlapping_panes_are_valid() {
        let s = score_from(
            r##"
[demo]
name = "t"
[layout]
width = 100
height = 100
  [[layout.panes]]
  id = "a"
  type = "terminal"
  x = 0
  y = 0
  width = 80
  height = 80
  [[layout.panes]]
  id = "b"
  type = "browser"
  x = 20
  y = 20
  width = 80
  height = 80
  url = "file:///x.pdf"
[[timeline]]
action = "focus"
pane = "a"
[[timeline]]
action = "type"
text = "hello"
[[timeline]]
action = "terminate"
"##,
        );
        assert!(validate(&s).is_empty());
    }

    #[test]
    fn fully_overlapping_panes_are_valid() {
        let s = score_from(
            r##"
[demo]
name = "t"
[layout]
width = 100
height = 100
  [[layout.panes]]
  id = "a"
  type = "terminal"
  x = 0
  y = 0
  width = 100
  height = 100
  [[layout.panes]]
  id = "b"
  type = "terminal"
  x = 0
  y = 0
  width = 100
  height = 100
[[timeline]]
action = "focus"
pane = "a"
[[timeline]]
action = "type"
text = "hello"
[[timeline]]
action = "terminate"
"##,
        );
        assert!(validate(&s).is_empty());
    }

    // ── Scroll on terminal pane (explicit pane target) ────────────────────

    #[test]
    fn flags_scroll_on_terminal_via_explicit_pane() {
        let s = score_from(
            r#"
[demo]
name = "t"
[layout]
width = 100
height = 100
  [[layout.panes]]
  id = "t1"
  type = "terminal"
  x = 0
  y = 0
  width = 100
  height = 100
[[timeline]]
action = "scroll"
pane = "t1"
direction = "up"
duration_ms = 500
"#,
        );
        assert!(validate(&s).iter().any(|p| p.contains("must be a Browser")));
    }

    #[test]
    fn flags_scroll_on_unknown_pane() {
        let s = score_from(
            r#"
[demo]
name = "t"
[layout]
width = 100
height = 100
  [[layout.panes]]
  id = "t1"
  type = "terminal"
  x = 0
  y = 0
  width = 100
  height = 100
[[timeline]]
action = "scroll"
pane = "ghost"
direction = "down"
duration_ms = 1000
"#,
        );
        assert!(validate(&s).iter().any(|p| p.contains("unknown pane")));
    }

    #[test]
    fn flags_scroll_with_no_target_and_no_focus() {
        let s = score_from(
            r#"
[demo]
name = "t"
[layout]
width = 100
height = 100
  [[layout.panes]]
  id = "b1"
  type = "browser"
  x = 0
  y = 0
  width = 100
  height = 100
  url = "file:///x.pdf"
[[timeline]]
action = "scroll"
direction = "down"
duration_ms = 1000
"#,
        );
        assert!(validate(&s)
            .iter()
            .any(|p| p.contains("scroll needs a pane")));
    }

    // ── Missing required env vars ─────────────────────────────────────────

    #[test]
    fn flags_multiple_missing_env_vars() {
        let s = score_from(
            r#"
[demo]
name = "t"
[env]
requires = ["DEMOSTAGE_FAKE_A", "DEMOSTAGE_FAKE_B"]
[layout]
width = 100
height = 100
  [[layout.panes]]
  id = "c"
  type = "terminal"
  x = 0
  y = 0
  width = 100
  height = 100
"#,
        );
        let problems = validate(&s);
        assert!(problems.iter().any(|p| p.contains("DEMOSTAGE_FAKE_A")));
        assert!(problems.iter().any(|p| p.contains("DEMOSTAGE_FAKE_B")));
    }

    #[test]
    fn no_env_section_is_valid() {
        let s = score_from(
            r##"
[demo]
name = "t"
[layout]
width = 100
height = 100
  [[layout.panes]]
  id = "c"
  type = "terminal"
  x = 0
  y = 0
  width = 100
  height = 100
[[timeline]]
action = "focus"
pane = "c"
[[timeline]]
action = "type"
text = "ls"
[[timeline]]
action = "terminate"
"##,
        );
        assert!(validate(&s).is_empty());
    }

    // ── Browser pane without URL ──────────────────────────────────────────

    #[test]
    fn flags_multiple_browsers_without_url() {
        let s = score_from(
            r#"
[demo]
name = "t"
[layout]
width = 200
height = 100
  [[layout.panes]]
  id = "b1"
  type = "browser"
  x = 0
  y = 0
  width = 100
  height = 100
  [[layout.panes]]
  id = "b2"
  type = "browser"
  x = 100
  y = 0
  width = 100
  height = 100
"#,
        );
        let problems = validate(&s);
        assert!(problems
            .iter()
            .any(|p| p.contains("b1") && p.contains("url")));
        assert!(problems
            .iter()
            .any(|p| p.contains("b2") && p.contains("url")));
    }

    // ── Input pane without focus ──────────────────────────────────────────

    #[test]
    fn flags_keypress_without_focus() {
        let s = score_from(
            r#"
[demo]
name = "t"
[layout]
width = 100
height = 100
  [[layout.panes]]
  id = "c"
  type = "terminal"
  x = 0
  y = 0
  width = 100
  height = 100
[[timeline]]
action = "keypress"
key = "enter"
"#,
        );
        assert!(validate(&s).iter().any(|p| p.contains("no focused pane")));
    }

    #[test]
    fn flags_secret_without_focus() {
        let s = score_from(
            r#"
[demo]
name = "t"
[layout]
width = 100
height = 100
  [[layout.panes]]
  id = "c"
  type = "terminal"
  x = 0
  y = 0
  width = 100
  height = 100
[[timeline]]
action = "secret"
prompt = "Password:"
"#,
        );
        assert!(validate(&s).iter().any(|p| p.contains("no focused pane")));
    }

    #[test]
    fn flags_type_on_browser_pane() {
        let s = score_from(
            r#"
[demo]
name = "t"
[layout]
width = 100
height = 100
  [[layout.panes]]
  id = "b1"
  type = "browser"
  x = 0
  y = 0
  width = 100
  height = 100
  url = "file:///x.pdf"
[[timeline]]
action = "focus"
pane = "b1"
[[timeline]]
action = "type"
text = "hello"
"#,
        );
        assert!(validate(&s)
            .iter()
            .any(|p| p.contains("requires a focused terminal")));
    }

    #[test]
    fn flags_keypress_on_browser_pane() {
        let s = score_from(
            r#"
[demo]
name = "t"
[layout]
width = 100
height = 100
  [[layout.panes]]
  id = "b1"
  type = "browser"
  x = 0
  y = 0
  width = 100
  height = 100
  url = "file:///x.pdf"
[[timeline]]
action = "focus"
pane = "b1"
[[timeline]]
action = "keypress"
key = "enter"
"#,
        );
        assert!(validate(&s)
            .iter()
            .any(|p| p.contains("requires a focused terminal")));
    }

    #[test]
    fn flags_secret_on_browser_pane() {
        let s = score_from(
            r#"
[demo]
name = "t"
[layout]
width = 100
height = 100
  [[layout.panes]]
  id = "b1"
  type = "browser"
  x = 0
  y = 0
  width = 100
  height = 100
  url = "file:///x.pdf"
[[timeline]]
action = "focus"
pane = "b1"
[[timeline]]
action = "secret"
prompt = "Pass:"
"#,
        );
        assert!(validate(&s)
            .iter()
            .any(|p| p.contains("requires a focused terminal")));
    }

    // ── Focus edge cases ──────────────────────────────────────────────────

    #[test]
    fn flags_focus_with_none_pane() {
        let s = score_from(
            r#"
[demo]
name = "t"
[layout]
width = 100
height = 100
  [[layout.panes]]
  id = "c"
  type = "terminal"
  x = 0
  y = 0
  width = 100
  height = 100
[[timeline]]
action = "focus"
"#,
        );
        assert!(validate(&s)
            .iter()
            .any(|p| p.contains("focus must reference a 'pane'")));
    }

    #[test]
    fn flags_focus_on_unknown_pane() {
        let s = score_from(
            r#"
[demo]
name = "t"
[layout]
width = 100
height = 100
  [[layout.panes]]
  id = "c"
  type = "terminal"
  x = 0
  y = 0
  width = 100
  height = 100
[[timeline]]
action = "focus"
pane = "nonexistent"
"#,
        );
        assert!(validate(&s).iter().any(|p| p.contains("unknown pane")));
    }

    // ── Canvas bounds checking edge cases ─────────────────────────────────

    #[test]
    fn flags_zero_width_canvas() {
        let s = score_from(
            r#"
[demo]
name = "t"
[layout]
width = 0
height = 100
  [[layout.panes]]
  id = "c"
  type = "terminal"
  x = 0
  y = 0
  width = 0
  height = 100
"#,
        );
        assert!(validate(&s)
            .iter()
            .any(|p| p.contains("width and height must be > 0")));
    }

    #[test]
    fn flags_zero_height_canvas() {
        let s = score_from(
            r#"
[demo]
name = "t"
[layout]
width = 100
height = 0
  [[layout.panes]]
  id = "c"
  type = "terminal"
  x = 0
  y = 0
  width = 100
  height = 0
"#,
        );
        assert!(validate(&s)
            .iter()
            .any(|p| p.contains("width and height must be > 0")));
    }

    #[test]
    fn flags_zero_fps() {
        let s = score_from(
            r#"
[demo]
name = "t"
[layout]
width = 100
height = 100
fps = 0
  [[layout.panes]]
  id = "c"
  type = "terminal"
  x = 0
  y = 0
  width = 100
  height = 100
"#,
        );
        assert!(validate(&s).iter().any(|p| p.contains("fps must be > 0")));
    }

    #[test]
    fn flags_no_panes() {
        let s = score_from(
            r#"
[demo]
name = "t"
[layout]
width = 100
height = 100
"#,
        );
        assert!(validate(&s).iter().any(|p| p.contains("at least one pane")));
    }

    #[test]
    fn flags_zero_width_pane() {
        let s = score_from(
            r#"
[demo]
name = "t"
[layout]
width = 100
height = 100
  [[layout.panes]]
  id = "c"
  type = "terminal"
  x = 0
  y = 0
  width = 0
  height = 100
"#,
        );
        assert!(validate(&s)
            .iter()
            .any(|p| p.contains("width and height must be > 0")));
    }

    #[test]
    fn flags_zero_height_pane() {
        let s = score_from(
            r#"
[demo]
name = "t"
[layout]
width = 100
height = 100
  [[layout.panes]]
  id = "c"
  type = "terminal"
  x = 0
  y = 0
  width = 100
  height = 0
"#,
        );
        assert!(validate(&s)
            .iter()
            .any(|p| p.contains("width and height must be > 0")));
    }

    #[test]
    fn pane_at_exact_canvas_edge_is_valid() {
        let s = score_from(
            r##"
[demo]
name = "t"
[layout]
width = 100
height = 100
  [[layout.panes]]
  id = "c"
  type = "terminal"
  x = 50
  y = 50
  width = 50
  height = 50
[[timeline]]
action = "focus"
pane = "c"
[[timeline]]
action = "type"
text = "ok"
[[timeline]]
action = "terminate"
"##,
        );
        assert!(validate(&s).is_empty());
    }

    #[test]
    fn flags_pane_extending_beyond_bottom_right_corner() {
        let s = score_from(
            r#"
[demo]
name = "t"
[layout]
width = 10
height = 10
  [[layout.panes]]
  id = "c"
  type = "terminal"
  x = 5
  y = 5
  width = 10
  height = 10
"#,
        );
        assert!(validate(&s).iter().any(|p| p.contains("beyond the")));
    }

    #[test]
    fn flags_pane_with_large_coords_overflowing() {
        let s = score_from(
            r#"
[demo]
name = "t"
[layout]
width = 100
height = 100
  [[layout.panes]]
  id = "c"
  type = "terminal"
  x = 4294967295
  y = 0
  width = 1
  height = 1
"#,
        );
        assert!(validate(&s).iter().any(|p| p.contains("beyond the")));
    }

    // ── WaitForStdout edge cases ──────────────────────────────────────────

    #[test]
    fn flags_wait_for_stdout_on_browser_pane() {
        let s = score_from(
            r#"
[demo]
name = "t"
[layout]
width = 100
height = 100
  [[layout.panes]]
  id = "b1"
  type = "browser"
  x = 0
  y = 0
  width = 100
  height = 100
  url = "file:///x.pdf"
[[timeline]]
action = "wait_for_stdout"
match = "ready"
pane = "b1"
"#,
        );
        assert!(validate(&s)
            .iter()
            .any(|p| p.contains("must be a Terminal")));
    }

    #[test]
    fn flags_wait_for_stdout_with_no_target_and_no_focus() {
        let s = score_from(
            r#"
[demo]
name = "t"
[layout]
width = 100
height = 100
  [[layout.panes]]
  id = "c"
  type = "terminal"
  x = 0
  y = 0
  width = 100
  height = 100
[[timeline]]
action = "wait_for_stdout"
match = "ready"
"#,
        );
        assert!(validate(&s)
            .iter()
            .any(|p| p.contains("wait_for_stdout needs a pane")));
    }

    // ── Multiple problems reported at once ────────────────────────────────

    #[test]
    fn reports_all_problems_not_just_first() {
        let s = score_from(
            r#"
[demo]
name = "t"
[env]
requires = ["DEMOSTAGE_MISSING_A", "DEMOSTAGE_MISSING_B"]
[layout]
width = 0
height = 0
"#,
        );
        let problems = validate(&s);
        assert!(problems.len() >= 3);
    }

    // ── Canvas/grid/font_file rules ─────────────────────────────────────────

    fn canvas_score(w: u32, h: u32, pane_toml: &str) -> Score {
        score_from(&format!(
            r#"
[demo]
name = "t"
[layout]
width = {w}
height = {h}
  [[layout.panes]]
  id = "c"
  type = "terminal"
  {pane_toml}
"#,
        ))
    }

    #[test]
    fn rejects_an_odd_canvas() {
        for (w, h) in [(201, 100), (100, 101)] {
            let problems = validate(&canvas_score(
                w,
                h,
                "x = 0\ny = 0\nwidth = 100\nheight = 100",
            ));
            assert!(
                problems.iter().any(|p| p.contains("must be even")),
                "{w}x{h}: got {problems:?}"
            );
        }
        assert!(validate(&canvas_score(
            100,
            100,
            "x = 0\ny = 0\nwidth = 100\nheight = 100"
        ))
        .is_empty());
    }

    #[test]
    fn rejects_a_zero_size_pane() {
        let problems = validate(&canvas_score(
            100,
            100,
            "x = 0\ny = 0\nwidth = 0\nheight = 100",
        ));
        assert!(problems.iter().any(|p| p.contains("must be > 0")));
    }

    #[test]
    fn rejects_a_terminal_grid_under_one_cell() {
        let problems = validate(&canvas_score(
            100,
            100,
            "x = 0\ny = 0\nwidth = 2\nheight = 2",
        ));
        assert!(
            problems.iter().any(|p| p.contains("fits no cell")),
            "got {problems:?}"
        );
    }

    #[test]
    fn rejects_a_missing_font_file() {
        let problems = validate(&canvas_score(
            100,
            100,
            "x = 0\ny = 0\nwidth = 100\nheight = 100\nfont_file = \"/no/such/font.ttf\"",
        ));
        assert!(
            problems.iter().any(|p| p.contains("unreadable")),
            "got {problems:?}"
        );
    }

    #[test]
    fn rejects_an_invalid_font_file() {
        let dir = std::env::temp_dir().join(format!(
            "demostage-test-badfont-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("bad.ttf");
        std::fs::write(&path, b"not a font at all").unwrap();
        let pane = format!(
            "x = 0\ny = 0\nwidth = 100\nheight = 100\nfont_file = {:?}",
            path.to_string_lossy()
        );
        let problems = validate(&canvas_score(100, 100, &pane));
        assert!(
            problems.iter().any(|p| p.contains("not a valid")),
            "got {problems:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn accepts_a_valid_font_file() {
        let dir = std::env::temp_dir().join(format!(
            "demostage-test-goodfont-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("good.ttf");
        std::fs::write(&path, crate::fonts::bytes(crate::fonts::DEFAULT_FONT)).unwrap();
        let pane = format!(
            "x = 0\ny = 0\nwidth = 100\nheight = 100\nfont_file = {:?}",
            path.to_string_lossy()
        );
        let problems = validate(&canvas_score(100, 100, &pane));
        assert!(problems.is_empty(), "got {problems:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
