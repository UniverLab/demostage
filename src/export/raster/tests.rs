use super::cells::{block_cell, box_arms, box_cell, braille_cell, solid_cell, xterm256, ANSI16};
use super::glyph::{rasterize_with_fallback, GlyphBlit};
use super::*;
use vt100::Color;

#[test]
fn precache_glyphs_caches_what_the_recording_prints() {
    let rec = Recording {
        cols: 16,
        rows: 2,
        title: "t".into(),
        events: vec![(0.0, "\u{2588}\u{2591}\u{2192} caf\u{e9}".into())],
        captions: vec![],
        focuses: vec![],
        duration: 0.1,
    };
    let font = fonts::load(fonts::DEFAULT_FONT);
    let emoji = fonts::load_emoji();
    let last_resort = fonts::load_last_resort();
    let mut glyphs = HashMap::new();
    let mut report = FallbackReport::new();

    precache_glyphs(
        &rec,
        &mut glyphs,
        &font,
        &emoji,
        &last_resort,
        16.0,
        &mut report,
    );

    // Every non-ASCII glyph the capture prints is cached up front …
    assert!(
        glyphs.contains_key(&'\u{2588}'),
        "banner block must be cached"
    );
    assert!(
        glyphs.contains_key(&'\u{2591}'),
        "shade block must be cached"
    );
    assert!(glyphs.contains_key(&'\u{2192}'), "arrow must be cached");
    assert!(
        glyphs.contains_key(&'\u{e9}'),
        "accented letter must be cached"
    );
    // … but control characters and whitespace never are.
    assert!(!glyphs.contains_key(&'\n'));
    assert!(!glyphs.contains_key(&' '));
}

#[test]
fn parses_hex_colors() {
    assert_eq!(parse_hex("#0b0f14"), Some([11, 15, 20]));
    assert_eq!(parse_hex("ffffff"), Some([255, 255, 255]));
    assert_eq!(parse_hex("bad"), None);
}

#[test]
fn resolves_ansi_and_rgb() {
    assert_eq!(resolve(Color::Idx(1), DEFAULT_FG), ANSI16[1]);
    assert_eq!(resolve(Color::Rgb(10, 20, 30), DEFAULT_FG), [10, 20, 30]);
    assert_eq!(resolve(Color::Default, [1, 2, 3]), [1, 2, 3]);
}

#[test]
fn xterm_cube_endpoints() {
    assert_eq!(xterm256(16), [0, 0, 0]);
    assert_eq!(xterm256(231), [255, 255, 255]);
    assert_eq!(xterm256(232), [8, 8, 8]);
}

#[test]
fn braille_dots_render_procedurally() {
    // The bundled fonts have no braille glyphs, so these must come from
    // solid_cell (procedural), not the font — and each pattern must differ.
    let cov = |ch: char| solid_cell(ch, 10, 20).map(|v| v.iter().filter(|&&p| p > 0).count());
    // Blank braille → an empty (space-like) cell, but still handled here.
    assert_eq!(cov('\u{2800}'), Some(0));
    // A single dot has far less ink than the full 8-dot pattern.
    let one = cov('⠁').expect("single dot handled");
    let full = cov('⣿').expect("full pattern handled");
    assert!(one > 0, "single braille dot must draw ink");
    assert!(
        full > one * 4,
        "8-dot braille must be much denser than 1-dot: {full} vs {one}"
    );
    // A non-braille char falls through to the font (None here).
    assert_eq!(solid_cell('a', 10, 20), None);
}

#[test]
fn caption_overlay_picks_latest_nonempty() {
    let c = CaptionOverlay::new(
        vec![
            (0.0, "step 1".into()),
            (1.0, "step 2".into()),
            (2.0, String::new()),
        ],
        18.0,
        fonts::DEFAULT_FONT,
        fonts::load_emoji(),
        fonts::load_last_resort(),
    )
    .unwrap();
    assert_eq!(c.active(0.0), Some("step 1"));
    assert_eq!(c.active(0.9), Some("step 1"));
    assert_eq!(c.active(1.5), Some("step 2"));
    assert_eq!(c.active(2.5), None); // cleared by the empty caption
}

#[test]
fn box_arms_returns_none_for_non_box() {
    assert_eq!(box_arms('a'), None);
    assert_eq!(box_arms(' '), None);
}

#[test]
fn box_arms_known_glyphs() {
    assert_eq!(box_arms('─'), Some((false, false, true, true)));
    assert_eq!(box_arms('│'), Some((true, true, false, false)));
    assert_eq!(box_arms('┌'), Some((false, true, false, true)));
    assert_eq!(box_arms('┐'), Some((false, true, true, false)));
    assert_eq!(box_arms('└'), Some((true, false, false, true)));
    assert_eq!(box_arms('┘'), Some((true, false, true, false)));
    assert_eq!(box_arms('┼'), Some((true, true, true, true)));
    assert_eq!(box_arms('├'), Some((true, true, false, true)));
    assert_eq!(box_arms('┤'), Some((true, true, true, false)));
    assert_eq!(box_arms('┬'), Some((false, true, true, true)));
    assert_eq!(box_arms('┴'), Some((true, false, true, true)));
}

#[test]
fn box_cell_produces_nonempty_for_line_glyphs() {
    let v = box_cell('─', 20, 10).unwrap();
    assert!(v.iter().any(|&p| p > 0));
    let v = box_cell('│', 20, 10).unwrap();
    assert!(v.iter().any(|&p| p > 0));
    assert!(box_cell('a', 10, 10).is_none());
}

#[test]
fn block_cell_covers_all_special_chars() {
    // Full block
    let v = block_cell('█', 4, 4).unwrap();
    assert!(v.iter().all(|&p| p == 255));
    // Light shade
    let v = block_cell('░', 4, 4).unwrap();
    assert!(v.iter().all(|&p| p == 64));
    // Medium shade
    let v = block_cell('▒', 4, 4).unwrap();
    assert!(v.iter().all(|&p| p == 128));
    // Dark shade
    let v = block_cell('▓', 4, 4).unwrap();
    assert!(v.iter().all(|&p| p == 192));
    // Upper half
    let v = block_cell('▀', 4, 4).unwrap();
    assert!(v[0] == 255);
    assert!(v[4 * 4 - 1] == 0);
    // Lower half
    let v = block_cell('▄', 4, 4).unwrap();
    assert!(v[0] == 0);
    assert!(v[4 * 4 - 1] == 255);
    // Non-block char
    assert!(block_cell('z', 4, 4).is_none());
}

#[test]
fn solid_cell_delegates_to_correct_handler() {
    assert!(solid_cell('█', 4, 4).is_some());
    assert!(solid_cell('─', 4, 4).is_some());
    assert!(solid_cell('⠁', 4, 8).is_some());
    assert!(solid_cell('a', 4, 4).is_none());
}

#[test]
fn xterm256_greyscale_ramp() {
    // Greyscale: 232..=255 → v = 8 + (i - 232) * 10
    assert_eq!(xterm256(232), [8, 8, 8]);
    assert_eq!(xterm256(255), [238, 238, 238]);
}

#[test]
fn xterm256_index_below_16_uses_ansi16() {
    assert_eq!(xterm256(0), ANSI16[0]);
    assert_eq!(xterm256(7), ANSI16[7]);
}

#[test]
fn resolve_ansi_high_index() {
    // Index >= 16 goes through xterm256
    let c = resolve(Color::Idx(240), DEFAULT_FG);
    assert_eq!(c[0], c[1]); // greyscale = equal channels
}

#[test]
fn caption_active_empty_before_first() {
    let c = CaptionOverlay::new(
        vec![(1.0, "hello".into())],
        18.0,
        fonts::DEFAULT_FONT,
        fonts::load_emoji(),
        fonts::load_last_resort(),
    )
    .unwrap();
    assert_eq!(c.active(0.5), None);
    assert_eq!(c.active(1.0), Some("hello"));
}

#[test]
fn caption_active_empty_list() {
    let c = CaptionOverlay::new(
        vec![],
        18.0,
        fonts::DEFAULT_FONT,
        fonts::load_emoji(),
        fonts::load_last_resort(),
    )
    .unwrap();
    assert_eq!(c.active(0.0), None);
}

#[test]
fn parse_hex_with_hash_prefix() {
    assert_eq!(parse_hex("#ff0000"), Some([255, 0, 0]));
}

#[test]
fn parse_hex_with_whitespace() {
    assert_eq!(parse_hex("  00ff00  "), Some([0, 255, 0]));
}

#[test]
fn parse_hex_too_short() {
    assert_eq!(parse_hex("abc"), None);
}

#[test]
fn parse_hex_too_long() {
    assert_eq!(parse_hex("aabbccdd"), None);
}

#[test]
fn parse_hex_invalid_hex() {
    assert_eq!(parse_hex("zzzzzz"), None);
}

