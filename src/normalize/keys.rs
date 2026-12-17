//! Shared key tables for the normalizer: control bytes plus CSI/SS3 decoding.
//!
//! Extracted from [`super::edit`]; the names here are the contract both the
//! capture path (bytes to key name) and the replay path (key name to bytes)
//! must agree on, so old scores keep their meaning.

/// Modifier bitmask values in CSI sequences (xterm-style).
const MOD_SHIFT: u8 = 2;
const MOD_ALT: u8 = 3;
const MOD_CTRL: u8 = 5;
const MOD_CTRL_SHIFT: u8 = 6;

/// Map a keyboard control byte to its key name, if it is one.
///
/// Bytes 0x01-0x1A are Ctrl+A through Ctrl+Z; the ones terminals already give
/// dedicated bytes — Enter (`\r`/`\n`), Tab, Backspace (`\u{8}`) and Esc —
/// keep the name of that key instead of a `ctrl+` name.
pub(crate) fn ctrl_name(byte: u8) -> Option<String> {
    match byte {
        0x0D | 0x0A => Some("enter".to_string()),
        0x09 => Some("tab".to_string()),
        0x08 | 0x7F => Some("backspace".to_string()),
        0x1B => Some("esc".to_string()),
        0x01..=0x1A => Some(format!("ctrl+{}", (b'a' + byte - 1) as char)),
        _ => None,
    }
}

/// Decode a CSI modifier number into a prefix like "shift-", "ctrl+", etc.
pub(crate) fn modifier_prefix(modifier: u8) -> &'static str {
    match modifier {
        MOD_SHIFT => "shift-",
        MOD_ALT => "alt-",
        4 => "alt+shift-", // alt(2) + shift but bitmask 4 in some terminals
        MOD_CTRL => "ctrl+",
        MOD_CTRL_SHIFT => "ctrl+shift-",
        7 => "ctrl+alt-",
        8 => "ctrl+alt+shift-",
        _ => "",
    }
}

/// Parse CSI params for a modified key: returns `(keycode, modifier)`. The
/// modifier defaults to 0 (unmodified) when absent.
pub(crate) fn parse_csi_params(params: &str) -> (u8, u8) {
    if let Some((code_str, mod_str)) = params.split_once(';') {
        let code = code_str.parse::<u8>().unwrap_or(0);
        let modifier = mod_str.parse::<u8>().unwrap_or(0);
        (code, modifier)
    } else {
        let code = params.parse::<u8>().unwrap_or(0);
        (code, 0)
    }
}

/// Map a CSI sequence (its parameters and final byte) to a key name, if known.
/// Handles unmodified keys (`\x1b[A`), modifier combinations
/// (`\x1b[1;2A` = Shift+Up, `\x1b[1;5A` = Ctrl+Up, etc.), Shift+Tab
/// (`\x1b[Z`), modified F1-F4 (`\x1b[1;2P` = Shift+F1) and the `u` form
/// (`\x1b[13;2u` = Shift+Enter, `\x1b[97;5u` = Ctrl+A).
pub(crate) fn csi_key(params: &str, final_byte: char) -> Option<String> {
    if final_byte == 'Z' && params.is_empty() {
        return Some("shift-tab".to_string());
    }
    if final_byte == 'u' {
        return csi_u_key(params);
    }
    let (code, modifier) = parse_csi_params(params);
    let prefix = modifier_prefix(modifier);

    let base = match final_byte {
        'A' => Some("up"),
        'B' => Some("down"),
        'C' => Some("right"),
        'D' => Some("left"),
        'H' => Some("home"),
        'F' => Some("end"),
        'P' => Some("f1"),
        'Q' => Some("f2"),
        'R' => Some("f3"),
        'S' => Some("f4"),
        '~' => match code {
            1 | 7 => Some("home"),
            4 | 8 => Some("end"),
            3 => Some("delete"),
            5 => Some("pageup"),
            6 => Some("pagedown"),
            // VT220 function keys F1-F12
            11 => Some("f1"),
            12 => Some("f2"),
            13 => Some("f3"),
            14 => Some("f4"),
            15 => Some("f5"),
            17 => Some("f6"),
            18 => Some("f7"),
            19 => Some("f8"),
            20 => Some("f9"),
            21 => Some("f10"),
            23 => Some("f11"),
            24 => Some("f12"),
            // Insert / Delete with modifiers
            2 => Some("insert"),
            _ => None,
        },
        _ => None,
    };
    base.map(|b| format!("{prefix}{b}"))
}

