use super::cells::clamp_glyph_top;
use super::*;

/// Render `rows` (one string per grid row, from column 0) with one terminal
/// pane at 16px and line height 1.0: the frame, its pixel dims, and the cell
/// size. Two 16px rows on a 1400-wide canvas fit the whole ASCII run.
fn render_text_rows(font_name: &str, rows: &[&str]) -> (Vec<u8>, usize, usize, usize, usize) {
    let mut out = String::new();
    for (i, text) in rows.iter().enumerate() {
        out.push_str(&format!("\x1b[{};1H{text}", i + 1));
    }
    let rec = Recording {
        cols: 16,
        rows: 2,
        title: "t".into(),
        events: vec![(0.0, out)],
        captions: vec![],
        focuses: vec![],
        duration: 0.1,
    };
    let score: crate::model::Score = toml::from_str(&format!(
        "[demo]\nname = \"t\"\n[layout]\nwidth = 1400\nheight = 32\n\
         fps = 10\nfont_family = \"{font_name}\"\nfont_size = 16\nline_height = 1.0\n\
         [[layout.panes]]\nid = \"c\"\ntype = \"terminal\"\n\
         x = 0\ny = 0\nwidth = 1400\nheight = 32\n"
    ))
    .unwrap();
    let mut source = FrameSource::new(&rec, &score).unwrap();
    let frame = source.next_frame().unwrap();
    let (fw, fh) = source.dims();
    let grid = crate::export::geometry::grid_for(
        &score.layout.panes[0],
        &score.layout,
        fonts::bytes(font_name),
    );
    assert_eq!((fw, fh), (grid.cols * grid.cell_w, grid.rows * grid.cell_h));
    (frame, fw, fh, grid.cell_w, grid.cell_h)
}

/// One glyph's coverage placed on a rendered canvas: everything the ink
/// checks below need in a single value.
struct Placed<'a> {
    img: &'a [u8],
    fw: usize,
    fh: usize,
    cov: &'a [u8],
    width: usize,
    height: usize,
    ox: i32,
    top: i32,
    bg: [u8; 3],
}

impl Placed<'_> {
    /// Canvas position of each well-covered sample that falls inside the
    /// canvas horizontally; transparent samples are dropped. Vertical misses
    /// stay in the list so the caller can fail on them: skipping them here
    /// would let a clipped glyph pass.
    fn positions(&self) -> Vec<(i32, i32)> {
        let mut out = Vec::with_capacity(self.cov.len());
        for gy in 0..self.height {
            for gx in 0..self.width {
                if self.cov[gy * self.width + gx] < 8 {
                    continue;
                }
                let (pxc, py) = (self.ox + gx as i32, self.top + gy as i32);
                if (0..self.fw as i32).contains(&pxc) {
                    out.push((pxc, py));
                }
            }
        }
        out
    }

    /// Every well-covered pixel must land inside the canvas and carry ink;
    /// returns how many sit below `baseline`. Above-baseline pixels may
    /// legally borrow the neighbouring row, so only the count below matters.
    fn assert_complete(&self, baseline: i32, what: &str) -> usize {
        let mut below = 0;
        for (pxc, py) in self.positions() {
            assert!(
                (0..self.fh as i32).contains(&py),
                "{what} escapes canvas at ({pxc},{py})"
            );
            let q = (py as usize * self.fw + pxc as usize) * 4;
            assert_ne!(
                [self.img[q], self.img[q + 1], self.img[q + 2]],
                self.bg,
                "{what} ink missing"
            );
            if py > baseline {
                below += 1;
            }
        }
        below
    }

    /// Well-covered pixels that land inside the canvas.
    fn visible(&self) -> usize {
        self.positions()
            .iter()
            .filter(|(_, py)| (0..self.fh as i32).contains(py))
            .count()
    }

    /// Covered pixels inside the canvas whose frame pixel differs from bg.
    fn rendered(&self) -> usize {
        self.positions()
            .iter()
            .filter(|(pxc, py)| {
                (0..self.fh as i32).contains(py) && {
                    let q = (*py as usize * self.fw + *pxc as usize) * 4;
                    [self.img[q], self.img[q + 1], self.img[q + 2]] != self.bg
                }
            })
            .count()
    }
}

