//! The stitched PNG (docs/module-map-proposal.md §3.5): the areas of the
//! sheet, each picture shrunk to the sheet's scale and put where the
//! layout says, then the lines between exteriors (solid where the layout
//! fits the transition, dashed where it does not) and the areas' names.
//! One image buffer: a picture is drawn in and dropped, as the next one
//! is rendered.

use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use mg_image::Rgba;

use crate::Graph;
use crate::layout::{Layout, Role};

const BACKGROUND: [u8; 3] = [0, 0, 0];
const FITS: [u8; 3] = [110, 220, 130];
const MISFIT: [u8; 3] = [240, 110, 100];
const NAME: [u8; 3] = [235, 238, 244];

/// The stitched sheet, being drawn.
#[derive(Debug)]
pub struct Sheet {
    image: Rgba,
    /// Pixels a tile.
    scale: u32,
}

impl Sheet {
    /// A black sheet of the layout's size; `None` where no area is on the
    /// sheet.
    pub fn new(layout: &Layout) -> Option<Sheet> {
        let (w, h) = layout.sheet_pixels();
        if w == 0 || h == 0 {
            return None;
        }
        let mut image = Rgba::new(w, h);
        for p in image.data.as_chunks_mut::<4>().0 {
            *p = [BACKGROUND[0], BACKGROUND[1], BACKGROUND[2], 255];
        }
        Some(Sheet { image, scale: layout.sheet_scale })
    }

    /// Puts the full picture of area `resref` (rows top first) where the
    /// layout has it, shrunk to the sheet's scale. An area not on the sheet
    /// is left out.
    pub fn put(&mut self, layout: &Layout, graph: &Graph, resref: &str, picture: &Rgba) {
        let (Some(place), Some(area)) = (layout.place(resref), graph.area(resref)) else { return };
        let Some([x, y]) = place.at.filter(|_| place.role == Role::Sheet) else { return };
        let s = self.scale;
        let (dw, dh) = (area.width * s, area.height * s);
        if picture.width == 0 || picture.height == 0 {
            return;
        }
        let (x0, y0) = (x * s, y * s);
        let pic = |px: u32, py: u32| {
            let i = (py as usize * picture.width as usize + px as usize) * 4;
            &picture.data[i..i + 3]
        };
        for dy in 0..dh.min(self.image.height.saturating_sub(y0)) {
            // The rows and columns of the picture a pixel of the sheet covers.
            let ry = span(dy, dh, picture.height);
            for dx in 0..dw.min(self.image.width.saturating_sub(x0)) {
                let rx = span(dx, dw, picture.width);
                let mut sum = [0u32; 3];
                for py in ry.clone() {
                    for px in rx.clone() {
                        for (t, v) in sum.iter_mut().zip(pic(px, py)) {
                            *t += u32::from(*v);
                        }
                    }
                }
                let count = (ry.len() * rx.len()) as u32;
                let i = ((y0 + dy) as usize * self.image.width as usize + (x0 + dx) as usize) * 4;
                for c in 0..3 {
                    self.image.data[i + c] = ((sum[c] + count / 2) / count) as u8;
                }
                self.image.data[i + 3] = 255;
            }
        }
    }