/// Map the `ESC [ code ; modifier u` form to a key name: well-known codes map
/// to their key (13 = Enter, 9 = Tab, 32 = Space, 127 = Backspace) and any
/// other printable codepoint maps to that character with the modifier prefix.
fn csi_u_key(params: &str) -> Option<String> {
    let (code, modifier) = parse_csi_params(params);
    let prefix = modifier_prefix(modifier);
    let base = match code {
        13 => "enter".to_string(),
        9 => "tab".to_string(),
        32 => "space".to_string(),
        127 => "backspace".to_string(),
        _ => {
            let ch = char::from_u32(u32::from(code))?;
            if ch.is_control() {
                return None;
            }
            ch.to_ascii_lowercase().to_string()
        }
    };
    Some(format!("{prefix}{base}"))
}

/// Map an SS3 sequence's final byte to a key name (application-mode arrows and function keys), if known.
pub(crate) fn ss3_key(final_byte: char) -> Option<&'static str> {
    match final_byte {
        'A' => Some("up"),
        'B' => Some("down"),
        'C' => Some("right"),
        'D' => Some("left"),
        'H' => Some("home"),
        'F' => Some("end"),
        // Application-mode function keys F1-F4 (ESC O P/Q/R/S)
        'P' => Some("f1"),
        'Q' => Some("f2"),
        'R' => Some("f3"),
        'S' => Some("f4"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ctrl_name_maps_letters() {
        assert_eq!(ctrl_name(0x01), Some("ctrl+a".to_string()));
        assert_eq!(ctrl_name(0x1A), Some("ctrl+z".to_string()));
        assert_eq!(ctrl_name(0x04), Some("ctrl+d".to_string()));
        assert_eq!(ctrl_name(0x13), Some("ctrl+s".to_string()));
        assert_eq!(ctrl_name(0x15), Some("ctrl+u".to_string()));
    }

    #[test]
    fn ctrl_name_keeps_dedicated_key_names() {
        assert_eq!(ctrl_name(0x0D), Some("enter".to_string()));
        assert_eq!(ctrl_name(0x0A), Some("enter".to_string()));
        assert_eq!(ctrl_name(0x09), Some("tab".to_string()));
        assert_eq!(ctrl_name(0x08), Some("backspace".to_string()));
        assert_eq!(ctrl_name(0x7F), Some("backspace".to_string()));
        assert_eq!(ctrl_name(0x1B), Some("esc".to_string()));
    }

    #[test]
    fn ctrl_name_rejects_non_shortcut_bytes() {
        assert_eq!(ctrl_name(0x00), None);
        assert_eq!(ctrl_name(0x1C), None);
        assert_eq!(ctrl_name(b' '), None);
        assert_eq!(ctrl_name(b'a'), None);
    }

    #[test]
    fn modifier_prefix_values() {
        assert_eq!(modifier_prefix(MOD_SHIFT), "shift-");
        assert_eq!(modifier_prefix(MOD_ALT), "alt-");
        assert_eq!(modifier_prefix(4), "alt+shift-");
        assert_eq!(modifier_prefix(MOD_CTRL), "ctrl+");
        assert_eq!(modifier_prefix(MOD_CTRL_SHIFT), "ctrl+shift-");
        assert_eq!(modifier_prefix(7), "ctrl+alt-");
        assert_eq!(modifier_prefix(8), "ctrl+alt+shift-");
        assert_eq!(modifier_prefix(0), "");
    }

    #[test]
    fn parse_csi_params_simple() {
        assert_eq!(parse_csi_params("1"), (1, 0));
        assert_eq!(parse_csi_params("5"), (5, 0));
    }

    #[test]
    fn parse_csi_params_with_modifier() {
        assert_eq!(parse_csi_params("1;2"), (1, 2));
        assert_eq!(parse_csi_params("1;5"), (1, 5));
    }

    #[test]
    fn csi_key_arrows() {
        assert_eq!(csi_key("A", 'A'), Some("up".into()));
        assert_eq!(csi_key("B", 'B'), Some("down".into()));
        assert_eq!(csi_key("C", 'C'), Some("right".into()));
        assert_eq!(csi_key("D", 'D'), Some("left".into()));
    }

    #[test]
    fn csi_key_with_modifier() {
        assert_eq!(csi_key("1;2", 'A'), Some("shift-up".into()));
        assert_eq!(csi_key("1;5", 'C'), Some("ctrl+right".into()));
    }

    #[test]
    fn csi_key_function_keys() {
        assert_eq!(csi_key("12", '~'), Some("f2".into()));
        assert_eq!(csi_key("15", '~'), Some("f5".into()));
        assert_eq!(csi_key("24", '~'), Some("f12".into()));
    }

    #[test]
    fn csi_key_unknown() {
        assert_eq!(csi_key("99", 'X'), None);
    }

    #[test]
    fn csi_key_shift_tab() {
        assert_eq!(csi_key("", 'Z'), Some("shift-tab".to_string()));
        // A parameterized Z is not Shift+Tab.
        assert_eq!(csi_key("1;2", 'Z'), None);
    }

    #[test]
    fn csi_key_modified_f1_to_f4() {
        // Shift+F1 = ESC [ 1 ; 2 P (xterm form, no tilde).
        assert_eq!(csi_key("1;2", 'P'), Some("shift-f1".to_string()));
        assert_eq!(csi_key("1;5", 'Q'), Some("ctrl+f2".to_string()));
        assert_eq!(csi_key("1;3", 'R'), Some("alt-f3".to_string()));
        assert_eq!(csi_key("1;2", 'S'), Some("shift-f4".to_string()));
        // Unmodified F1-F4 keep their bare names.
        assert_eq!(csi_key("", 'P'), Some("f1".to_string()));
    }

    #[test]
    fn csi_key_u_form_named_codes() {
        assert_eq!(csi_key("13;2", 'u'), Some("shift-enter".to_string()));
        assert_eq!(csi_key("9", 'u'), Some("tab".to_string()));
        assert_eq!(csi_key("32", 'u'), Some("space".to_string()));
        assert_eq!(csi_key("127;5", 'u'), Some("ctrl+backspace".to_string()));
    }

    #[test]
    fn csi_key_u_form_character_codes() {
        assert_eq!(csi_key("97;5", 'u'), Some("ctrl+a".to_string()));
        assert_eq!(csi_key("97;2", 'u'), Some("shift-a".to_string()));
    }

    #[test]
    fn ss3_key_basic() {
        assert_eq!(ss3_key('P'), Some("f1"));
        assert_eq!(ss3_key('Q'), Some("f2"));
        assert_eq!(ss3_key('R'), Some("f3"));
        assert_eq!(ss3_key('S'), Some("f4"));
    }

    #[test]
    fn ss3_key_unknown() {
        assert_eq!(ss3_key('Z'), None);
    }

    /// Every name the encoder accepts round-trips: name to bytes to name to
    /// bytes. Bytes that are destructive (backspace) or text (space) assert
    /// their own encoding instead of a key step.
    #[test]
    fn all_key_names_round_trip_through_bytes() {
        use super::super::edit::{reconstruct, Action};
        use crate::export::run::keys::{all_key_names, key_to_bytes};

        for name in all_key_names() {
            let bytes = key_to_bytes(&name).unwrap_or_else(|| panic!("no bytes for {name}"));
            let text = std::str::from_utf8(&bytes).expect("key bytes are utf8");
            let actions = reconstruct(&[(0, text)]);
            let keys: Vec<&str> = actions
                .iter()
                .filter_map(|a| match a {
                    Action::Key { key, .. } => Some(key.as_str()),
                    Action::Type { .. } => None,
                })
                .collect();
            match name.as_str() {
                "backspace" => {
                    // Destructive: no key step, but the byte must be DEL.
                    assert!(keys.is_empty(), "backspace must emit no key step");
                    assert_eq!(bytes, vec![0x7f]);
                }
                "space" => {
                    assert!(keys.is_empty(), "space must stay typed text");
                    let typed: Vec<&str> = actions
                        .iter()
                        .filter_map(|a| match a {
                            Action::Type { text, .. } => Some(text.as_str()),
                            Action::Key { .. } => None,
                        })
                        .collect();
                    assert_eq!(typed, vec![" "]);
                }
                // Aliases decode to their canonical name with the same bytes.
                "return" => assert_eq!(keys, vec!["enter"]),
                "escape" => assert_eq!(keys, vec!["esc"]),
                _ => assert_eq!(
                    keys,
                    vec![name.as_str()],
                    "bytes {bytes:?} must decode back to {name}"
                ),
            }
            // The decoded step re-encodes to the same bytes.
            let decoded = keys.first().copied().unwrap_or(&name);
            if name == "space" {
                assert_eq!(b" ".to_vec(), bytes);
            } else {
                assert_eq!(
                    key_to_bytes(decoded),
                    Some(bytes.clone()),
                    "{name} must re-encode to the same bytes"
                );
            }
        }
    }
}