/// Every printable-ASCII glyph draws complete at the default line height, in
/// the first and the last row, with every bundled font. The expected top is
/// clamped the same way production clamps it, so without the edge nudge the
/// first row's ascenders and the last row's tails miss their ink.
#[test]
fn ascii_edges_show_tails_at_default_line_height() {
    let row: String = (0x21u8..=0x7e).map(|c| c as char).collect();
    for &name in fonts::FONT_KEYS {
        let font = fonts::load(name);
        let (img, fw, fh, cell_w, cell_h) = render_text_rows(name, &[&row, &row]);
        assert!(fw / cell_w >= 94, "{name}: grid too narrow for 94 chars");
        let base = fitted_ascent(&font, 16.0, cell_h as f32).round() as i32;
        for (i, code) in (0x21u8..=0x7e).enumerate() {
            let ch = code as char;
            let (m, cov) = font.rasterize(ch, 16.0);
            for (r, y0) in [0, cell_h as i32].into_iter().enumerate() {
                let ox = (i * cell_w) as i32 + ((cell_w as i32 - m.width as i32) / 2).max(0);
                let raw = y0 + base - (m.height as i32 + m.ymin);
                let placed = Placed {
                    img: &img,
                    fw,
                    fh,
                    cov: &cov,
                    width: m.width,
                    height: m.height,
                    ox,
                    top: clamp_glyph_top(raw, m.height, fh),
                    bg: [11, 15, 20],
                };
                let below = placed.assert_complete(y0 + base, &format!("{ch} in {name} row {r}"));
                if m.ymin < -1 {
                    assert!(below > 0, "tail of {ch} cut in {name} row {r}");
                }
            }
        }
    }
}

/// Accented capitals in the first row show at least as much ink as the old
/// baseline showed without any nudge: the fitted ascent moves glyphs up, so
/// without the edge clamp their tops would clip more than before.
#[test]
fn accent_top_no_worse() {
    for &name in fonts::FONT_KEYS {
        let font = fonts::load(name);
        let old = font
            .horizontal_line_metrics(16.0)
            .map(|l| l.ascent)
            .unwrap_or(12.8);
        let (img, fw, fh, cell_w, cell_h) = render_text_rows(name, &["ÁÑ", ""]);
        let base = fitted_ascent(&font, 16.0, cell_h as f32).round() as i32;
        for (i, ch) in ['Á', 'Ñ'].iter().enumerate() {
            let (m, cov) = font.rasterize(*ch, 16.0);
            let ox = (i * cell_w) as i32 + ((cell_w as i32 - m.width as i32) / 2).max(0);
            let old_top = old.round() as i32 - (m.height as i32 + m.ymin);
            let shape = |top| Placed {
                img: &img,
                fw,
                fh,
                cov: &cov,
                width: m.width,
                height: m.height,
                ox,
                top,
                bg: [11, 15, 20],
            };
            let old_shown = shape(old_top).visible();
            let now_shown = shape(clamp_glyph_top(
                base - (m.height as i32 + m.ymin),
                m.height,
                fh,
            ))
            .rendered();
            assert!(
                now_shown >= old_shown,
                "{name} {ch}: {now_shown} ink, old showed {old_shown}"
            );
        }
    }
}

/// The edge clamp pins glyphs to the canvas and leaves too-tall glyphs
/// alone: down at the top edge, up at the bottom edge, untouched when the
/// canvas is shorter than the glyph itself.
#[test]
fn edge_clamp_pins_glyphs_to_canvas() {
    assert_eq!(clamp_glyph_top(-1, 17, 32), 0);
    assert_eq!(clamp_glyph_top(20, 17, 32), 15);
    assert_eq!(clamp_glyph_top(5, 17, 32), 5);
    assert_eq!(clamp_glyph_top(-2, 32, 32), 0);
    assert_eq!(clamp_glyph_top(-3, 40, 32), -3);
    assert_eq!(clamp_glyph_top(10, 40, 32), 10);
}
