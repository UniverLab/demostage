//! One geometry module for every exporter: the canvas, the pane rectangles and
//! the terminal grid, so gif, mp4 and svg cannot disagree.
//!
//! A terminal pane is drawn at its `x`, `y`, `width`, `height`. Its grid is
//! derived from the pane's font, never the other way round:
//!
//! ```text
//! cols = floor(pane_width / cell_w)
//! rows = floor(pane_height / (font_size * line_height))
//! ```
//!
//! `cell_w` is the float advance width of `M` at `font_size` in the pane's
//! font; it stays a float until the floor. The integer cell the raster paints
//! is that float floored (at least 1px), so the rendered sub-frame always fits
//! inside the pane rectangle.

use fontdue::{Font, FontSettings};

use crate::model::{Layout, Pane};

/// Last-resort cell width when the font bytes do not parse (validation rejects
/// such scores before export, so this is only a backstop).
const FALLBACK_CELL_W_RATIO: f32 = 0.6;

/// The grid a terminal pane renders on, plus the pixel size behind it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grid {
    /// Columns the pane fits: `floor(width / cell_w)`, at least 1.
    pub cols: usize,
    /// Rows the pane fits: `floor(height / cell_h)`, at least 1.
    pub rows: usize,
    /// Integer cell width the raster paints (floored float advance, at least 1).
    pub cell_w: usize,
    /// Integer cell height the raster paints (floored, at least 1).
    pub cell_h: usize,
    /// Font size in pixels this grid was derived from.
    pub px: f32,
}

/// Font size in pixels for a pane: its `font_size`, else the layout's, else 16.
/// Validation owns the `> 0` rule, so no clamping here: a zero size reaches
/// the grid math as written.
pub fn pane_px(pane: &Pane, layout: &Layout) -> f32 {
    pane.font_size.or(layout.font_size).unwrap_or(16) as f32
}

/// Line height for a layout, returned unchanged. Validation rejects anything
/// that is not a finite number above 0, so no clamping here.
pub fn line_height_of(layout: &Layout) -> f32 {
    layout.line_height
}

/// Float cell metrics for `font_bytes` at `px` with `line_height`: the `M`
/// advance width and `font_size * line_height`. Falls back to `0.6 * px` when
/// the bytes do not parse (rejected upstream by validation).
pub fn cell_metrics(font_bytes: &[u8], px: f32, line_height: f32) -> (f32, f32) {
    let cell_h = (px * line_height).max(1.0);
    let cell_w = measured_advance(font_bytes, px).unwrap_or((px * FALLBACK_CELL_W_RATIO).max(1.0));
    (cell_w, cell_h)
}

/// The horizontal advance of `M` at `px`, or `None` when the bytes fail.
fn measured_advance(font_bytes: &[u8], px: f32) -> Option<f32> {
    let font = Font::from_bytes(font_bytes, FontSettings::default()).ok()?;
    let advance = font.metrics('M', px).advance_width;
    (advance > 0.0).then_some(advance)
}

/// Raw floored grid for a `w` x `h` rectangle: no clamping, so a pane smaller
/// than one cell yields 0 — which is what validation rejects.
pub fn raw_grid(pane_w: u32, pane_h: u32, cell_w: f32, cell_h: f32) -> (usize, usize) {
    let cols = (pane_w as f32 / cell_w.max(f32::EPSILON)).floor() as usize;
    let rows = (pane_h as f32 / cell_h.max(f32::EPSILON)).floor() as usize;
    (cols, rows)
}

/// The runtime grid for a terminal pane: floored columns/rows, clamped to at
/// least 1, with the integer cell the raster paints.
pub fn grid_for(pane: &Pane, layout: &Layout, font_bytes: &[u8]) -> Grid {
    let px = pane_px(pane, layout);
    let (cell_w_f, cell_h_f) = cell_metrics(font_bytes, px, line_height_of(layout));
    let (cols, rows) = raw_grid(pane.width, pane.height, cell_w_f, cell_h_f);
    Grid {
        cols: cols.max(1),
        rows: rows.max(1),
        cell_w: cell_w_f.floor().max(1.0) as usize,
        cell_h: cell_h_f.floor().max(1.0) as usize,
        px,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fonts;

    fn layout_and_pane(w: u32, h: u32, font_size: u32, line_height: f32) -> (Layout, Pane) {
        let score: crate::model::Score = toml::from_str(&format!(
            "[demo]\nname = \"t\"\n[layout]\nwidth = {w}\nheight = {h}\
             \nline_height = {line_height}\n  [[layout.panes]]\nid = \"c\"\ntype = \"terminal\"\
             \nx = 0\ny = 0\nwidth = {w}\nheight = {h}\nfont_size = {font_size}\n"
        ))
        .unwrap();
        let mut panes = score.layout.panes.clone();
        (score.layout, panes.pop().expect("one pane"))
    }

    #[test]
    fn grid_follows_the_floor_formula() {
        let (layout, pane) = layout_and_pane(1080, 1080, 16, 1.0);
        let bytes = fonts::bytes(fonts::DEFAULT_FONT);
        let (cell_w, cell_h) = cell_metrics(bytes, 16.0, 1.0);
        let grid = grid_for(&pane, &layout, bytes);
        assert_eq!(grid.cols, (1080.0 / cell_w).floor() as usize);
        assert_eq!(grid.rows, (1080.0 / cell_h).floor() as usize);
        assert_eq!(grid.rows, 67, "1080 / (16 * 1.0) floors to 67");
        assert_eq!(grid.cell_h, 16);
    }

    #[test]
    fn bigger_fonts_shrink_the_grid_not_grow_the_canvas() {
        let bytes = fonts::bytes(fonts::DEFAULT_FONT);
        for px in [16, 24, 34] {
            let (layout, pane) = layout_and_pane(1080, 1080, px, 1.0);
            let grid = grid_for(&pane, &layout, bytes);
            let (cell_w, cell_h) = cell_metrics(bytes, px as f32, 1.0);
            assert!(grid.cols as f32 * cell_w <= 1080.0 + f32::EPSILON);
            assert!(grid.rows as f32 * cell_h <= 1080.0 + f32::EPSILON);
        }
        let (layout, small) = layout_and_pane(1080, 1080, 16, 1.0);
        let (_, big) = layout_and_pane(1080, 1080, 34, 1.0);
        let small_grid = grid_for(&small, &layout, bytes);
        let big_grid = grid_for(&big, &layout, bytes);
        assert!(big_grid.cols < small_grid.cols);
        assert!(big_grid.rows < small_grid.rows);
    }

    #[test]
    fn tiny_panes_clamp_to_one_cell_for_runtime() {
        let (layout, pane) = layout_and_pane(2, 2, 16, 1.0);
        let grid = grid_for(&pane, &layout, fonts::bytes(fonts::DEFAULT_FONT));
        assert_eq!((grid.cols, grid.rows), (1, 1));
        let (cell_w, cell_h) = cell_metrics(fonts::bytes(fonts::DEFAULT_FONT), 16.0, 1.0);
        assert_eq!(raw_grid(2, 2, cell_w, cell_h), (0, 0));
    }
}