#[test]
fn grid_uses_measured_advance_not_heuristic() {
    let score: Score = toml::from_str(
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
  font_size = 20
"#,
    )
    .unwrap();
    let pane = &score.layout.panes[0];
    let bytes = crate::fonts::bytes(crate::fonts::DEFAULT_FONT);
    let (cell_w, _) = crate::export::geometry::cell_metrics(bytes, 20.0, 1.0);
    let grid = crate::export::geometry::grid_for(pane, &score.layout, bytes);
    assert_eq!(grid.cell_w, cell_w.floor().max(1.0) as usize);
    assert_eq!(grid.cols, (100.0 / cell_w).floor() as usize);
}

#[test]
fn grid_minimum_one() {
    let score: Score = toml::from_str(
        r#"
[demo]
name = "t"
[layout]
width = 100
height = 100
line_height = 0.3
  [[layout.panes]]
  id = "c"
  type = "terminal"
  x = 0
  y = 0
  width = 100
  height = 100
  font_size = 1
"#,
    )
    .unwrap();
    let pane = &score.layout.panes[0];
    let grid = crate::export::geometry::grid_for(
        pane,
        &score.layout,
        crate::fonts::bytes(crate::fonts::DEFAULT_FONT),
    );
    assert!(grid.cols >= 1);
    assert!(grid.rows >= 1);
}

#[test]
fn plan_computes_pixel_dimensions() {
    use crate::export::run::Recording;
    let rec = Recording {
        cols: 80,
        rows: 24,
        title: "t".into(),
        events: vec![],
        captions: vec![],
        focuses: vec![],
        duration: 0.0,
    };
    let score: Score = toml::from_str(
        r#"
[demo]
name = "t"
[layout]
width = 800
height = 480
  [[layout.panes]]
  id = "c"
  type = "terminal"
  x = 0
  y = 0
  width = 800
  height = 480
  font_size = 20
"#,
    )
    .unwrap();
    let p = plan(&rec, &score);
    assert_eq!(p.width, 800, "exports are exactly the layout canvas");
    assert_eq!(p.height, 480, "exports are exactly the layout canvas");
    assert_eq!(p.fps, 15);
}

/// Frames are canvas-sized: the terminal sub-frame composites at the pane
/// origin and the canvas outside the pane shows the layout background.
#[test]
fn render_frames_fill_the_canvas_around_an_inset_pane() {
    use crate::export::run::Recording;
    let rec = Recording {
        cols: 80,
        rows: 24,
        title: "t".into(),
        events: vec![(0.0, "hi".into())],
        captions: vec![],
        focuses: vec![],
        duration: 0.2,
    };
    let score: Score = toml::from_str(
        r##"
[demo]
name = "t"
[layout]
width = 1080
height = 1080
background = "#112233"
  [[layout.panes]]
  id = "c"
  type = "terminal"
  x = 140
  y = 90
  width = 800
  height = 900
  font_size = 16
"##,
    )
    .unwrap();
    let mut frames: Vec<Vec<u8>> = Vec::new();
    let (plan, _) = render_frames(&rec, &score, |f| frames.push(f.to_vec())).unwrap();
    assert_eq!((plan.width, plan.height), (1080, 1080));
    assert!(!frames.is_empty(), "frames were produced");
    let first = &frames[0];
    assert_eq!(first.len(), 1080 * 1080 * 4);
    assert_eq!(
        &first[0..4],
        &[0x11, 0x22, 0x33, 255],
        "canvas corner is background"
    );
    let last = (1080 * 1080 - 1) * 4;
    assert_eq!(&first[last..last + 4], &[0x11, 0x22, 0x33, 255]);
}

#[test]
fn plan_minimum_fps_is_one() {
    use crate::export::run::Recording;
    let rec = Recording {
        cols: 80,
        rows: 24,
        title: "t".into(),
        events: vec![],
        captions: vec![],
        focuses: vec![],
        duration: 0.0,
    };
    let score: Score = toml::from_str(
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
    )
    .unwrap();
    let p = plan(&rec, &score);
    assert!(p.fps >= 1);
}

/// A caption drawn with a font that lacks the character must still render it
/// through the fallback chain AND report it. This is the caption-side twin of
/// the terminal path: a fixed symbol table pre-cached in `new` used to fill the
/// map behind `entry().or_insert_with()`, so `✗` came out blank and silent.
#[test]
fn caption_falls_back_and_reports_a_char_the_primary_font_lacks() {
    assert!(
        !fonts::load("IBM Plex Mono").has_glyph('\u{2717}'),
        "premise: IBM Plex Mono has no U+2717"
    );
    let mut c = CaptionOverlay::new(
        vec![(0.0, "\u{2717}".into())],
        18.0,
        "IBM Plex Mono",
        fonts::load_emoji(),
        fonts::load_last_resort(),
    )
    .unwrap();
    let (w, h) = (200, 100);
    let mut img = vec![0u8; w * h * 4];
    let mut report = FallbackReport::with_primary_name("IBM Plex Mono");
    c.draw(&mut img, w, h, 0.0, &mut report);

    assert!(!report.is_empty(), "the fallback went unreported");
    let lines = report.format("demo");
    assert!(
        lines.iter().any(|l| l.contains('\u{2717}')),
        "report does not name the character: {lines:?}"
    );
    let (m, cov) = c.glyphs.get(&'\u{2717}').expect("glyph was never cached");
    assert!(m.width > 0 && !cov.is_empty(), "rendered blank");
}

#[test]
fn caption_draw_does_not_panic_on_small_image() {
    let mut c = CaptionOverlay::new(
        vec![(0.0, "test".into())],
        18.0,
        fonts::DEFAULT_FONT,
        fonts::load_emoji(),
        fonts::load_last_resort(),
    )
    .unwrap();
    // Very small image — bar_h > h, so draw is a no-op
    let mut img = vec![0u8; 10 * 10 * 4];
    let mut report = FallbackReport::new();
    c.draw(&mut img, 10, 10, 0.5, &mut report);
}

#[test]
fn caption_draw_renders_text() {
    let mut c = CaptionOverlay::new(
        vec![(0.0, "A".into())],
        18.0,
        fonts::DEFAULT_FONT,
        fonts::load_emoji(),
        fonts::load_last_resort(),
    )
    .unwrap();
    let w = 200;
    let h = 100;
    let mut img = vec![0u8; w * h * 4];
    let mut report = FallbackReport::new();
    c.draw(&mut img, w, h, 0.5, &mut report);
    // Some pixels should have been modified (the caption bar darkens existing pixels)
    assert!(img.iter().any(|&p| p != 0));
}

#[test]
fn caption_draw_empty_text_is_noop() {
    let mut c = CaptionOverlay::new(
        vec![(0.0, String::new())],
        18.0,
        fonts::DEFAULT_FONT,
        fonts::load_emoji(),
        fonts::load_last_resort(),
    )
    .unwrap();
    let mut img = vec![128u8; 100 * 50 * 4];
    let before = img.clone();
    let mut report = FallbackReport::new();
    c.draw(&mut img, 100, 50, 0.5, &mut report);
    assert_eq!(img, before);
}

#[test]
fn block_cell_eighths() {
    // Upper one-eighth
    let v = block_cell('▔', 8, 8).unwrap();
    assert!(v[0] == 255); // top row filled
    assert!(v[7 * 8] == 0); // bottom row empty
                            // Lower one-eighth
    let v = block_cell('▁', 8, 8).unwrap();
    assert!(v[0] == 0);
    assert!(v[7 * 8] == 255);
}

#[test]
fn block_cell_left_right_eighths() {
    // Left half
    let v = block_cell('▌', 8, 8).unwrap();
    assert!(v[0] == 255);
    assert!(v[4] == 0);
    // Right half
    let v = block_cell('▐', 8, 8).unwrap();
    assert!(v[0] == 0);
    assert!(v[4] == 255);
}

#[test]
fn block_cell_quadrants() {
    // ▖ (BL quadrant): rows 2-3, cols 0-1 filled
    let v = block_cell('▖', 4, 4).unwrap();
    assert!(v[0] == 0); // row0 col0: empty
    assert!(v[2 * 4] == 255); // row2 col0: filled
    assert!(v[2 * 4 + 3] == 0); // row2 col3: empty
}

// ── resolve / xterm256 ───────────────────────────────────────────

#[test]
fn resolve_default_color() {
    assert_eq!(resolve(Color::Default, [10, 20, 30]), [10, 20, 30]);
}

#[test]
fn resolve_ansi16_colors() {
    let c = resolve(Color::Idx(0), [0, 0, 0]);
    assert_eq!(c, ANSI16[0]);
    let c = resolve(Color::Idx(1), [0, 0, 0]);
    assert_eq!(c, ANSI16[1]);
}

#[test]
fn resolve_rgb_color() {
    assert_eq!(
        resolve(Color::Rgb(100, 150, 200), [0, 0, 0]),
        [100, 150, 200]
    );
}

