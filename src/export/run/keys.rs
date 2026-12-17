//! Key names to terminal bytes: the replay half of the normalizer contract.
//!
//! Every name [`crate::normalize`] can write must map back to the bytes a
//! terminal sends for that key; anything else maps to nothing, so the runner
//! skips it instead of sending a wrong key (never Enter as a fallback).

/// Translate a named key into the bytes a terminal expects, or `None` when
/// the name is not a known key.
pub(crate) fn key_to_bytes(key: &str) -> Option<Vec<u8>> {
    match key.to_ascii_lowercase().as_str() {
        "enter" | "return" | "\\n" => Some(vec![b'\r']),
        "tab" => Some(vec![b'\t']),
        "space" => Some(vec![b' ']),
        "esc" | "escape" => Some(vec![0x1b]),
        "backspace" => Some(vec![0x7f]),
        "shift-tab" => Some(vec![0x1b, b'[', b'Z']),
        "up" => Some(vec![0x1b, b'[', b'A']),
        "down" => Some(vec![0x1b, b'[', b'B']),
        "right" => Some(vec![0x1b, b'[', b'C']),
        "left" => Some(vec![0x1b, b'[', b'D']),
        "home" => Some(vec![0x1b, b'[', b'H']),
        "end" => Some(vec![0x1b, b'[', b'F']),
        "insert" => Some(vec![0x1b, b'[', b'2', b'~']),
        "delete" => Some(vec![0x1b, b'[', b'3', b'~']),
        "pageup" => Some(vec![0x1b, b'[', b'5', b'~']),
        "pagedown" => Some(vec![0x1b, b'[', b'6', b'~']),
        // Function keys F1-F12 as CSI sequences (xterm/vt220 standard).
        "f1" => Some(vec![0x1b, b'[', b'1', b'1', b'~']),
        "f2" => Some(vec![0x1b, b'[', b'1', b'2', b'~']),
        "f3" => Some(vec![0x1b, b'[', b'1', b'3', b'~']),
        "f4" => Some(vec![0x1b, b'[', b'1', b'4', b'~']),
        "f5" => Some(vec![0x1b, b'[', b'1', b'5', b'~']),
        "f6" => Some(vec![0x1b, b'[', b'1', b'7', b'~']),
        "f7" => Some(vec![0x1b, b'[', b'1', b'8', b'~']),
        "f8" => Some(vec![0x1b, b'[', b'1', b'9', b'~']),
        "f9" => Some(vec![0x1b, b'[', b'2', b'0', b'~']),
        "f10" => Some(vec![0x1b, b'[', b'2', b'1', b'~']),
        "f11" => Some(vec![0x1b, b'[', b'2', b'3', b'~']),
        "f12" => Some(vec![0x1b, b'[', b'2', b'4', b'~']),
        "ctrl+c" => Some(vec![0x03]),
        "ctrl+d" => Some(vec![0x04]),
        "ctrl+u" => Some(vec![0x15]),
        "ctrl+l" => Some(vec![0x0c]),
        other => {
            // modifier + arrow/function key: "shift-up", "ctrl+f5", "alt-home", etc.
            if let Some(rest) = parse_modifier_key(other) {
                return Some(rest);
            }
            // alt + character: "alt+x" sends ESC followed by the character.
            if let Some(rest) = parse_alt_key(other) {
                return Some(rest);
            }
            // ctrl+<letter>
            if let Some(letter) = other.strip_prefix("ctrl+") {
                let mut chars = letter.chars();
                match (chars.next(), chars.next()) {
                    (Some(c), None) if c.is_ascii_alphabetic() => {
                        return Some(vec![(c.to_ascii_lowercase() as u8) - b'a' + 1]);
                    }
                    _ => return None,
                }
            }
            // a single character → itself; anything else is unknown.
            let mut chars = other.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) => Some(c.to_string().into_bytes()),
                _ => None,
            }
        }
    }
}

/// True when `key` is a name the runner can send bytes for.
pub(crate) fn is_known_key(key: &str) -> bool {
    key_to_bytes(key).is_some()
}