    /// Draws the lines between exteriors and the names of the areas.
    pub fn annotate(&mut self, layout: &Layout, graph: &Graph) {
        let s = f64::from(self.scale);
        let tile = crate::layout::TILE_METERS;
        // A point of an area (meters) as a pixel of the sheet.
        let point = |resref: &str, x: f32, y: f32| -> Option<(f64, f64)> {
            let [ax, ay] = layout.place(resref)?.at?;
            let h = f64::from(graph.area(resref)?.height);
            Some((
                (f64::from(ax) + f64::from(x) / tile) * s,
                (f64::from(ay) + h - f64::from(y) / tile) * s,
            ))
        };
        for line in &layout.lines {
            let Some(l) = graph.links.get(line.link) else { continue };
            let from = point(&l.area, l.x, l.y);
            let to = l
                .to_area
                .as_deref()
                .and_then(|t| point(t, l.to_x.unwrap_or(l.x), l.to_y.unwrap_or(l.y)));
            let (Some(a), Some(b)) = (from, to) else { continue };
            let color = if line.fits { FITS } else { MISFIT };
            self.line(a, b, color, !line.fits);
        }
        let font = font();
        let px = (s * 0.6).clamp(10.0, 28.0) as f32;
        for p in layout.areas.iter().filter(|p| p.role == Role::Sheet) {
            let (Some([x, y]), Some(area)) = (p.at, graph.area(&p.resref)) else { continue };
            let name = if area.name.is_empty() { &area.resref } else { &area.name };
            let room = (area.width * self.scale) as f32 - 8.0;
            let text = fitted(&font, px, name, room);
            let (x0, y0) = ((x * self.scale) as i64 + 2, (y * self.scale) as i64 + 2);
            let w = text_width(&font, px, &text).ceil() as i64 + 6;
            self.shade(x0, y0, w, (px * 1.3).ceil() as i64 + 2);
            draw_text(&mut self.image, &font, px, (x0 + 3) as f32, (y0 + 1) as f32, &text, NAME);
        }
    }

    /// The finished image (rows top first).
    pub fn into_image(self) -> Rgba {
        self.image
    }

    /// A line two pixels thick, dashed or solid, with a dot at each end.
    fn line(&mut self, a: (f64, f64), b: (f64, f64), color: [u8; 3], dashed: bool) {
        let n = (b.0 - a.0).abs().max((b.1 - a.1).abs()).ceil().max(1.0) as i64;
        for i in 0..=n {
            if dashed && (i % 14) >= 8 {
                continue;
            }
            let t = i as f64 / n as f64;
            let (x, y) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
            self.dot(x.round() as i64, y.round() as i64, 1, color);
        }
        for p in [a, b] {
            self.dot(p.0.round() as i64, p.1.round() as i64, 3, color);
        }
    }

    /// A square of `2 * r` pixels about (`x`, `y`).
    fn dot(&mut self, x: i64, y: i64, r: i64, color: [u8; 3]) {
        for py in (y - r + 1)..=(y + r) {
            for px in (x - r + 1)..=(x + r) {
                if let Some(i) = self.index(px, py) {
                    self.image.data[i..i + 3].copy_from_slice(&color);
                }
            }
        }
    }

    /// Darkens a rectangle, so that text on it reads.
    fn shade(&mut self, x: i64, y: i64, w: i64, h: i64) {
        for py in y..y + h {
            for px in x..x + w {
                if let Some(i) = self.index(px, py) {
                    for c in &mut self.image.data[i..i + 3] {
                        *c /= 3;
                    }
                }
            }
        }
    }

    fn index(&self, x: i64, y: i64) -> Option<usize> {
        let inside = x >= 0 && y >= 0 && x < i64::from(self.image.width);
        (inside && y < i64::from(self.image.height))
            .then(|| (y as usize * self.image.width as usize + x as usize) * 4)
    }
}

/// The rows (or columns) of a picture `src` pixels long that pixel `i` of
/// `dst` covers: at least one.
fn span(i: u32, dst: u32, src: u32) -> std::ops::Range<u32> {
    let lo = (u64::from(i) * u64::from(src) / u64::from(dst)) as u32;
    let hi = ((u64::from(i) + 1) * u64::from(src) / u64::from(dst)) as u32;
    lo.min(src - 1)..hi.max(lo + 1).min(src)
}

fn font() -> FontRef<'static> {
    FontRef::try_from_slice(epaint_default_fonts::HACK_REGULAR).expect("the bundled font")
}

/// The width of `text` at `px` pixels high.
fn text_width(font: &FontRef<'_>, px: f32, text: &str) -> f32 {
    let scaled = font.as_scaled(PxScale::from(px));
    text.chars().map(|c| scaled.h_advance(font.glyph_id(c))).sum()
}