#[test]
fn xterm256_grayscale_ramp() {
    let c = xterm256(232);
    assert_eq!(c[0], c[1]);
    assert_eq!(c[1], c[2]);
    assert!(c[0] > 0);
    // Max grayscale is 8 + (255-232)*10 = 238
    let c = xterm256(255);
    assert_eq!(c[0], 238);
}

#[test]
fn xterm256_color_cube() {
    // Index 16 = R=0 G=0 B=0 (lvl(0)=0)
    let c = xterm256(16);
    assert_eq!(c, [0, 0, 0]);
    // Index 19 = R=0 G=0 B=lvl(3)=55+120=175
    let c = xterm256(19);
    assert_eq!(c, [0, 0, 175]);
    // Index 51 = i=35: R=lvl(0)=0 G=lvl(5)=255 B=lvl(5)=255
    let c = xterm256(51);
    assert_eq!(c, [0, 255, 255]);
}

#[test]
fn parse_hex_valid() {
    assert_eq!(parse_hex("#ff0000"), Some([255, 0, 0]));
    assert_eq!(parse_hex("00ff00"), Some([0, 255, 0]));
    assert_eq!(parse_hex("  #0000ff  "), Some([0, 0, 255]));
}

#[test]
fn parse_hex_invalid() {
    assert_eq!(parse_hex("xyz"), None);
    assert_eq!(parse_hex("12345"), None);
    assert_eq!(parse_hex("#1234567"), None);
}

#[test]
fn braille_cell_basic() {
    // Braille character U+2800 (empty) → all dots empty
    let v = braille_cell('\u{2800}', 6, 8).unwrap();
    assert!(v.iter().all(|&p| p == 0));
}

#[test]
fn braille_cell_dot1_fills_some_pixels() {
    // U+2801 = dot 1 (col 0, row 0)
    let v = braille_cell('\u{2801}', 6, 8).unwrap();
    assert!(v.iter().any(|&p| p > 0), "dot 1 should fill some pixels");
}

#[test]
fn braille_cell_all_dots_fills_many() {
    // U+28FF = all 8 dots
    let v = braille_cell('\u{28FF}', 6, 8).unwrap();
    let filled = v.iter().filter(|&&p| p > 0).count();
    assert!(filled > 10, "all dots should fill many pixels");
}

#[test]
fn braille_cell_outside_range() {
    assert!(braille_cell('A', 4, 6).is_none());
    assert!(braille_cell('\u{2900}', 4, 6).is_none());
}

#[test]
fn solid_cell_fills_all() {
    let v = solid_cell('█', 4, 4).unwrap();
    assert!(v.iter().all(|&p| p == 255));
}

#[test]
fn solid_cell_none_for_printable_text() {
    // Regular characters are not block/box/braille
    assert!(solid_cell('A', 4, 4).is_none());
}

// ── blit_glyph ────────────────────────────────────────────────

#[test]
fn blit_glyph_draws_within_bounds() {
    let mut img = vec![0u8; 20 * 20 * 4];
    let m = fontdue::Metrics {
        width: 8,
        height: 12,
        xmin: 0,
        ymin: -2,
        advance_width: 8.0,
        advance_height: 0.0,
        bounds: fontdue::OutlineBounds {
            xmin: 0.0,
            ymin: -2.0,
            width: 8.0,
            height: 12.0,
        },
    };
    let cov = vec![255u8; 8 * 12];
    GlyphBlit {
        m: &m,
        cov: &cov,
        ox: 2,
        top: 4,
        fg: [255, 0, 0],
    }
    .draw(&mut img, 20, 20);
    // Some pixels should be red now
    let mut found = false;
    for y in 0..20 {
        for x in 0..20 {
            let p = (y * 20 + x) * 4;
            if img[p] == 255 && img[p + 1] == 0 && img[p + 2] == 0 {
                found = true;
                break;
            }
        }
        if found {
            break;
        }
    }
    assert!(found, "blit_glyph should draw red pixels");
}

#[test]
#[allow(clippy::chunks_exact_to_as_chunks)]
fn blit_glyph_clips_at_top() {
    let mut img_clipped = vec![0u8; 20 * 20 * 4];
    let mut img_full = vec![0u8; 20 * 20 * 4];
    let m = fontdue::Metrics {
        width: 4,
        height: 8,
        xmin: 0,
        ymin: 0,
        advance_width: 4.0,
        advance_height: 0.0,
        bounds: fontdue::OutlineBounds {
            xmin: 0.0,
            ymin: 0.0,
            width: 4.0,
            height: 8.0,
        },
    };
    let cov = vec![255u8; 4 * 8];
    // top = -4 clips the top half of the glyph
    GlyphBlit {
        m: &m,
        cov: &cov,
        ox: 0,
        top: -4,
        fg: [0, 255, 0],
    }
    .draw(&mut img_clipped, 20, 20);
    // top = 0 draws the full glyph
    GlyphBlit {
        m: &m,
        cov: &cov,
        ox: 0,
        top: 0,
        fg: [0, 255, 0],
    }
    .draw(&mut img_full, 20, 20);
    let clipped_pixels: usize = img_clipped
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[1] == 255)
        .count();
    let full_pixels: usize = img_full
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[1] == 255)
        .count();
    assert!(
        clipped_pixels < full_pixels,
        "clipped glyph should have fewer green pixels"
    );
}

#[test]
fn blit_glyph_clips_at_right() {
    let mut img = vec![0u8; 10 * 10 * 4];
    let m = fontdue::Metrics {
        width: 8,
        height: 4,
        xmin: 0,
        ymin: 0,
        advance_width: 8.0,
        advance_height: 0.0,
        bounds: fontdue::OutlineBounds {
            xmin: 0.0,
            ymin: 0.0,
            width: 8.0,
            height: 4.0,
        },
    };
    let cov = vec![255u8; 8 * 4];
    // ox = 6, so pixels 6..14 would go out of bounds (w=10)
    GlyphBlit {
        m: &m,
        cov: &cov,
        ox: 6,
        top: 0,
        fg: [0, 0, 255],
    }
    .draw(&mut img, 10, 10);
    // Column 9 should have blue, columns 10+ should be untouched
    for y in 0..4 {
        let p = (y * 10 + 9) * 4;
        assert_eq!(img[p + 2], 255, "rightmost column should be blue");
    }
}

#[test]
fn blit_glyph_zero_coverage_does_nothing() {
    let mut img = vec![128u8; 10 * 10 * 4];
    let m = fontdue::Metrics {
        width: 4,
        height: 4,
        xmin: 0,
        ymin: 0,
        advance_width: 4.0,
        advance_height: 0.0,
        bounds: fontdue::OutlineBounds {
            xmin: 0.0,
            ymin: 0.0,
            width: 4.0,
            height: 4.0,
        },
    };
    let cov = vec![0u8; 4 * 4]; // all zeros
    GlyphBlit {
        m: &m,
        cov: &cov,
        ox: 0,
        top: 0,
        fg: [255, 255, 255],
    }
    .draw(&mut img, 10, 10);
    // Nothing should change
    assert!(img.iter().all(|&p| p == 128));
}

// ── block_cell additional branches ─────────────────────────────

#[test]
fn block_cell_left_eighths() {
    // ▉ (left 7 eighths)
    let v = block_cell('▉', 8, 8).unwrap();
    let filled_cols: usize = (0..8).filter(|&x| v[x] == 255).count();
    assert!(filled_cols >= 6, "▉ should fill most of the width");
}

#[test]
fn block_cell_right_eighths() {
    // ▏ (U+258F, left one eighth): fill = w * (0x2590 - 0x258F) / 8 = w * 1 / 8
    let v = block_cell('▏', 8, 8).unwrap();
    assert!(v[0] == 255, "leftmost col should be filled");
    assert!(v[7] == 0, "rightmost col should be empty");
}

// ── render_cells ───────────────────────────────────────────────

#[test]
#[allow(clippy::chunks_exact_to_as_chunks)]
fn render_cells_empty_screen() {
    let rec = Recording {
        cols: 4,
        rows: 2,
        title: "t".into(),
        events: vec![],
        captions: vec![],
        focuses: vec![],
        duration: 0.0,
    };
    let score: Score = toml::from_str(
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
"#,
    )
    .unwrap();
    let mut source = FrameSource::new(&rec, &score).unwrap();
    let frame = source.next_frame().unwrap();
    // The sub-frame is the pane's grid in pixels (derived, not the rec grid).
    let (fw, fh) = source.dims();
    assert_eq!(frame.len(), fw * fh * 4);
    // All pixels should be fully opaque.
    for px in frame.as_chunks::<4>().0 {
        assert_eq!(px[3], 255);
    }
}

#[test]
fn render_cells_with_text() {
    let rec = Recording {
        cols: 10,
        rows: 2,
        title: "t".into(),
        events: vec![(0.0, "Hello".into())],
        captions: vec![],
        focuses: vec![],
        duration: 0.1,
    };
    let score: Score = toml::from_str(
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
"#,
    )
    .unwrap();
    let mut source = FrameSource::new(&rec, &score).unwrap();
    let frame = source.next_frame().unwrap();
    // Should produce a frame
    assert!(!frame.is_empty());
}

