//! Embedded font registry. Each bundled monospace font is included at compile
//! time and looked up by the `font_family` name stored in the score's layout.

use fontdue::{Font, FontSettings};

/// A bundled font: its human-readable name and raw bytes.
struct BundledFont {
    name: &'static str,
    bytes: &'static [u8],
}

/// All fonts embedded in the binary.
const BUNDLED: &[BundledFont] = &[
    BundledFont {
        name: "DejaVu Sans Mono",
        bytes: include_bytes!("../assets/DejaVuSansMono.ttf"),
    },
    BundledFont {
        name: "JetBrains Mono",
        bytes: include_bytes!("../assets/JetBrainsMono-Regular.ttf"),
    },
    BundledFont {
        name: "IBM Plex Mono",
        bytes: include_bytes!("../assets/IBMPlexMono.ttf"),
    },
    BundledFont {
        name: "Liberation Mono",
        bytes: include_bytes!("../assets/LiberationMono-Regular.ttf"),
    },
    BundledFont {
        name: "Ubuntu Mono",
        bytes: include_bytes!("../assets/UbuntuMono.ttf"),
    },
    BundledFont {
        name: "Sometype Mono",
        bytes: include_bytes!("../assets/SometypeMono-Regular.ttf"),
    },
];

/// Wizard display strings (shown in the capture prompt picker).
pub const FONT_NAMES: &[&str] = &[
    "DejaVu Sans Mono   (best Unicode — MapSCII, box drawing)",
    "JetBrains Mono     (clean, modern, ligatures)",
    "IBM Plex Mono      (UniverLab landing font)",
    "Liberation Mono    (Courier New compatible)",
    "Ubuntu Mono        (compact, classic Ubuntu)",
    "Sometype Mono       (UniverLab brand face)",
];

/// Short key names stored in `layout.font_family`.
pub const FONT_KEYS: &[&str] = &[
    "DejaVu Sans Mono",
    "JetBrains Mono",
    "IBM Plex Mono",
    "Liberation Mono",
    "Ubuntu Mono",
    "Sometype Mono",
];

/// Default font (first entry).
pub const DEFAULT_FONT: &str = "DejaVu Sans Mono";

/// Parse a font key from the wizard display string.
/// "DejaVu Sans Mono   (best Unicode …)" → "DejaVu Sans Mono"
pub fn parse_font_name(display: &str) -> &str {
    display.split("   ").next().unwrap_or(display).trim()
}

/// The display name for a pane's font: its `font_family`, else the layout's,
/// else the default. Used for the SVG `<text>` fallback stack.
pub fn display_name(pane_family: Option<&str>, layout_family: Option<&str>) -> String {
    pane_family
        .or(layout_family)
        .unwrap_or(DEFAULT_FONT)
        .to_string()
}

/// The display name for a terminal pane's font: its `font_file` stem when set
/// (browser panes never reach here), else the family chain. The embedded
/// `@font-face` carries the real shapes; this only names the fallback stack.
pub fn display_name_for(pane: &crate::model::Pane, layout: &crate::model::Layout) -> String {
    if pane.kind == crate::model::PaneKind::Terminal {
        if let Some(path) = pane.font_file.as_ref() {
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                if !stem.is_empty() {
                    return stem.to_string();
                }
            }
        }
    }
    display_name(pane.font_family.as_deref(), layout.font_family.as_deref())
}

/// Whether `name` (a key or a wizard display string) names a bundled font.
/// The name is normalised with [`parse_font_name`] first (so the wizard's
/// display strings stay valid) and compared case-insensitively.
pub fn is_bundled(name: &str) -> bool {
    let key = parse_font_name(name);
    FONT_KEYS.iter().any(|k| k.eq_ignore_ascii_case(key))
}

/// The bundled names for the "use one of" validation hint, in [`FONT_KEYS`]
/// order.
pub fn bundled_list() -> String {
    FONT_KEYS.join(", ")
}

/// Validation message for a layout `font_family` that names no bundled font.
pub fn layout_family_problem(name: &str) -> String {
    format!(
        "layout.font_family '{}' is not a bundled font (use one of: {})",
        parse_font_name(name),
        bundled_list()
    )
}

/// Validation message for a terminal pane `font_family` that names no
/// bundled font.
pub fn pane_family_problem(pane_id: &str, name: &str) -> String {
    format!(
        "pane '{pane_id}': font_family '{}' is not a bundled font (use one of: {})",
        parse_font_name(name),
        bundled_list()
    )
}

