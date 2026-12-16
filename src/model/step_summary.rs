//! One-line summaries of timeline steps, shared by `demo edit` and the
//! numbered `# N. summary` comments [`Score::to_toml`](super::Score::to_toml)
//! writes above each `[[timeline]]` block.

use super::Step;

/// One-line preview of free text: first `n` chars, newlines flattened, with an
/// ellipsis when cut. Keeps the list readable even if a step carries a huge
/// blob (e.g. a mis-captured prompt).
fn preview(text: &str, n: usize) -> String {
    let cut: String = text.chars().take(n).collect();
    let cut = cut.replace('\n', "↵");
    if text.chars().count() > n {
        format!("{cut}…")
    } else {
        cut
    }
}

/// One-line summary of a step, as shown by `demo edit` and in score comments.
pub fn step_summary(step: &Step) -> String {
    match step {
        Step::Type { text, .. } => format!("type {:?}", preview(text, 60)),
        Step::Keypress { key } => format!("keypress {key}"),
        Step::Wait { duration_ms } => format!("wait {duration_ms}ms"),
        Step::WaitForQuiet { quiet_ms, .. } => format!("wait_for_quiet {quiet_ms}ms"),
        Step::WaitForScreen { pattern, .. } => {
            format!("wait_for_screen {:?}", preview(pattern, 40))
        }
        Step::WaitForStdout { pattern, .. } => {
            format!("wait_for_stdout {:?}", preview(pattern, 40))
        }
        Step::Focus { pane } => {
            let id = pane.as_deref().unwrap_or("?");
            format!("focus → {id} (reveal)")
        }
        Step::Caption { text } => format!("caption {:?}", preview(text, 60)),
        Step::Secret { prompt } => format!("secret {:?}", preview(prompt, 60)),
        Step::Scroll {
            direction,
            duration_ms,
            ..
        } => {
            format!("scroll {direction:?} {duration_ms}ms")
        }
        Step::Terminate => "terminate".to_string(),
    }
}