// ── box_cell additional variants ───────────────────────────────

#[test]
fn box_cell_all_variants() {
    let glyphs = [
        '─', '━', '│', '┃', '┌', '┏', '┐', '┓', '└', '┗', '┘', '┛', '├', '┣', '┤', '┫', '┬', '┳',
        '┴', '┻', '┼', '╋',
    ];
    for ch in glyphs {
        let v = box_cell(ch, 16, 10).unwrap();
        assert!(
            v.iter().any(|&p| p > 0),
            "box glyph {ch} should draw something"
        );
    }
}

// ── block_cell quadrant variants ───────────────────────────────

#[test]
fn block_cell_all_quadrants() {
    let quadrants = ['▖', '▗', '▘', '▙', '▚', '▛', '▜', '▝', '▞', '▟'];
    for ch in quadrants {
        let v = block_cell(ch, 4, 4).unwrap();
        assert!(
            v.iter().any(|&p| p > 0),
            "quadrant {ch} should have filled pixels"
        );
    }
}

// ── braille_cell specific dot patterns ─────────────────────────

#[test]
fn braille_cell_dot4_fills_right_column() {
    // U+2808 = dot 4 (col 1, row 0)
    let v = braille_cell('\u{2808}', 6, 8).unwrap();
    // Right side should have some filled pixels
    let right_filled: usize = (0..8).filter(|&y| (3..6).any(|x| v[y * 6 + x] > 0)).count();
    assert!(right_filled > 0, "dot 4 should fill right column");
}

#[test]
fn braille_cell_all_dots_pattern() {
    // U+28FF = all 8 dots
    let v = braille_cell('\u{28FF}', 10, 16).unwrap();
    let filled = v.iter().filter(|&&p| p > 0).count();
    assert!(filled > 30, "all dots should fill many pixels");
}

// ── Fallback chain tests ───────────────────────────────────────

#[test]
fn fallback_chain_three_level_coverage() {
    let ibm_plex = fonts::load("IBM Plex Mono");
    let emoji = fonts::load_emoji();
    let dejavu = fonts::load_last_resort();
    let px = 16.0;

    assert!(!ibm_plex.has_glyph('✗'), "✗ must not be in IBM Plex Mono");

    let mut report = FallbackReport::new();
    let (m, _) = rasterize_with_fallback(&ibm_plex, &emoji, &dejavu, '✗', px, &mut report);
    assert!(m.width > 0, "✗ must be non-zero after the change");
    assert_eq!(
        report.fallen_back.get(&'✗'),
        Some(&"DejaVu Sans Mono"),
        "✗ must fall back to DejaVu Sans Mono"
    );

    let mut report = FallbackReport::new();
    let (m, _) = rasterize_with_fallback(&ibm_plex, &emoji, &dejavu, '😀', px, &mut report);
    assert!(m.width > 0, "😀 must be non-zero");
    assert_eq!(
        report.fallen_back.get(&'😀'),
        Some(&"Noto Emoji"),
        "😀 must come from the emoji font"
    );

    let mut report = FallbackReport::new();
    let (m, _) = rasterize_with_fallback(&ibm_plex, &emoji, &dejavu, 'A', px, &mut report);
    assert!(m.width > 0, "A must be non-zero");
    assert!(
        !report.fallen_back.contains_key(&'A'),
        "A must never appear in fallen_back"
    );
    assert!(
        !report.unresolved.contains(&'A'),
        "A must not be unresolved"
    );
}

#[test]
fn fallback_chain_primary_wins_over_dejavu() {
    // A character present in both IBM Plex Mono and DejaVu should be drawn
    // by the primary font (IBM Plex Mono), not DejaVu.
    let ibm_plex = fonts::load("IBM Plex Mono");
    let emoji = fonts::load_emoji();
    let dejavu = fonts::load_last_resort();
    let px = 16.0;

    // '→' (U+2192) is present in both IBM Plex Mono and DejaVu
    let (m_primary, _) = ibm_plex.rasterize('→', px);
    assert!(m_primary.width > 0, "→ should be in IBM Plex Mono");

    let (m_dejavu, _) = dejavu.rasterize('→', px);
    assert!(m_dejavu.width > 0, "→ should be in DejaVu");

    // The fallback chain should use the primary font
    let mut report = FallbackReport::new();
    let (m, _) = rasterize_with_fallback(&ibm_plex, &emoji, &dejavu, '→', px, &mut report);
    assert!(m.width > 0, "→ should be non-zero");
    assert!(
        !report.fallen_back.contains_key(&'→'),
        "→ should not fall back (primary has it)"
    );
}

#[test]
fn fallback_chain_unresolved_character() {
    let ibm_plex = fonts::load("IBM Plex Mono");
    let emoji = fonts::load_emoji();
    let dejavu = fonts::load_last_resort();
    let px = 16.0;

    let ch = '\u{1D518}';

    assert!(
        !ibm_plex.has_glyph(ch),
        "precondition: primary must lack this glyph"
    );
    assert!(
        !emoji.has_glyph(ch),
        "precondition: emoji must lack this glyph"
    );
    assert!(
        !dejavu.has_glyph(ch),
        "precondition: dejavu must lack this glyph"
    );

    let mut report = FallbackReport::new();
    let (m, _) = rasterize_with_fallback(&ibm_plex, &emoji, &dejavu, ch, px, &mut report);
    assert_eq!(
        m.width, 0,
        "all three fonts lack this glyph, so output must be zero-width"
    );
    assert!(
        report.unresolved.contains(&ch),
        "character absent from all three must land in unresolved"
    );
    assert!(
        !report.fallen_back.contains_key(&ch),
        "unresolved character must not appear in fallen_back"
    );
}

#[test]
fn fallback_report_excludes_braille() {
    // Braille characters are handled procedurally and should never appear
    // in the fallback report.
    let ibm_plex = fonts::load("IBM Plex Mono");
    let emoji = fonts::load_emoji();
    let dejavu = fonts::load_last_resort();
    let px = 16.0;

    let mut report = FallbackReport::new();
    // Braille patterns are procedural, but if they went through the font path
    // they should not be recorded (the report filters them out).
    let _ = rasterize_with_fallback(&ibm_plex, &emoji, &dejavu, '⠁', px, &mut report);
    assert!(
        !report.fallen_back.contains_key(&'⠁'),
        "braille should not be in fallen_back"
    );
    assert!(
        !report.unresolved.contains(&'⠁'),
        "braille should not be in unresolved"
    );
}

#[test]
fn fallback_report_format_names_actual_primary_font() {
    let mut report = FallbackReport::with_primary_name("IBM Plex Mono");
    report.record_fallback('✗', "DejaVu Sans Mono");
    report.record_fallback('▸', "DejaVu Sans Mono");
    let lines = report.format("demo");
    assert_eq!(lines.len(), 1);
    assert!(
        lines[0].contains("not in IBM Plex Mono"),
        "format must name the actual primary font, got: {}",
        lines[0]
    );
    assert!(
        !lines[0].contains("primary font,"),
        "format must not contain the literal 'primary font', got: {}",
        lines[0]
    );
}

// ── seekable text frames (the vector/poster path) ──────────────

/// A single full-canvas terminal score at the given fps, for the text-frame
/// tests below.
fn text_score(fps: u32) -> Score {
    toml::from_str(&format!(
        r#"
[demo]
name = "t"
[layout]
width = 100
height = 100
fps = {fps}
  [[layout.panes]]
  id = "c"
  type = "terminal"
  x = 0
  y = 0
  width = 100
  height = 100
"#
    ))
    .unwrap()
}

fn text_rec(events: Vec<(f64, String)>) -> Recording {
    Recording {
        cols: 8,
        rows: 2,
        title: "t".into(),
        events,
        captions: vec![],
        focuses: vec![],
        duration: 1.0,
    }
}

#[test]
fn seeking_forward_renders_the_same_frame_as_playing_through() {
    let rec = text_rec(vec![
        (0.0, "one".into()),
        (0.2, " two".into()),
        (0.5, "\r\nnext".into()),
    ]);
    let score = text_score(10);

    // A: jump straight to frame 3, then render it.
    let mut seeked = FrameSource::new(&rec, &score).unwrap();
    seeked.seek_frame(3);
    let sought = seeked.next_frame().unwrap();

    // B: play the first four frames and keep the last.
    let mut played = FrameSource::new(&rec, &score).unwrap();
    let mut played_rgba = Vec::new();
    for _ in 0..4 {
        played_rgba = played.next_frame().unwrap();
    }

    assert_eq!(sought, played_rgba, "seeking must replay the same frame");
}