/// Every key name the normalizer can write (plus the aliases old scores use),
/// so a test can round-trip each one: name to bytes to name to bytes.
#[cfg(test)]
pub(crate) fn all_key_names() -> Vec<String> {
    let mut names: Vec<String> = [
        "enter",
        "tab",
        "space",
        "esc",
        "backspace",
        "up",
        "down",
        "left",
        "right",
        "home",
        "end",
        "insert",
        "delete",
        "pageup",
        "pagedown",
        "f1",
        "f2",
        "f3",
        "f4",
        "f5",
        "f6",
        "f7",
        "f8",
        "f9",
        "f10",
        "f11",
        "f12",
        "shift-tab",
        "return",
        "escape",
    ]
    .iter()
    .map(ToString::to_string)
    .collect();
    // Ctrl+H/I/J/M send the same bytes as backspace, tab and enter, so the
    // capture path decodes them to those names — they stay accepted by
    // `is_known_key` (old scores replay them as that byte) but are not names
    // the normalizer writes.
    for byte in b'a'..=b'z' {
        if matches!(byte, b'h' | b'i' | b'j' | b'm') {
            continue;
        }
        names.push(format!("ctrl+{}", byte as char));
    }
    for byte in (b'a'..=b'z').chain(b'0'..=b'9') {
        names.push(format!("alt+{}", byte as char));
    }
    const MODIFIERS: &[&str] = &[
        "shift-",
        "alt-",
        "ctrl+",
        "ctrl+shift-",
        "ctrl+alt-",
        "ctrl+alt+shift-",
        "alt+shift-",
    ];
    const BASES: &[&str] = &[
        "up",
        "down",
        "left",
        "right",
        "home",
        "end",
        "insert",
        "delete",
        "pageup",
        "pagedown",
        "f1",
        "f2",
        "f3",
        "f4",
        "f5",
        "f6",
        "f7",
        "f8",
        "f9",
        "f10",
        "f11",
        "f12",
        "enter",
        "tab",
        "space",
        "backspace",
    ];
    for modifier in MODIFIERS {
        for base in BASES {
            names.push(format!("{modifier}{base}"));
        }
    }
    // Modified letters/digits the `u` form writes (e.g. shift-a, ctrl+shift-z).
    // Plain ctrl+letter and alt+char keep their legacy encodings above.
    const CHAR_MODIFIERS: &[&str] = &[
        "shift-",
        "ctrl+shift-",
        "ctrl+alt-",
        "ctrl+alt+shift-",
        "alt+shift-",
    ];
    for byte in (b'a'..=b'z').chain(b'0'..=b'9') {
        let c = byte as char;
        for prefix in CHAR_MODIFIERS {
            names.push(format!("{prefix}{c}"));
        }
    }
    // Ctrl+digit has no control byte, so it uses the `u` form too.
    for digit in b'0'..=b'9' {
        names.push(format!("ctrl+{}", digit as char));
    }
    names
}

/// CSI modifier number for xterm-style encoding.
fn modifier_code(name: &str) -> Option<u8> {
    match name {
        "shift" => Some(2),
        "alt" => Some(3),
        "alt+shift" | "shift+alt" => Some(4),
        "ctrl" => Some(5),
        "ctrl+shift" | "shift+ctrl" => Some(6),
        "ctrl+alt" | "alt+ctrl" => Some(7),
        "ctrl+alt+shift" | "shift+ctrl+alt" | "ctrl+shift+alt" => Some(8),
        _ => None,
    }
}

/// Arrow/function key code for CSI sequences.
fn arrow_code(key: &str) -> Option<(u8, char)> {
    match key {
        "up" => Some((1, 'A')),
        "down" => Some((1, 'B')),
        "right" => Some((1, 'C')),
        "left" => Some((1, 'D')),
        "home" => Some((1, 'H')),
        "end" => Some((1, 'F')),
        "insert" => Some((2, '~')),
        "delete" => Some((3, '~')),
        "pageup" => Some((5, '~')),
        "pagedown" => Some((6, '~')),
        "f1" => Some((11, '~')),
        "f2" => Some((12, '~')),
        "f3" => Some((13, '~')),
        "f4" => Some((14, '~')),
        "f5" => Some((15, '~')),
        "f6" => Some((17, '~')),
        "f7" => Some((18, '~')),
        "f8" => Some((19, '~')),
        "f9" => Some((20, '~')),
        "f10" => Some((21, '~')),
        "f11" => Some((23, '~')),
        "f12" => Some((24, '~')),
        _ => None,
    }
}