/// Draws `text` with its left edge at `x` and its line's top at `y`.
fn draw_text(img: &mut Rgba, font: &FontRef<'_>, px: f32, x: f32, y: f32, text: &str, c: [u8; 3]) {
    let scale = PxScale::from(px);
    let scaled = font.as_scaled(scale);
    let baseline = y + scaled.ascent();
    let mut pen = x;
    for ch in text.chars() {
        let id = font.glyph_id(ch);
        let glyph = id.with_scale_and_position(scale, ab_glyph::point(pen, baseline));
        pen += scaled.h_advance(id);
        let Some(outline) = font.outline_glyph(glyph) else { continue };
        let bounds = outline.px_bounds();
        outline.draw(|gx, gy, cover| {
            let (px, py) =
                (bounds.min.x as i64 + i64::from(gx), bounds.min.y as i64 + i64::from(gy));
            if px < 0 || py < 0 || px >= i64::from(img.width) || py >= i64::from(img.height) {
                return;
            }
            let i = (py as usize * img.width as usize + px as usize) * 4;
            let a = cover.clamp(0.0, 1.0);
            for (under, over) in img.data[i..i + 3].iter_mut().zip(c) {
                let u = f32::from(*under);
                *under = (u + (f32::from(over) - u) * a).round() as u8;
            }
        });
    }
}

/// `text`, cut with an ellipsis to fit `width` pixels.
fn fitted(font: &FontRef<'_>, px: f32, text: &str, width: f32) -> String {
    if text_width(font, px, text) <= width {
        return text.to_string();
    }
    let mut out: Vec<char> = text.chars().collect();
    while !out.is_empty() {
        out.pop();
        let cut: String = out.iter().collect::<String>() + "…";
        if text_width(font, px, &cut) <= width {
            return cut;
        }
    }
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::LayoutFile;
    use crate::{Area, Counts, Grade, Link};
    use std::collections::BTreeMap;

    fn area(resref: &str) -> Area {
        Area {
            resref: resref.into(),
            name: resref.into(),
            tag: resref.into(),
            tileset: "t".into(),
            width: 4,
            height: 4,
            interior: false,
            underground: false,
            natural: false,
        }
    }

    fn solid(px: u32, c: [u8; 3]) -> Rgba {
        let mut p = Rgba::new(px, px);
        for v in p.data.as_chunks_mut::<4>().0 {
            *v = [c[0], c[1], c[2], 255];
        }
        p
    }

    /// Pictures are shrunk to the sheet's scale and put where the layout
    /// has them (the gap stays black), then the line between the two is
    /// drawn solid where it fits.
    #[test]
    fn pictures_are_put_where_the_layout_says_and_lines_are_drawn() {
        let link = Link {
            area: "a".into(),
            kind: "door",
            index: 0,
            tag: "D".into(),
            x: 38.0,
            y: 20.0,
            grade: Grade::Static,
            to: Some("E".into()),
            to_area: Some("b".into()),
            to_x: Some(2.0),
            to_y: Some(20.0),
            candidates: Vec::new(),
            script: None,
            leaves_module: None,
        };
        let g = Graph {
            name: String::new(),
            tag: String::new(),
            entry: "a".into(),
            areas: vec![area("a"), area("b")],
            links: vec![link],
            unread: BTreeMap::new(),
            counts: Counts::default(),
        };
        let l = Layout::new(&g, &LayoutFile::default(), Some(16));
        assert_eq!((l.sheet_scale, l.sheet_pixels()), (8, (9 * 8, 4 * 8)));
        let mut s = Sheet::new(&l).unwrap();
        // Pictures at the area scale: 64 by 64 pixels for 4 tiles.
        s.put(&l, &g, "a", &solid(64, [200, 0, 0]));
        s.put(&l, &g, "b", &solid(64, [0, 0, 200]));
        s.annotate(&l, &g);
        let img = s.into_image();
        assert_eq!((img.width, img.height), (72, 32));
        // (Away from the names and the line.)
        assert_eq!(img.pixel(30, 30)[..3], [200, 0, 0]);
        assert_eq!(img.pixel(40, 30)[..3], [0, 0, 200]);
        assert_eq!(img.pixel(33, 30)[..3], [0, 0, 0], "the gap is black");
        // The line from the door to the arrival, on the middle row.
        assert_eq!(img.pixel(33, 16)[..3], FITS);
    }
}