#[test]
fn next_text_frame_walks_the_same_states_as_seek() {
    let rec = text_rec(vec![
        (0.0, "one".into()),
        (0.2, " two".into()),
        (0.5, "\r\nnext".into()),
    ]);
    let score = text_score(10);

    let mut walked = FrameSource::new(&rec, &score).unwrap();
    let n = walked.n_frames();
    let mut states = Vec::new();
    // Bounded by the known frame count: the walk ends on its own whatever the
    // per-frame result is.
    for _ in 0..n {
        let Some(tf) = walked.next_text_frame() else {
            break;
        };
        states.push(tf.cells.clone());
    }
    assert_eq!(states.len(), n, "the walk must cover every frame");

    let mut seeker = FrameSource::new(&rec, &score).unwrap();
    for (i, cells) in states.iter().enumerate() {
        seeker.seek_frame(i);
        assert_eq!(&seeker.text_frame().cells, cells, "frame {i} drifted");
    }
}

#[test]
fn text_frame_exposes_colors_and_bold_per_cell() {
    let rec = text_rec(vec![(0.0, "\x1b[1mH\x1b[0m\x1b[31mi".into())]);
    let score = text_score(10);
    let mut source = FrameSource::new(&rec, &score).unwrap();
    source.seek_frame(0);
    let tf = source.text_frame();

    let want = crate::export::geometry::grid_for(
        &score.layout.panes[0],
        &score.layout,
        &crate::fonts::load_bytes_for(&score.layout.panes[0], &score.layout)
            .expect("test score font loads"),
    );
    assert_eq!(tf.cols, want.cols, "text frames use the pane grid");
    assert_eq!(tf.cells.len(), want.cols * want.rows);
    assert_eq!(
        tf.cells[0],
        TextCell {
            ch: 'H',
            fg: DEFAULT_FG,
            bg: tf.default_bg,
            bold: true,
        }
    );
    assert_eq!(
        tf.cells[1],
        TextCell {
            ch: 'i',
            fg: ANSI16[1],
            bg: tf.default_bg,
            bold: false,
        }
    );
    // Untouched cells are blanks in the default colours.
    assert_eq!(
        tf.cells[2],
        TextCell {
            ch: ' ',
            fg: DEFAULT_FG,
            bg: tf.default_bg,
            bold: false,
        }
    );
}

#[test]
fn text_frame_resolves_colors_like_the_raster() {
    let rec = text_rec(vec![(0.0, "\x1b[48;5;196m\x1b[38;5;21mZ".into())]);
    let score = text_score(10);
    let mut source = FrameSource::new(&rec, &score).unwrap();
    source.seek_frame(0);
    let tf = source.text_frame();
    let z = tf.cells[0];

    assert_eq!(z.ch, 'Z');
    assert_eq!(z.bg, resolve(Color::Idx(196), tf.default_bg));
    assert_eq!(z.fg, resolve(Color::Idx(21), DEFAULT_FG));
    assert_eq!(z.bg, xterm256(196), "the vector path must not drift");
}

// ── exact-coverage tests (mutant killers) ─────────────────────────────────
//
// Every test below asserts the *whole* coverage buffer or RGBA frame computed
// from the original arithmetic, so an operator swap anywhere in the covered
// code changes the output and fails the assertion.

/// A `w`×`h` coverage buffer with exactly the pixels listed in `inked` at 255.
fn exact_cov(w: usize, h: usize, inked: &[usize]) -> Vec<u8> {
    let mut v = vec![0u8; w * h];
    for &i in inked {
        v[i] = 255;
    }
    v
}

#[test]
fn braille_single_dots_ink_exact_pixels_8x8() {
    // At 8×8 each sub-cell is 4×2 and r = max(1, min(4, 2) * 0.42) = 1.0, so a
    // dot centred at (cx, cy) inks exactly the 2×2 pixel box
    // x ∈ [cx-1, cx+1), y ∈ [cy-1, cy+1) — every candidate pixel satisfies
    // dx² + dy² = 0.25 + 0.25 ≤ 1. Sub-cell centres: col 0 → cx = 2, col 1 →
    // cx = 6; row r → cy = 1 + 2r. Every one of the eight dot positions must
    // land in its own sub-cell and nowhere else.
    let dots: [(char, [usize; 4]); 8] = [
        ('\u{2801}', [1, 2, 9, 10]),    // (col 0, row 0)
        ('\u{2802}', [17, 18, 25, 26]), // (0, 1)
        ('\u{2804}', [33, 34, 41, 42]), // (0, 2)
        ('\u{2840}', [49, 50, 57, 58]), // (0, 3)
        ('\u{2808}', [5, 6, 13, 14]),   // (1, 0)
        ('\u{2810}', [21, 22, 29, 30]), // (1, 1)
        ('\u{2820}', [37, 38, 45, 46]), // (1, 2)
        ('\u{2880}', [53, 54, 61, 62]), // (1, 3)
    ];
    for (ch, idx) in dots {
        assert_eq!(
            braille_cell(ch, 8, 8).unwrap(),
            exact_cov(8, 8, &idx),
            "dot pattern {ch} must ink exactly its four sub-cell pixels"
        );
    }
}

#[test]
fn braille_disc_geometry_half_int_centres_10x4() {
    // w=10, h=4 → sub_w = 5, sub_h = 1, r = max(1, 1 * 0.42) = 1.0, and dot
    // (0,0) is centred at (2.5, 0.5) — a half-integer centre, so the candidate
    // box x ∈ {1,2,3} (dx = -1, 0, 1), y ∈ {0,1} (dy = 0, 1) contains pixels
    // at distance √2 > 1 that the *squared* radius test must reject:
    // inked = {(1,0), (2,0), (3,0), (2,1)} → indices 1, 2, 3, 12.
    assert_eq!(
        braille_cell('\u{2801}', 10, 4).unwrap(),
        exact_cov(10, 4, &[1, 2, 3, 12])
    );
    // The blank pattern stays blank at this geometry too.
    assert_eq!(braille_cell('\u{2800}', 10, 4).unwrap(), vec![0u8; 40]);
}

#[test]
fn block_cell_upper_half_exact_boundary() {
    // ▀ upper half: y < h/2 — at h = 4 exactly rows 0-1; row h/2 must stay empty.
    let mut want = vec![0u8; 16];
    for y in 0..2 {
        for x in 0..4 {
            want[y * 4 + x] = 255;
        }
    }
    assert_eq!(block_cell('\u{2580}', 4, 4).unwrap(), want);
}

#[test]
fn block_cell_lower_half_exact_at_odd_height() {
    // ▄ lower half: y >= h/2. At odd h = 5 that is rows 2,3,4 — one row more
    // than the lower-eighths fallback (fill = 5*4/8 = 2 → y >= 3) would give.
    let mut want = vec![0u8; 20];
    for y in 2..5 {
        for x in 0..4 {
            want[y * 4 + x] = 255;
        }
    }
    assert_eq!(block_cell('\u{2584}', 4, 5).unwrap(), want);
}

#[test]
fn block_cell_upper_one_eighth_exact() {
    // ▔ upper one-eighth: y < h/8 — at h = 8 exactly row 0, not rows 0-1.
    let mut want = vec![0u8; 64];
    want[..8].fill(255);
    assert_eq!(block_cell('\u{2594}', 8, 8).unwrap(), want);
}

#[test]
fn block_cell_right_one_eighth_exact() {
    // ▕ right one-eighth: x >= w - w/8 — at w = 16 exactly cols 14-15.
    let mut want = vec![0u8; 16 * 8];
    for y in 0..8 {
        for x in 14..16 {
            want[y * 16 + x] = 255;
        }
    }
    assert_eq!(block_cell('\u{2595}', 16, 8).unwrap(), want);
}

#[test]
fn block_cell_lower_eighths_fill_exact_rows() {
    // ▂ (k=2): fill = 8*2/8 = 2 → rows 6-7. ▃ (k=3): fill = 8*3/8 = 3 →
    // rows 5-7. Any change to the fill arithmetic shifts these rows.
    let mut want2 = vec![0u8; 64];
    let mut want3 = vec![0u8; 64];
    for y in 6..8 {
        for x in 0..8 {
            want2[y * 8 + x] = 255;
        }
    }
    for y in 5..8 {
        for x in 0..8 {
            want3[y * 8 + x] = 255;
        }
    }
    assert_eq!(block_cell('\u{2582}', 8, 8).unwrap(), want2);
    assert_eq!(block_cell('\u{2583}', 8, 8).unwrap(), want3);
}

#[test]
fn block_cell_left_one_eighth_exact() {
    // ▏ left one-eighth: fill = 8 * (0x2590 - 0x258F) / 8 = 1 → exactly col 0.
    let mut want = vec![0u8; 64];
    for y in 0..8 {
        want[y * 8] = 255;
    }
    assert_eq!(block_cell('\u{258F}', 8, 8).unwrap(), want);
}