/// F1-F4 with a modifier use the xterm short form (`ESC [ 1 ; m P`…`S`),
/// the same form the capture path decodes.
fn fkey_letter(key: &str) -> Option<char> {
    match key {
        "f1" => Some('P'),
        "f2" => Some('Q'),
        "f3" => Some('R'),
        "f4" => Some('S'),
        _ => None,
    }
}

/// Modified Enter/Tab/Space/Backspace use the `u` form (`ESC [ 13 ; m u`),
/// the same form the capture path decodes.
fn u_form_code(key: &str) -> Option<u8> {
    match key {
        "enter" => Some(13),
        "tab" => Some(9),
        "space" => Some(32),
        "backspace" => Some(127),
        _ => None,
    }
}

/// Parse "alt+<character>" into `ESC` followed by that character.
fn parse_alt_key(key: &str) -> Option<Vec<u8>> {
    let suffix = key.strip_prefix("alt+")?;
    let mut chars = suffix.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => {
            let mut seq = vec![0x1b];
            seq.extend_from_slice(c.to_string().as_bytes());
            Some(seq)
        }
        _ => None,
    }
}

/// Try to parse a modified key like "shift-up", "ctrl+f5", "alt-home" into
/// the corresponding CSI byte sequence.
fn parse_modifier_key(key: &str) -> Option<Vec<u8>> {
    // Try "modifier-key" or "modifier+key" separators.
    let (mod_name, base_key) = if let Some(pos) = key.find('-') {
        (&key[..pos], &key[pos + 1..])
    } else {
        let pos = key.find('+')?;
        (&key[..pos], &key[pos + 1..])
    };
    let mod_code = modifier_code(mod_name)?;
    if let Some(letter) = fkey_letter(base_key) {
        // e.g. \x1b[1;2P (Shift+F1)
        return Some(vec![0x1b, b'[', b'1', b';', b'0' + mod_code, letter as u8]);
    }
    if let Some(code) = u_form_code(base_key) {
        // e.g. \x1b[13;2u (Shift+Enter)
        let mut seq = vec![0x1b, b'['];
        seq.extend_from_slice(code.to_string().as_bytes());
        seq.push(b';');
        seq.push(b'0' + mod_code);
        seq.push(b'u');
        return Some(seq);
    }
    // A modified printable character uses the `u` form the capture path
    // decodes (e.g. shift-a -> ESC [ 97 ; 2 u). Plain ctrl+letter keeps its
    // single control byte and alt+char keeps its ESC prefix — those legacy
    // encodings are handled after this function returns.
    {
        let mut chars = base_key.chars();
        if let (Some(c), None) = (chars.next(), chars.next()) {
            let legacy = (mod_name == "ctrl" && c.is_ascii_alphabetic()) || mod_name == "alt";
            if !legacy && !c.is_control() {
                let mut seq = vec![0x1b, b'['];
                seq.extend_from_slice((c as u32).to_string().as_bytes());
                seq.push(b';');
                seq.push(b'0' + mod_code);
                seq.push(b'u');
                return Some(seq);
            }
        }
    }
    let (code, final_byte) = arrow_code(base_key)?;
    let mut seq = vec![0x1b, b'['];
    if final_byte == '~' {
        // e.g. \x1b[15;2~ (Shift+F5)
        seq.extend_from_slice(code.to_string().as_bytes());
        seq.push(b';');
        seq.push(b'0' + mod_code);
        seq.push(b'~');
    } else {
        // e.g. \x1b[1;2A (Shift+Up)
        seq.extend_from_slice(b"1;");
        seq.push(b'0' + mod_code);
        seq.push(final_byte as u8);
    }
    Some(seq)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_named_keys() {
        assert_eq!(key_to_bytes("enter"), Some(vec![b'\r']));
        assert_eq!(key_to_bytes("ctrl+c"), Some(vec![0x03]));
        assert_eq!(key_to_bytes("ctrl+s"), Some(vec![0x13]));
        assert_eq!(key_to_bytes("ctrl+a"), Some(vec![0x01]));
        assert_eq!(key_to_bytes("ctrl+z"), Some(vec![0x1a]));
        assert_eq!(key_to_bytes("tab"), Some(vec![b'\t']));
        assert_eq!(key_to_bytes("a"), Some(b"a".to_vec()));
        assert_eq!(key_to_bytes("up"), Some(vec![0x1b, b'[', b'A']));
    }

    #[test]
    fn maps_function_keys_to_csi() {
        // F1 = ESC [ 1 1 ~
        assert_eq!(key_to_bytes("f1"), Some(vec![0x1b, b'[', b'1', b'1', b'~']));
        // F2 = ESC [ 1 2 ~
        assert_eq!(key_to_bytes("f2"), Some(vec![0x1b, b'[', b'1', b'2', b'~']));
        // F12 = ESC [ 2 4 ~
        assert_eq!(
            key_to_bytes("f12"),
            Some(vec![0x1b, b'[', b'2', b'4', b'~'])
        );
    }

    #[test]
    fn maps_modified_arrow_keys() {
        // Shift+Up = ESC [ 1 ; 2 A
        assert_eq!(
            key_to_bytes("shift-up"),
            Some(vec![0x1b, b'[', b'1', b';', b'2', b'A'])
        );
        // Ctrl+Down = ESC [ 1 ; 5 B
        assert_eq!(
            key_to_bytes("ctrl-down"),
            Some(vec![0x1b, b'[', b'1', b';', b'5', b'B'])
        );
        // Alt+Right = ESC [ 1 ; 3 C
        assert_eq!(
            key_to_bytes("alt-right"),
            Some(vec![0x1b, b'[', b'1', b';', b'3', b'C'])
        );
    }

    #[test]
    fn maps_modified_function_keys() {
        // Shift+F5 = ESC [ 1 5 ; 2 ~
        assert_eq!(
            key_to_bytes("shift-f5"),
            Some(vec![0x1b, b'[', b'1', b'5', b';', b'2', b'~'])
        );
        // Ctrl+F12 = ESC [ 2 4 ; 5 ~
        assert_eq!(
            key_to_bytes("ctrl-f12"),
            Some(vec![0x1b, b'[', b'2', b'4', b';', b'5', b'~'])
        );
    }

    #[test]
    fn maps_modified_f1_to_f4_short_form() {
        // Shift+F1 = ESC [ 1 ; 2 P (xterm form, matches capture).
        assert_eq!(
            key_to_bytes("shift-f1"),
            Some(vec![0x1b, b'[', b'1', b';', b'2', b'P'])
        );
        assert_eq!(
            key_to_bytes("ctrl+f4"),
            Some(vec![0x1b, b'[', b'1', b';', b'5', b'S'])
        );
    }

    #[test]
    fn maps_shift_tab() {
        assert_eq!(key_to_bytes("shift-tab"), Some(vec![0x1b, b'[', b'Z']));
    }

    #[test]
    fn maps_alt_character() {
        assert_eq!(key_to_bytes("alt+x"), Some(vec![0x1b, b'x']));
        assert_eq!(key_to_bytes("alt+z"), Some(vec![0x1b, b'z']));
    }

    #[test]
    fn maps_modified_enter_tab_space() {
        // Shift+Enter uses the u form the capture path decodes.
        assert_eq!(
            key_to_bytes("shift-enter"),
            Some(vec![0x1b, b'[', b'1', b'3', b';', b'2', b'u'])
        );
        assert_eq!(
            key_to_bytes("ctrl+tab"),
            Some(vec![0x1b, b'[', b'9', b';', b'5', b'u'])
        );
    }

    #[test]
    fn maps_modified_letters_to_u_form() {
        // Shift+A uses the kitty u form the capture path decodes.
        assert_eq!(
            key_to_bytes("shift-a"),
            Some(vec![0x1b, b'[', b'9', b'7', b';', b'2', b'u'])
        );
        assert_eq!(
            key_to_bytes("ctrl+shift-z"),
            Some(vec![0x1b, b'[', b'1', b'2', b'2', b';', b'6', b'u'])
        );
        // Plain ctrl+letter keeps its single control byte, not the u form.
        assert_eq!(key_to_bytes("ctrl+a"), Some(vec![0x01]));
        // Alt+char keeps its ESC prefix.
        assert_eq!(key_to_bytes("alt+x"), Some(vec![0x1b, b'x']));
    }

    #[test]
    fn ctrl_bytes_with_dedicated_names_stay_known() {
        // Ctrl+H/I/J/M send backspace/tab/enter bytes: still accepted, so old
        // scores replay the same byte — but not in `all_key_names`, which the
        // capture path decodes to the dedicated names.
        for name in ["ctrl+h", "ctrl+i", "ctrl+j", "ctrl+m"] {
            assert!(is_known_key(name), "{name} must stay accepted");
            assert!(
                !all_key_names().contains(&name.to_string()),
                "{name} is never written by the normalizer"
            );
        }
    }

    #[test]
    fn run_skips_unknown_keys() {
        // Unknown names map to nothing, so the runner sends no bytes —
        // never Enter as a fallback.
        assert_eq!(key_to_bytes("unknown"), None);
        assert_eq!(key_to_bytes("ctrl+ab"), None);
        assert_eq!(key_to_bytes(""), None);
        assert!(!is_known_key("unknown"));
    }

    #[test]
    fn key_to_bytes_special_keys() {
        assert_eq!(key_to_bytes("space"), Some(vec![b' ']));
        assert_eq!(key_to_bytes("esc"), Some(vec![0x1b]));
        assert_eq!(key_to_bytes("escape"), Some(vec![0x1b]));
        assert_eq!(key_to_bytes("backspace"), Some(vec![0x7f]));
        assert_eq!(key_to_bytes("delete"), Some(vec![0x1b, b'[', b'3', b'~']));
        assert_eq!(key_to_bytes("insert"), Some(vec![0x1b, b'[', b'2', b'~']));
        assert_eq!(key_to_bytes("home"), Some(vec![0x1b, b'[', b'H']));
        assert_eq!(key_to_bytes("end"), Some(vec![0x1b, b'[', b'F']));
        assert_eq!(key_to_bytes("pageup"), Some(vec![0x1b, b'[', b'5', b'~']));
        assert_eq!(key_to_bytes("pagedown"), Some(vec![0x1b, b'[', b'6', b'~']));
    }

    #[test]
    fn key_to_bytes_ctrl_keys() {
        assert_eq!(key_to_bytes("ctrl+d"), Some(vec![0x04]));
        assert_eq!(key_to_bytes("ctrl+u"), Some(vec![0x15]));
        assert_eq!(key_to_bytes("ctrl+l"), Some(vec![0x0c]));
    }

    #[test]
    fn key_to_bytes_single_char() {
        assert_eq!(key_to_bytes("x"), Some(b"x".to_vec()));
        // Note: to_ascii_lowercase is applied, so "Z" becomes "z"
        assert_eq!(key_to_bytes("Z"), Some(b"z".to_vec()));
    }

    #[test]
    fn modifier_code_values() {
        assert_eq!(modifier_code("shift"), Some(2));
        assert_eq!(modifier_code("alt"), Some(3));
        assert_eq!(modifier_code("alt+shift"), Some(4));
        assert_eq!(modifier_code("ctrl"), Some(5));
        assert_eq!(modifier_code("ctrl+shift"), Some(6));
        assert_eq!(modifier_code("ctrl+alt"), Some(7));
        assert_eq!(modifier_code("ctrl+alt+shift"), Some(8));
        assert_eq!(modifier_code("unknown"), None);
    }

    #[test]
    fn arrow_code_values() {
        assert_eq!(arrow_code("up"), Some((1, 'A')));
        assert_eq!(arrow_code("down"), Some((1, 'B')));
        assert_eq!(arrow_code("right"), Some((1, 'C')));
        assert_eq!(arrow_code("left"), Some((1, 'D')));
        assert_eq!(arrow_code("f1"), Some((11, '~')));
        assert_eq!(arrow_code("f12"), Some((24, '~')));
        assert_eq!(arrow_code("unknown"), None);
    }

    #[test]
    fn parse_modifier_key_valid() {
        let seq = parse_modifier_key("shift-up").unwrap();
        assert_eq!(seq, vec![0x1b, b'[', b'1', b';', b'2', b'A']);
    }

    #[test]
    fn parse_modifier_key_with_plus_separator() {
        let seq = parse_modifier_key("ctrl+home").unwrap();
        assert_eq!(seq, vec![0x1b, b'[', b'1', b';', b'5', b'H']);
    }

    #[test]
    fn parse_modifier_key_unknown_mod() {
        assert!(parse_modifier_key("super-up").is_none());
    }

    #[test]
    fn parse_modifier_key_unknown_arrow() {
        assert!(parse_modifier_key("shift-unknown").is_none());
    }
}