/// Raw bytes of a bundled font by its key name. Falls back to the default.
/// Mirrors [`load`]'s lookup so the SVG embedder subsets the same bytes the
/// raster path draws with.
pub fn bytes(name: &str) -> &'static [u8] {
    BUNDLED
        .iter()
        .find(|f| f.name.eq_ignore_ascii_case(name))
        .map(|f| f.bytes)
        .unwrap_or(BUNDLED[0].bytes)
}

/// Load a font by its key name. Falls back to the default if unknown.
pub fn load(name: &str) -> Font {
    let bytes = BUNDLED
        .iter()
        .find(|f| f.name.eq_ignore_ascii_case(name))
        .map(|f| f.bytes)
        .unwrap_or(BUNDLED[0].bytes);
    Font::from_bytes(bytes, FontSettings::default()).expect("bundled font failed to parse")
}

/// Whether `bytes` parse as a TrueType/OpenType font. Shared by validation
/// and the exporters so both agree on what counts as a usable `font_file`.
pub fn is_font(bytes: &[u8]) -> bool {
    Font::from_bytes(bytes, FontSettings::default()).is_ok()
}

/// The bytes a terminal pane renders with: its `font_file` when set (a valid
/// file wins even over an unknown `font_family` — validation reports the
/// family separately), else the bundled bytes for its `font_family` (pane,
/// else layout, else the default).
/// Fails with the same message validation reports when the pane's
/// `font_file` cannot be read, when it is not a font, and when the
/// `font_family` it would use is not bundled. A `font_file` is valid exactly
/// when [`std::fs::read`] succeeds and [`is_font`] accepts the bytes,
/// whatever the file extension.
pub fn load_bytes_for(
    pane: &crate::model::Pane,
    layout: &crate::model::Layout,
) -> anyhow::Result<Vec<u8>> {
    if pane.kind == crate::model::PaneKind::Terminal {
        if let Some(path) = pane.font_file.as_ref() {
            let data = std::fs::read(path).map_err(|e| {
                anyhow::anyhow!(
                    "pane '{}': font_file '{}' is unreadable: {e}",
                    pane.id,
                    path.display()
                )
            })?;
            if !is_font(&data) {
                anyhow::bail!(
                    "pane '{}': font_file '{}' is not a valid TrueType/OpenType font",
                    pane.id,
                    path.display()
                );
            }
            return Ok(data);
        }
    }
    match pane
        .font_family
        .as_deref()
        .or(layout.font_family.as_deref())
    {
        None => Ok(bytes(DEFAULT_FONT).to_vec()),
        Some(name) if is_bundled(name) => Ok(bytes(parse_font_name(name)).to_vec()),
        Some(name) => {
            if pane.font_family.is_some() {
                Err(anyhow::anyhow!(pane_family_problem(&pane.id, name)))
            } else {
                Err(anyhow::anyhow!(layout_family_problem(name)))
            }
        }
    }
}

/// Load a font by wizard display string.
pub fn load_from_display(display: &str) -> Font {
    load(parse_font_name(display))
}

/// Load the monochrome emoji fallback font.
pub fn load_emoji() -> Font {
    const EMOJI_BYTES: &[u8] = include_bytes!("../assets/NotoEmoji-Regular.ttf");
    Font::from_bytes(EMOJI_BYTES, FontSettings::default())
        .expect("bundled emoji font failed to parse")
}