#[test]
fn block_cell_quadrants_exact_regions() {
    // ▘ (top-left): ink where x < w/2 && y < h/2 → rows 0-1, cols 0-1.
    // ▗ (bottom-right): ink where x >= w/2 && y >= h/2 → rows 2-3, cols 2-3.
    let mut want_tl = vec![0u8; 16];
    let mut want_br = vec![0u8; 16];
    for y in 0..2 {
        for x in 0..2 {
            want_tl[y * 4 + x] = 255;
        }
    }
    for y in 2..4 {
        for x in 2..4 {
            want_br[y * 4 + x] = 255;
        }
    }
    assert_eq!(block_cell('\u{2598}', 4, 4).unwrap(), want_tl);
    assert_eq!(block_cell('\u{2597}', 4, 4).unwrap(), want_br);
}

#[test]
fn box_cell_vertical_bar_exact() {
    // │ at 12×14: cx = 6, cy = 7, vt = 12/6 = 2, ht = 14/10 = 1,
    // xl = 4, xr = 9, yt = 6, yb = 9. Up fills rows 0-8, down rows 6-13,
    // both in cols 4..9 → the full-height stripe cols 4-8.
    let mut want = vec![0u8; 12 * 14];
    for y in 0..14 {
        for x in 4..9 {
            want[y * 12 + x] = 255;
        }
    }
    assert_eq!(box_cell('\u{2502}', 12, 14).unwrap(), want);
}

#[test]
fn box_cell_horizontal_bar_exact() {
    // ─ at 12×14: left fills rows yt..yb = 6..9 over cols 0..xr = 0..9, right
    // fills the same rows over cols xl..w = 4..12 → rows 6-8, full width.
    let mut want = vec![0u8; 12 * 14];
    for y in 6..9 {
        for x in 0..12 {
            want[y * 12 + x] = 255;
        }
    }
    assert_eq!(box_cell('\u{2500}', 12, 14).unwrap(), want);
}

/// Shared frame for the two render_cells pixel-exact tests: a 2×2 grid of
/// cells painted onto a black canvas.
fn paint_grid(
    cell: char,
    sgr_prefix: &str,
    cell_w: usize,
    cell_h: usize,
    ascent: f32,
    glyphs: &mut HashMap<char, (fontdue::Metrics, Vec<u8>)>,
) -> Vec<u8> {
    let mut parser = vt100::Parser::new(2, 2, 0);
    parser.process(format!("{sgr_prefix}\x1b[2;2H{cell}").as_bytes());
    let font = fonts::load(fonts::DEFAULT_FONT);
    let emoji = fonts::load_emoji();
    let last_resort = fonts::load_last_resort();
    let fset = FontSet {
        primary: &font,
        emoji: &emoji,
        last_resort: &last_resort,
        px: 16.0,
    };
    let grid = GridLayout {
        cols: 2,
        rows: 2,
        cell_w,
        cell_h,
        ascent,
        default_bg: [0, 0, 0],
    };
    let mut report = FallbackReport::new();
    render_cells(&parser, glyphs, &fset, &grid, &mut report)
}

/// An all-black `w`×`h` RGBA frame whose pixels listed in `lit` carry the
/// given luminance (RGB = luminance on all three channels, alpha 255).
fn black_frame_with(w: usize, h: usize, lit: &[(usize, usize, u8)]) -> Vec<u8> {
    let mut want = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let p = (y * w + x) * 4;
            want[p + 3] = 255;
        }
    }
    for &(y, x, lum) in lit {
        let p = (y * w + x) * 4;
        want[p] = lum;
        want[p + 1] = lum;
        want[p + 2] = lum;
    }
    want
}

#[test]
fn render_cells_fills_bg_and_paints_block_exactly() {
    // 2×2 grid of 4×4 cells on a black canvas; cell (1,1) holds ▘ (top-left
    // quadrant) in the default fg. Its top-left 2×2 must come out exactly in
    // DEFAULT_FG over the black background — this observes both the background
    // fill (cell origin/stride arithmetic) and the solid-cell painter
    // (coverage indexing, alpha test, pixel offset).
    let fg = DEFAULT_FG;
    let lum = (fg[0] as u32 + fg[1] as u32 + fg[2] as u32) / 3;
    assert_eq!(fg, [200, 200, 200], "premise: DEFAULT_FG is uniform grey");
    let mut glyphs: HashMap<char, (fontdue::Metrics, Vec<u8>)> = HashMap::new();
    let img = paint_grid('\u{2598}', "", 4, 4, 3.0, &mut glyphs);

    // Rows 4-5, cols 4-5 of the canvas = the top-left quadrant of cell (1,1).
    let mut lit = Vec::new();
    for y in 4..6 {
        for x in 4..6 {
            lit.push((y, x, lum as u8));
        }
    }
    assert_eq!(img, black_frame_with(8, 8, &lit));
    // The fg really is the lit luminance (a=255 blends src through exactly).
    assert_eq!(fg, [lum as u8, lum as u8, lum as u8]);
}

#[test]
fn render_cells_places_cached_glyph_exactly() {
    // 2×2 grid, cells 6×4, ascent 2.0, fg forced to white via SGR 38;5;15.
    // Cell (1,1) holds 'A' served from a hand-made 2×2 cache entry with
    // ymin = -1, so paint_glyph_cell computes
    //   ox   = 6 + (6 - 2) / 2 = 8
    //   top  = 4 + round(2.0) - (2 + (-1)) = 5
    // and GlyphBlit lands coverage [255, 100, 50, 0] on (5,8), (5,9), (6,8),
    // (6,9). White over black blends a through exactly, so pixel = coverage.
    let cov = vec![255u8, 100, 50, 0];
    let m = fontdue::Metrics {
        xmin: 0,
        ymin: -1,
        width: 2,
        height: 2,
        advance_width: 2.0,
        advance_height: 0.0,
        bounds: fontdue::OutlineBounds {
            xmin: 0.0,
            ymin: -1.0,
            width: 2.0,
            height: 2.0,
        },
    };
    let mut glyphs: HashMap<char, (fontdue::Metrics, Vec<u8>)> = HashMap::new();
    glyphs.insert('A', (m, cov));

    let img = paint_grid('A', "\x1b[38;5;15m", 6, 4, 2.0, &mut glyphs);

    let want = black_frame_with(12, 8, &[(5, 8, 255), (5, 9, 100), (6, 8, 50)]);
    assert_eq!(img, want);
}

#[test]
fn blend_pixel_exact_channel_arithmetic() {
    use super::cells::blend_pixel;
    // dst = (10,20,30), fg = (200,100,50), a = 100:
    //   k=0: (200*100 + 10*155) / 255 = 21550/255 = 84
    //   k=1: (100*100 + 20*155) / 255 = 13100/255 = 51
    //   k=2: ( 50*100 + 30*155) / 255 =  9650/255 = 37
    let mut img = [10u8, 20, 30, 255, 40, 50, 60, 255];
    blend_pixel(&mut img, 0, [200, 100, 50], 100);
    assert_eq!(img, [84, 51, 37, 255, 40, 50, 60, 255]);
    // a = 0 leaves dst untouched; the alpha byte is never written.
    blend_pixel(&mut img, 4, [1, 2, 3], 0);
    assert_eq!(img, [84, 51, 37, 255, 40, 50, 60, 255]);
    // a = 255 passes fg through exactly.
    blend_pixel(&mut img, 4, [7, 8, 9], 255);
    assert_eq!(img, [84, 51, 37, 255, 7, 8, 9, 255]);
}

#[test]
fn resolve_index_16_is_the_xterm256_boundary() {
    // Idx(15) is the last ANSI palette entry; Idx(16) must fall through to
    // xterm256 (which is [0,0,0]) — never index ANSI16[16].
    assert_eq!(resolve(Color::Idx(15), DEFAULT_FG), ANSI16[15]);
    assert_eq!(resolve(Color::Idx(15), DEFAULT_FG), [255, 255, 255]);
    assert_eq!(resolve(Color::Idx(16), DEFAULT_FG), xterm256(16));
    assert_eq!(resolve(Color::Idx(16), DEFAULT_FG), [0, 0, 0]);
}

#[test]
fn glyph_blit_writes_exact_coverage_pixels() {
    let (w, h) = (8usize, 8usize);
    let mut img = vec![0u8; w * h * 4];
    let m = fontdue::Metrics {
        xmin: 0,
        ymin: 0,
        width: 3,
        height: 3,
        advance_width: 3.0,
        advance_height: 0.0,
        bounds: fontdue::OutlineBounds {
            xmin: 0.0,
            ymin: 0.0,
            width: 3.0,
            height: 3.0,
        },
    };
    // Non-uniform coverage; drawn from ox = 0 so column 0 is exercised.
    // White on a zeroed buffer blends a through exactly (255*a/255 = a).
    let cov = vec![255u8, 10, 20, 30, 0, 50, 60, 70, 80];
    GlyphBlit {
        m: &m,
        cov: &cov,
        ox: 0,
        top: 0,
        fg: [255, 255, 255],
    }
    .draw(&mut img, w, h);

    let mut want = vec![0u8; w * h * 4];
    for gy in 0..3 {
        for gx in 0..3 {
            let a = cov[gy * 3 + gx];
            let p = (gy * w + gx) * 4;
            want[p] = a;
            want[p + 1] = a;
            want[p + 2] = a;
        }
    }
    assert_eq!(img, want);
}