/// Insert a `# {i}. {summary}` comment line above every `[[timeline]]` block,
/// numbered 1-based from the current order of `timeline`. Lines that are not
/// exactly `[[timeline]]` (e.g. `[[layout.panes]]`) are left alone, so a
/// re-serialized score always renumbers from scratch.
pub fn annotate_timeline_toml(toml: &str, timeline: &[Step]) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(toml.len() + timeline.len() * 32);
    let mut step = 0_usize;
    for line in toml.split_inclusive('\n') {
        let stripped = line.strip_suffix('\n').unwrap_or(line);
        let stripped = stripped.strip_suffix('\r').unwrap_or(stripped);
        if stripped == "[[timeline]]" {
            step += 1;
            if let Some(summary) = timeline.get(step - 1).map(step_summary) {
                // `step_summary` flattens newlines in free-text fields, but
                // `key`/`pane` interpolate raw: flatten here so the comment
                // is always one line and never changes what reload parses.
                let one_line = summary.replace("\r\n", "\n").replace(['\r', '\n'], "↵");
                let _ = writeln!(out, "# {step}. {one_line}");
            }
        }
        out.push_str(line);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ScrollDirection, Velocity};

    #[test]
    fn preview_truncates_and_replaces_newlines() {
        assert_eq!(preview("hello world", 5), "hello…");
        assert_eq!(preview("ab\ncd", 10), "ab↵cd");
        assert_eq!(preview("short", 10), "short");
        assert_eq!(preview("", 5), "");
    }

    #[test]
    fn step_summary_covers_all_variants() {
        assert!(step_summary(&Step::Type {
            text: "hello".into(),
            human_salt: false
        })
        .contains("type"));
        assert!(step_summary(&Step::Keypress {
            key: "enter".into()
        })
        .contains("enter"));
        assert!(step_summary(&Step::Wait { duration_ms: 500 }).contains("500ms"));
        assert!(step_summary(&Step::WaitForQuiet {
            quiet_ms: 300,
            max_ms: None
        })
        .contains("300ms"));
        assert!(step_summary(&Step::WaitForScreen {
            pattern: "pat".into(),
            timeout_ms: None
        })
        .contains("pat"));
        assert!(step_summary(&Step::WaitForStdout {
            pattern: "pat".into(),
            pane: None
        })
        .contains("pat"));
        assert!(step_summary(&Step::Focus {
            pane: Some("main".into())
        })
        .contains("main"));
        assert!(step_summary(&Step::Focus { pane: None }).contains("?"));
        assert!(step_summary(&Step::Caption { text: "hi".into() }).contains("hi"));
        assert!(step_summary(&Step::Secret {
            prompt: "pass:".into()
        })
        .contains("pass:"));
        assert!(step_summary(&Step::Scroll {
            direction: ScrollDirection::Down,
            velocity: Velocity::Constant,
            duration_ms: 1000,
            pane: None
        })
        .contains("scroll"));
        assert_eq!(step_summary(&Step::Terminate), "terminate");
    }

    #[test]
    fn preview_exact_length_no_ellipsis() {
        assert_eq!(preview("abcde", 5), "abcde");
    }

    #[test]
    fn preview_one_char() {
        assert_eq!(preview("a", 1), "a");
    }

    #[test]
    fn preview_multiple_newlines() {
        assert_eq!(preview("a\nb\nc", 10), "a↵b↵c");
    }

    #[test]
    fn preview_empty_with_zero_n() {
        assert_eq!(preview("", 0), "");
    }

    #[test]
    fn preview_unicode_chars() {
        assert_eq!(preview("café", 4), "café");
    }

    #[test]
    fn preview_unicode_truncated() {
        assert_eq!(preview("café", 3), "caf…");
    }

    #[test]
    fn step_summary_type_long_text() {
        let long = "a".repeat(100);
        let s = Step::Type {
            text: long,
            human_salt: false,
        };
        let summary = step_summary(&s);
        assert!(summary.contains("…"));
        assert!(summary.len() < 100);
    }

    #[test]
    fn step_summary_wait_for_screen_long_pattern() {
        let long = "x".repeat(80);
        let s = Step::WaitForScreen {
            pattern: long,
            timeout_ms: None,
        };
        let summary = step_summary(&s);
        assert!(summary.contains("…"));
    }

    #[test]
    fn step_summary_wait_for_stdout_long_pattern() {
        let long = "y".repeat(80);
        let s = Step::WaitForStdout {
            pattern: long,
            pane: None,
        };
        let summary = step_summary(&s);
        assert!(summary.contains("…"));
    }

    #[test]
    fn step_summary_caption_long_text() {
        let long = "z".repeat(100);
        let s = Step::Caption { text: long };
        let summary = step_summary(&s);
        assert!(summary.contains("…"));
    }

    #[test]
    fn step_summary_secret_long_prompt() {
        let long = "w".repeat(100);
        let s = Step::Secret { prompt: long };
        let summary = step_summary(&s);
        assert!(summary.contains("…"));
    }

    #[test]
    fn step_summary_scroll_up() {
        let s = Step::Scroll {
            direction: ScrollDirection::Up,
            velocity: Velocity::Constant,
            duration_ms: 2000,
            pane: None,
        };
        let summary = step_summary(&s);
        assert!(summary.contains("scroll"));
        assert!(summary.contains("2000ms"));
    }

    #[test]
    fn step_summary_scroll_down() {
        let s = Step::Scroll {
            direction: ScrollDirection::Down,
            velocity: Velocity::Constant,
            duration_ms: 500,
            pane: Some("main".into()),
        };
        let summary = step_summary(&s);
        assert!(summary.contains("scroll"));
    }

    #[test]
    fn step_summary_focus_no_pane() {
        let s = Step::Focus { pane: None };
        assert!(step_summary(&s).contains("?"));
    }

    #[test]
    fn step_summary_focus_with_pane() {
        let s = Step::Focus {
            pane: Some("docs".into()),
        };
        assert!(step_summary(&s).contains("docs"));
    }

    #[test]
    fn annotate_numbers_each_block_from_one() {
        let timeline = vec![
            Step::Focus {
                pane: Some("console".into()),
            },
            Step::Type {
                text: "echo hi".into(),
                human_salt: false,
            },
            Step::Keypress {
                key: "enter".into(),
            },
        ];
        let raw = "[[timeline]]\naction = \"focus\"\npane = \"console\"\n\n\
                 [[timeline]]\naction = \"type\"\ntext = \"echo hi\"\n\n\
                 [[timeline]]\naction = \"keypress\"\nkey = \"enter\"\n";
        let got = annotate_timeline_toml(raw, &timeline);
        let comment: Vec<&str> = got.lines().filter(|l| l.starts_with("# ")).collect();
        assert_eq!(comment.len(), 3);
        assert_eq!(comment[2], "# 3. keypress enter");
        assert!(comment[0].starts_with("# 1. "));
        assert!(comment[1].starts_with("# 2. "));
    }

    #[test]
    fn annotate_follows_current_order_not_old_numbers() {
        let timeline = vec![
            Step::Keypress {
                key: "enter".into(),
            },
            Step::Focus {
                pane: Some("console".into()),
            },
        ];
        let raw = "[[timeline]]\naction = \"keypress\"\nkey = \"enter\"\n\n\
                 [[timeline]]\naction = \"focus\"\npane = \"console\"\n";
        let got = annotate_timeline_toml(raw, &timeline);
        let comment: Vec<&str> = got.lines().filter(|l| l.starts_with("# ")).collect();
        assert_eq!(
            comment,
            vec!["# 1. keypress enter", "# 2. focus → console (reveal)"]
        );
    }

    #[test]
    fn annotate_keeps_multiline_text_on_one_comment_line() {
        let timeline = vec![Step::Type {
            text: "line1\nline2\nline3".into(),
            human_salt: false,
        }];
        let raw = "[[timeline]]\naction = \"type\"\ntext = \"line1\\nline2\\nline3\"\n";
        let got = annotate_timeline_toml(raw, &timeline);
        let comment: Vec<&str> = got.lines().filter(|l| l.starts_with("# ")).collect();
        assert_eq!(comment.len(), 1);
        assert_eq!(comment[0], "# 1. type \"line1↵line2↵line3\"");
    }

    #[test]
    fn annotate_leaves_non_timeline_tables_alone() {
        let timeline = vec![Step::Terminate];
        let raw = "[[layout.panes]]\nid = \"c\"\n\n[[timeline]]\naction = \"terminate\"\n";
        let got = annotate_timeline_toml(raw, &timeline);
        let comment: Vec<&str> = got.lines().filter(|l| l.starts_with("# ")).collect();
        assert_eq!(comment, vec!["# 1. terminate"]);
    }

    #[test]
    fn annotate_empty_timeline_adds_no_comments() {
        let raw = "[demo]\nname = \"empty\"\n";
        assert_eq!(annotate_timeline_toml(raw, &[]), raw);
    }

    #[test]
    fn annotate_flattens_raw_newlines_in_key_to_one_line() {
        let timeline = vec![Step::Keypress {
            key: "a\nb\rc".into(),
        }];
        let raw = "[demo]\nname = \"t\"\n[layout]\nwidth = 800\nheight = 600\n\
                   [[layout.panes]]\nid = \"c\"\ntype = \"terminal\"\nx = 0\ny = 0\nwidth = 800\nheight = 600\n\
                   [[timeline]]\naction = \"keypress\"\nkey = \"a\\nb\\rc\"\n";
        let got = annotate_timeline_toml(raw, &timeline);
        let comment: Vec<&str> = got.lines().filter(|l| l.starts_with("# ")).collect();
        assert_eq!(comment, vec!["# 1. keypress a↵b↵c"]);
        // The comment is decoration: the annotated file reloads identically.
        let reparsed: crate::model::Score = toml::from_str(&got).unwrap();
        assert_eq!(reparsed.timeline, timeline);
    }
}