/// Load the last-resort fallback font (DejaVu Sans Mono).
pub fn load_last_resort() -> Font {
    const LAST_RESORT_BYTES: &[u8] = include_bytes!("../assets/DejaVuSansMono.ttf");
    Font::from_bytes(LAST_RESORT_BYTES, FontSettings::default())
        .expect("bundled DejaVu font failed to parse")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_font_name_strips_description() {
        assert_eq!(
            parse_font_name("DejaVu Sans Mono   (best Unicode — MapSCII, box drawing)"),
            "DejaVu Sans Mono"
        );
        assert_eq!(
            parse_font_name("JetBrains Mono     (clean, modern, ligatures)"),
            "JetBrains Mono"
        );
    }

    #[test]
    fn parse_font_name_plain_name() {
        assert_eq!(parse_font_name("DejaVu Sans Mono"), "DejaVu Sans Mono");
    }

    #[test]
    fn parse_font_name_empty() {
        assert_eq!(parse_font_name(""), "");
    }

    #[test]
    fn sometype_mono_is_bundled_and_loads() {
        assert!(is_bundled("Sometype Mono"));
        assert!(is_bundled("Sometype Mono       (UniverLab brand face)"));
        assert_ne!(bytes("Sometype Mono"), bytes(DEFAULT_FONT));
        assert!(is_font(bytes("Sometype Mono")));
        let font = load("Sometype Mono");
        assert!(font.metrics('A', 16.0).width > 0);
    }

    #[test]
    fn default_font_is_still_dejavu() {
        assert_eq!(DEFAULT_FONT, "DejaVu Sans Mono");
        assert_eq!(BUNDLED[0].name, DEFAULT_FONT);
    }

    #[test]
    fn font_constants_not_empty() {
        assert!(!FONT_NAMES.is_empty());
        assert!(!FONT_KEYS.is_empty());
        assert!(!DEFAULT_FONT.is_empty());
    }

    #[test]
    fn load_default_font_works() {
        let font = load(DEFAULT_FONT);
        let metrics = font.metrics('A', 16.0);
        assert!(metrics.width > 0);
    }

    #[test]
    fn load_unknown_font_falls_back_to_default() {
        let font = load("NonExistent Font Name");
        let metrics = font.metrics('A', 16.0);
        assert!(metrics.width > 0);
    }

    #[test]
    fn load_emoji_works() {
        let font = load_emoji();
        let metrics = font.metrics('\u{1F600}', 16.0);
        assert!(metrics.width > 0);
    }

    /// A temp copy of the bundled JetBrains bytes, for `font_file` tests.
    fn font_file_copy(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "demostage-test-fontfile-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("face.ttf");
        std::fs::write(&path, bytes("JetBrains Mono")).unwrap();
        path
    }

    fn terminal_pane() -> crate::model::Pane {
        crate::model::Pane {
            id: "c".into(),
            kind: crate::model::PaneKind::Terminal,
            x: 0,
            y: 0,
            width: 100,
            height: 100,
            font_family: Some("DejaVu Sans Mono".into()),
            font_size: Some(16),
            font_file: None,
            url: None,
            theme: None,
            reveal_at: None,
            hide_at: None,
            ignore_speed: false,
        }
    }

    fn layout() -> crate::model::Layout {
        crate::model::Layout {
            width: 100,
            height: 100,
            fps: 15,
            line_height: 1.0,
            background: None,
            font_family: None,
            font_size: None,
            panes: vec![],
        }
    }

    #[test]
    fn font_file_wins_over_font_family() {
        let path = font_file_copy("wins");
        let mut pane = terminal_pane();
        pane.font_file = Some(path.clone());
        let got = load_bytes_for(&pane, &layout()).expect("valid font file loads");
        assert_eq!(got, bytes("JetBrains Mono"));
        assert_ne!(got, bytes("DejaVu Sans Mono").to_vec());
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn browser_panes_ignore_font_file() {
        let path = font_file_copy("browser");
        let mut pane = terminal_pane();
        pane.kind = crate::model::PaneKind::Browser;
        pane.font_file = Some(path.clone());
        let got = load_bytes_for(&pane, &layout()).expect("browser falls back to family");
        assert_eq!(got, bytes("DejaVu Sans Mono"));
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn load_bytes_for_rejects_a_missing_font_file() {
        let mut pane = terminal_pane();
        pane.font_file = Some(std::path::PathBuf::from("/no/such/font.ttf"));
        let err = load_bytes_for(&pane, &layout()).expect_err("missing file must fail");
        assert!(err.to_string().contains("unreadable"), "got {err}");
    }

    #[test]
    fn load_bytes_for_rejects_an_unknown_family() {
        let mut pane = terminal_pane();
        pane.font_family = Some("JetBrain Mono".into());
        let err = load_bytes_for(&pane, &layout()).expect_err("unknown family must fail");
        let msg = err.to_string();
        assert!(msg.contains("font_family"), "got {msg}");
        assert!(msg.contains("JetBrain Mono"), "got {msg}");
    }

    #[test]
    fn is_font_accepts_bundled_fonts_and_rejects_noise() {
        assert!(is_font(bytes("DejaVu Sans Mono")));
        assert!(!is_font(b"not a font at all"));
        assert!(!is_font(b""));
    }
}