#[test]
fn glyph_blit_clips_bottom_and_right_exactly() {
    let (w, h) = (8usize, 8usize);
    let mut img = vec![0u8; w * h * 4];
    let m = fontdue::Metrics {
        xmin: 0,
        ymin: 0,
        width: 4,
        height: 4,
        advance_width: 4.0,
        advance_height: 0.0,
        bounds: fontdue::OutlineBounds {
            xmin: 0.0,
            ymin: 0.0,
            width: 4.0,
            height: 4.0,
        },
    };
    // Placed at (6,6): glyph rows 8-9 are below the canvas and columns 8-9
    // are past the right edge — both must be skipped, not wrapped or written.
    let cov: Vec<u8> = (1..=16).collect();
    GlyphBlit {
        m: &m,
        cov: &cov,
        ox: 6,
        top: 6,
        fg: [255, 255, 255],
    }
    .draw(&mut img, w, h);

    // Only the visible 2×2 corner: (6,6)=1, (6,7)=2, (7,6)=5, (7,7)=6.
    // GlyphBlit never writes the alpha byte, so it stays 0 in this raw buffer.
    let mut want = vec![0u8; w * h * 4];
    for (y, x, a) in [(6, 6, 1u8), (6, 7, 2), (7, 6, 5), (7, 7, 6)] {
        let p = (y * w + x) * 4;
        want[p] = a;
        want[p + 1] = a;
        want[p + 2] = a;
    }
    assert_eq!(img, want);
}

/// Braille-block codepoints are rendered natively, never recorded as
/// fallbacks: the boundary pair on each side pins `<`/`<=` and `>`/`>=`.
#[test]
fn fallback_report_skips_exactly_the_braille_block() {
    let mut report = FallbackReport::new();
    assert!(report.is_empty());
    report.record_fallback('\u{27FF}', "emoji");
    report.record_fallback('\u{2900}', "emoji");
    assert!(!report.is_empty(), "outside the block must record");
    let mut bounds = FallbackReport::new();
    bounds.record_fallback('\u{2800}', "emoji");
    bounds.record_fallback('\u{28FF}', "emoji");
    bounds.record_unresolved('\u{2800}');
    bounds.record_unresolved('\u{28FF}');
    assert!(
        bounds.is_empty(),
        "braille boundaries must never record, got {:?}",
        bounds.format("t")
    );
}

/// take_fallback_report moves the recorded entries out and leaves an empty
/// report behind (`Default::default()` instead would drop them silently).
#[test]
fn take_fallback_report_moves_entries_out() {
    let rec = Recording {
        cols: 16,
        rows: 2,
        title: "t".into(),
        events: vec![(0.0, "a\u{1F600}b".into())],
        captions: vec![],
        focuses: vec![],
        duration: 0.1,
    };
    let score: Score = toml::from_str(
        r#"
[demo]
name = "t"
[layout]
width = 160
height = 40
fps = 10
  [[layout.panes]]
  id = "c"
  type = "terminal"
  x = 0
  y = 0
  width = 160
  height = 40
"#,
    )
    .unwrap();
    let mut source = FrameSource::new(&rec, &score).unwrap();
    let _ = source.next_frame();
    let report = source.take_fallback_report();
    assert!(!report.is_empty(), "the \u{e9} fallback must be reported");
    assert!(
        source.take_fallback_report().is_empty(),
        "second take is empty"
    );
}

/// Frame times are `frame * dt`, not sums or quotients: at 10 fps the first
/// frames read exactly 0.0, 0.1, 0.2.
#[test]
fn advance_steps_frame_times_by_dt() {
    let rec = Recording {
        cols: 16,
        rows: 2,
        title: "t".into(),
        events: vec![],
        captions: vec![],
        focuses: vec![],
        duration: 1.0,
    };
    let score: Score = toml::from_str(
        r#"
[demo]
name = "t"
[layout]
width = 160
height = 40
fps = 10
  [[layout.panes]]
  id = "c"
  type = "terminal"
  x = 0
  y = 0
  width = 160
  height = 40
"#,
    )
    .unwrap();
    let mut source = FrameSource::new(&rec, &score).unwrap();
    assert_eq!(source.advance(), Some(0.0));
    let second = source.advance().unwrap();
    assert!(
        (second - 0.1).abs() < 1e-9,
        "second frame must be 0.1, got {second}"
    );
    let third = source.advance().unwrap();
    assert!(
        (third - 0.2).abs() < 1e-9,
        "third frame must be 0.2, got {third}"
    );
}

/// The empty-glyph predicate: either dimension zero skips (`||`, not
/// `&&`), both nonzero paints.
#[test]
fn is_empty_glyph_skips_any_zero_dimension() {
    use super::cells::is_empty_glyph;
    let glyph = |w: usize, h: usize| fontdue::Metrics {
        xmin: 0,
        ymin: 0,
        width: w,
        height: h,
        advance_width: 0.0,
        advance_height: 0.0,
        bounds: fontdue::OutlineBounds {
            xmin: 0.0,
            ymin: 0.0,
            width: w as f32,
            height: h as f32,
        },
    };
    assert!(is_empty_glyph(&glyph(0, 0)));
    assert!(is_empty_glyph(&glyph(0, 5)));
    assert!(is_empty_glyph(&glyph(5, 0)));
    assert!(!is_empty_glyph(&glyph(5, 5)));
    assert!(!is_empty_glyph(&glyph(1, 1)));
}

/// Indices below 16 resolve to the ANSI16 palette through xterm256.
#[test]
fn low_indices_resolve_through_the_ansi_palette() {
    for i in 0..16u8 {
        assert_eq!(resolve(Color::Idx(i), DEFAULT_FG), ANSI16[i as usize]);
    }
    assert_eq!(resolve(Color::Idx(16), DEFAULT_FG), xterm256(16));
}

/// Render one cell of `ch` on a 1x1 grid with the given background, for
/// background-channel and zero-metric tests.
fn paint_one_cell(
    ch: char,
    bg: [u8; 3],
    glyphs: &mut HashMap<char, (fontdue::Metrics, Vec<u8>)>,
) -> Vec<u8> {
    let mut parser = vt100::Parser::new(1, 1, 0);
    parser.process(ch.to_string().as_bytes());
    let font = fonts::load(fonts::DEFAULT_FONT);
    let emoji = fonts::load_emoji();
    let last_resort = fonts::load_last_resort();
    let fset = FontSet {
        primary: &font,
        emoji: &emoji,
        last_resort: &last_resort,
        px: 16.0,
    };
    let grid = GridLayout {
        cols: 1,
        rows: 1,
        cell_w: 6,
        cell_h: 6,
        ascent: 2.0,
        default_bg: bg,
    };
    let mut report = FallbackReport::new();
    render_cells(&parser, glyphs, &fset, &grid, &mut report)
}

/// A non-black background paints all three channels exactly: `bg[1]`/`bg[2]`
/// mutants (wrong channel or zero) die on the exact pixel.
#[test]
fn render_cells_paints_non_black_background_exactly() {
    let mut glyphs = HashMap::new();
    let img = paint_one_cell(' ', [10, 20, 30], &mut glyphs);
    assert_eq!(img.len(), 6 * 6 * 4);
    // Blank cell: every pixel is exactly the background, alpha 255.
    for y in 0..6 {
        for x in 0..6 {
            let p = (y * 6 + x) * 4;
            assert_eq!(
                [img[p], img[p + 1], img[p + 2], img[p + 3]],
                [10, 20, 30, 255]
            );
        }
    }
}

/// Zero-metric glyphs are skipped, never drawn: `||`->`&&` would draw the
/// zero-width one and index its empty coverage out of bounds.
#[test]
fn render_cells_skips_zero_metric_glyphs() {
    let mut glyphs = HashMap::new();
    // Zero width, nonzero height: must be skipped, cell stays background.
    glyphs.insert(
        'A',
        (
            fontdue::Metrics {
                xmin: 0,
                ymin: 0,
                width: 0,
                height: 5,
                advance_width: 0.0,
                advance_height: 0.0,
                bounds: fontdue::OutlineBounds {
                    xmin: 0.0,
                    ymin: 0.0,
                    width: 0.0,
                    height: 5.0,
                },
            },
            Vec::new(),
        ),
    );
    let img = paint_one_cell('A', [7, 8, 9], &mut glyphs);
    for y in 0..6 {
        for x in 0..6 {
            let p = (y * 6 + x) * 4;
            assert_eq!([img[p], img[p + 1], img[p + 2], img[p + 3]], [7, 8, 9, 255]);
        }
    }
    // Zero height, nonzero width: same treatment.
    let mut glyphs2 = HashMap::new();
    glyphs2.insert(
        'B',
        (
            fontdue::Metrics {
                xmin: 0,
                ymin: 0,
                width: 5,
                height: 0,
                advance_width: 0.0,
                advance_height: 0.0,
                bounds: fontdue::OutlineBounds {
                    xmin: 0.0,
                    ymin: 0.0,
                    width: 5.0,
                    height: 0.0,
                },
            },
            Vec::new(),
        ),
    );
    let img2 = paint_one_cell('B', [7, 8, 9], &mut glyphs2);
    for y in 0..6 {
        for x in 0..6 {
            let p = (y * 6 + x) * 4;
            assert_eq!(
                [img2[p], img2[p + 1], img2[p + 2], img2[p + 3]],
                [7, 8, 9, 255]
            );
        }
    }
}

/// The caption canvas is the whole frame: every `*`→`+`/`/` swap changes at
/// least one dimension here.
#[test]
fn caption_canvas_covers_the_whole_frame() {
    assert_eq!(caption_canvas(80, 10, 24, 19), (800, 456));
    assert_eq!(caption_canvas(8, 10, 2, 19), (80, 38));
    assert_eq!(caption_canvas(1, 1, 1, 1), (1, 1));
}

/// Render one parser state with `glyphs` (created by the caller, so synthetic
/// entries survive across frames) at 16px.
fn render_with_glyphs(
    parser: &vt100::Parser,
    glyphs: &mut HashMap<char, (fontdue::Metrics, Vec<u8>)>,
    cols: usize,
    rows: usize,
    cell_w: usize,
    cell_h: usize,
    ascent: f32,
) -> Vec<u8> {
    let font = fonts::load(fonts::DEFAULT_FONT);
    let emoji = fonts::load_emoji();
    let last_resort = fonts::load_last_resort();
    let fset = FontSet {
        primary: &font,
        emoji: &emoji,
        last_resort: &last_resort,
        px: 16.0,
    };
    let grid = GridLayout {
        cols,
        rows,
        cell_w,
        cell_h,
        ascent,
        default_bg: [0, 0, 0],
    };
    let mut report = FallbackReport::new();
    render_cells(parser, glyphs, &fset, &grid, &mut report)
}

/// A descender spilling into the row below survives that row's background —
/// even when the background changes in a later frame. A hand-made glyph with
/// a 3px tail crosses the row edge on purpose, so the two passes are what is
/// observed, not any one font's metrics. Row-major filling buries the spill.
#[test]
fn neighbour_bg_survives_bg_change() {
    let m = fontdue::Metrics {
        xmin: 0,
        ymin: -3,
        width: 2,
        height: 4,
        advance_width: 2.0,
        advance_height: 0.0,
        bounds: fontdue::OutlineBounds {
            xmin: 0.0,
            ymin: -3.0,
            width: 2.0,
            height: 4.0,
        },
    };
    let cov = vec![10u8, 10, 200, 200, 255, 255, 255, 200];
    let mut glyphs = HashMap::new();
    glyphs.insert('p', (m, cov));
    // Top is 0 + 4 - (4 - 3) = 3, so the last glyph row lands on py = 6: the
    // first pixel row of the red cell below. Width 2 centres at ox = 2.
    let mut parser = vt100::Parser::new(2, 1, 0);
    parser.process(b"\x1b[38;5;15m\x1b[1;1Hp\x1b[2;1H\x1b[41m ");
    let first = render_with_glyphs(&parser, &mut glyphs, 1, 2, 6, 6, 4.0);
    let tail = (6 * 6 + 2) * 4;
    assert_eq!(
        [
            first[tail],
            first[tail + 1],
            first[tail + 2],
            first[tail + 3]
        ],
        [255, 255, 255, 255],
        "tail must blend white over the red row below"
    );
    // The row below changes (red to blue) while the character stays.
    parser.process(b"\x1b[2;1H\x1b[44m ");
    let second = render_with_glyphs(&parser, &mut glyphs, 1, 2, 6, 6, 4.0);
    assert_eq!(
        [
            second[tail],
            second[tail + 1],
            second[tail + 2],
            second[tail + 3]
        ],
        [255, 255, 255, 255],
        "tail must survive the background change below"
    );
    let bg = (7 * 6) * 4;
    assert_eq!(
        [second[bg], second[bg + 1], second[bg + 2]],
        [0, 0, 238],
        "the row below really changed to blue"
    );
}

/// Geometry is frozen: the same pane still yields the same grid, and the plan
/// still spans the layout canvas. The fix moves the baseline, never the rows,
/// columns, cells, or canvas.
#[test]
fn grid_frozen_for_all_fonts() {
    let score: crate::model::Score = toml::from_str(
        "[demo]\nname = \"t\"\n[layout]\nwidth = 960\nheight = 1080\nfont_size = 16\n\
         line_height = 1.0\n[[layout.panes]]\nid = \"c\"\ntype = \"terminal\"\n\
         x = 0\ny = 0\nwidth = 960\nheight = 1080\n",
    )
    .unwrap();
    let rec = Recording {
        cols: 16,
        rows: 2,
        title: "t".into(),
        events: vec![],
        captions: vec![],
        focuses: vec![],
        duration: 0.1,
    };
    let planned = plan(&rec, &score);
    assert_eq!((planned.width, planned.height), (960, 1080));
    for &name in fonts::FONT_KEYS {
        let bytes = fonts::bytes(name);
        let grid = crate::export::geometry::grid_for(&score.layout.panes[0], &score.layout, bytes);
        let (cell_w_f, _) = crate::export::geometry::cell_metrics(bytes, 16.0, 1.0);
        assert_eq!(grid.cell_h, 16, "{name}: cell height moved");
        assert_eq!(grid.cell_w, cell_w_f.floor().max(1.0) as usize);
        assert_eq!(grid.cols, (960.0 / cell_w_f).floor() as usize);
        assert_eq!(grid.rows, 67, "{name}: row count moved");
    }
}

/// Box joints stay continuous across row and column edges: no background gap
/// where two cells meet. Procedural fills cover the full cell, so the
/// two-pass render cannot open a seam.
#[test]
fn box_joints_have_no_gap() {
    // Vertical: │ over ┼ in one 6-wide column of 8-tall cells.
    let mut parser = vt100::Parser::new(2, 1, 0);
    parser.process("\x1b[1;1H│\x1b[2;1H┼".as_bytes());
    let mut glyphs = HashMap::new();
    let img = render_with_glyphs(&parser, &mut glyphs, 1, 2, 6, 8, 4.0);
    for y in 0..16 {
        let p = (y * 6 + 3) * 4;
        assert_eq!(
            [img[p], img[p + 1], img[p + 2], img[p + 3]],
            [200, 200, 200, 255],
            "vertical joint gaps at y={y}"
        );
    }
    // Horizontal: ─ beside ┼ in one 8-tall row of 6-wide cells.
    let mut across = vt100::Parser::new(1, 2, 0);
    across.process("\x1b[1;1H─\x1b[1;2H┼".as_bytes());
    let mut glyphs = HashMap::new();
    let img = render_with_glyphs(&across, &mut glyphs, 2, 1, 6, 8, 4.0);
    for x in 0..12 {
        let p = (4 * 12 + x) * 4;
        assert_eq!(
            [img[p], img[p + 1], img[p + 2], img[p + 3]],
            [200, 200, 200, 255],
            "horizontal joint gaps at x={x}"
        );
    }
}

/// A removed character leaves no trace: after 'p' is overwritten by a blank,
/// its old tail zone is pure background. Each frame renders into a fresh
/// buffer, so nothing carries over.
#[test]
fn no_ghost_after_erase() {
    let score: crate::model::Score = toml::from_str(
        "[demo]\nname = \"t\"\n[layout]\nwidth = 200\nheight = 16\nfps = 10\n\
         font_size = 16\nline_height = 1.0\n[[layout.panes]]\nid = \"c\"\n\
         type = \"terminal\"\nx = 0\ny = 0\nwidth = 200\nheight = 16\n",
    )
    .unwrap();
    let rec = Recording {
        cols: 16,
        rows: 2,
        title: "t".into(),
        events: vec![(0.0, "p".into()), (1.0, "\x1b[1;1H ".into())],
        captions: vec![],
        focuses: vec![],
        duration: 2.0,
    };
    let mut source = FrameSource::new(&rec, &score).unwrap();
    let first = source.next_frame().unwrap();
    let (fw, _) = source.dims();
    let font = fonts::load(fonts::DEFAULT_FONT);
    let base = fitted_ascent(&font, 16.0, 16.0).round() as usize;
    assert!(
        first
            .as_chunks::<4>()
            .0
            .iter()
            .enumerate()
            .any(|(i, px)| { i / fw > base && [px[0], px[1], px[2]] != [11, 15, 20] }),
        "sanity: the p tail must show below the baseline in frame 0"
    );
    for _ in 0..9 {
        source.next_frame().unwrap();
    }
    let cleared = source.next_frame().unwrap();
    assert!(
        cleared
            .as_chunks::<4>()
            .0
            .iter()
            .all(|px| { [px[0], px[1], px[2], px[3]] == [11, 15, 20, 255] }),
        "erased tail left a trace"
    );
}
