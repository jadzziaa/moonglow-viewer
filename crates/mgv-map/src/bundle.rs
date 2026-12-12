//! The web bundle (docs/module-map-proposal.md §3.5): the page and its
//! viewer, OpenSeadragon, and each drawn area's picture in levels (one
//! file for each level, or a grid of tiles where the area is large).
//! Nothing here needs a graphics card: the caller renders and hands each
//! picture in.
//!
//! The page opens from `file://`, so it reads its data as a script
//! (`graph.js`), never fetches, and carries OpenSeadragon itself.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use mg_image::Rgba;
use serde::Serialize;

use crate::Graph;
use crate::layout::Layout;

/// The files of the page, as the bundle names them. OpenSeadragon 6.1.1
/// (BSD-3-Clause) is unchanged: `assets/openseadragon/README.md` has its
/// source and hashes.
pub const ASSETS: [(&str, &[u8]); 5] = [
    ("index.html", include_bytes!("../assets/index.html")),
    ("viewer.js", include_bytes!("../assets/viewer.js")),
    ("viewer.css", include_bytes!("../assets/viewer.css")),
    ("openseadragon.min.js", include_bytes!("../assets/openseadragon/openseadragon.min.js")),
    ("openseadragon-LICENSE.txt", include_bytes!("../assets/openseadragon/LICENSE.txt")),
];

/// A picture with a side longer than this is cut into tiles.
pub const PLAIN_SIDE: u32 = 4096;
/// The side of a tile, pixels.
pub const TILE_SIDE: u32 = 512;
/// A level narrower than this is not made.
pub const MIN_LEVEL_WIDTH: u32 = 192;
/// The most levels (the picture, a half, a quarter).
pub const MAX_LEVELS: usize = 3;

/// One level of a picture: a file, or a grid of tiles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Level {
    /// Pixels: the picture's size divided by the level's step, rounded up
    /// (the sizes OpenSeadragon computes for a level of a tiled image).
    pub width: u32,
    pub height: u32,
    /// The file (a picture that is not cut), relative to the bundle.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// The tiles of a picture that is cut.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tiles: Option<Tiles>,
}

/// A level cut into tiles, row by row from the top left.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Tiles {
    /// The side of a tile (the last column and row are smaller).
    pub size: u32,
    pub cols: u32,
    pub rows: u32,
    /// Row by row: tile (`x`, `y`) is `files[y * cols + x]`.
    pub files: Vec<String>,
}

/// An area's picture as the bundle holds it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Picture {
    /// Pixels a tile of the area.
    pub scale: u32,
    /// Its size in pixels.
    pub width: u32,
    pub height: u32,
    /// The levels, the full size first, each half the size before.
    pub levels: Vec<Level>,
}

/// The pictures of the bundle by area.
pub type Pictures = BTreeMap<String, Picture>;

/// A file to write: its name relative to the bundle, and its bytes.
pub type File = (String, Vec<u8>);

/// An image as a file's bytes and its extension: the one place that
/// chooses the area pictures' format. JPEG, quality 85: the pictures are
/// opaque, and the image crate encodes it without C code.
pub fn encode(img: &Rgba) -> (Vec<u8>, &'static str) {
    let rgb: Vec<u8> =
        img.data.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
    let mut bytes = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, JPEG_QUALITY)
        .encode(&rgb, img.width, img.height, image::ExtendedColorType::Rgb8)
        .expect("an image of the stated size encodes");
    (bytes, "jpg")
}

/// The JPEG quality of the area pictures (the owner's MM-12, amended:
/// "Map pictures: A").
const JPEG_QUALITY: u8 = 85;

/// The picture over black, opaque: the page shows no transparency, and a
/// lossy format has none.
fn flatten(img: &Rgba) -> Rgba {
    let mut out = img.clone();
    for p in out.data.as_chunks_mut::<4>().0 {
        let a = u32::from(p[3]);
        for c in &mut p[..3] {
            *c = ((u32::from(*c) * a + 127) / 255) as u8;
        }
        p[3] = 255;
    }
    out
}

/// The part of `img` from (`x`, `y`), `w` by `h` pixels (rows top first).
fn crop(img: &Rgba, x: u32, y: u32, w: u32, h: u32) -> Rgba {
    let mut out = Rgba::new(w, h);
    let row = w as usize * 4;
    for r in 0..h as usize {
        let from = ((y as usize + r) * img.width as usize + x as usize) * 4;
        out.data[r * row..(r + 1) * row].copy_from_slice(&img.data[from..from + row]);
    }
    out
}

/// `img` cut into tiles of [`TILE_SIDE`]: columns, rows, and the tiles
/// row by row.
fn cut(img: &Rgba) -> (u32, u32, Vec<Rgba>) {
    let cols = img.width.div_ceil(TILE_SIDE);
    let rows = img.height.div_ceil(TILE_SIDE);
    let mut tiles = Vec::with_capacity((cols * rows) as usize);
    for r in 0..rows {
        for c in 0..cols {
            let (x, y) = (c * TILE_SIDE, r * TILE_SIDE);
            let (w, h) = (TILE_SIDE.min(img.width - x), TILE_SIDE.min(img.height - y));
            tiles.push(crop(img, x, y, w, h));
        }
    }
    (cols, rows, tiles)
}

/// The images of a picture's levels, the full size first, with the step
/// of each (1, 2, 4).
fn level_images(full: &Rgba) -> Vec<(u32, Rgba)> {
    let flat = flatten(full);
    let mut out = Vec::new();
    let mut d = 1;
    while out.len() < MAX_LEVELS && (d == 1 || full.width >= MIN_LEVEL_WIDTH * d) {
        let img = if d == 1 {
            flat.clone()
        } else {
            mg_image::adjust::resize(&flat, full.width.div_ceil(d), full.height.div_ceil(d))
        };
        out.push((d, img));
        d *= 2;
    }
    out
}

/// The levels of the picture of area `resref` (rows top first, `scale`
/// pixels a tile) and the files that hold them: `a/RESREF.EXT`,
/// `a/RESREF.2.EXT`, `a/RESREF.4.EXT`; where a side passes
/// [`PLAIN_SIDE`], `a/RESREF/STEP/COLUMN_ROW.EXT` for each tile of each
/// level.
pub fn make_levels(resref: &str, scale: u32, full: &Rgba) -> (Picture, Vec<File>) {
    let mut picture = Picture { scale, width: full.width, height: full.height, levels: Vec::new() };
    let mut files = Vec::new();
    if full.width == 0 || full.height == 0 {
        return (picture, files);
    }
    let tiled = full.width.max(full.height) > PLAIN_SIDE;
    for (d, img) in level_images(full) {
        let mut level = Level { width: img.width, height: img.height, file: None, tiles: None };
        if tiled {
            let (cols, rows, tiles) = cut(&img);
            let mut names = Vec::new();
            for (i, t) in tiles.iter().enumerate() {
                let (bytes, ext) = encode(t);
                let name = format!("a/{resref}/{d}/{}_{}.{ext}", i as u32 % cols, i as u32 / cols);
                files.push((name.clone(), bytes));
                names.push(name);
            }
            level.tiles = Some(Tiles { size: TILE_SIDE, cols, rows, files: names });
        } else {
            let (bytes, ext) = encode(&img);
            let name =
                if d == 1 { format!("a/{resref}.{ext}") } else { format!("a/{resref}.{d}.{ext}") };
            files.push((name.clone(), bytes));
            level.file = Some(name);
        }
        picture.levels.push(level);
    }
    (picture, files)
}

/// A web bundle being written into a folder: each area's picture as it is
/// drawn, then the data and the page.
#[derive(Debug)]
pub struct Bundle {
    dir: PathBuf,
    pictures: Pictures,
    /// How many picture files were written.
    pub files: usize,
}

impl Bundle {
    pub fn new(dir: &Path) -> Bundle {
        Bundle { dir: dir.to_path_buf(), pictures: Pictures::new(), files: 0 }
    }

    /// Writes the levels of area `resref`'s picture (`scale` pixels a
    /// tile, rows top first) and remembers them for the data.
    pub fn add(&mut self, resref: &str, scale: u32, full: &Rgba) -> io::Result<()> {
        let (picture, files) = make_levels(resref, scale, full);
        for (name, bytes) in &files {
            let p = self.dir.join(name);
            if let Some(parent) = p.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&p, bytes)?;
        }
        self.files += files.len();
        self.pictures.insert(resref.to_string(), picture);
        Ok(())
    }

    /// Writes graph.json, graph.js and the page's files; the paths.
    pub fn finish(self, graph: &Graph, layout: &Layout) -> io::Result<Vec<PathBuf>> {
        let data = graph.data(layout, Some(&self.pictures));
        let mut out = Vec::new();
        let mut put = |name: &str, bytes: &[u8]| -> io::Result<()> {
            let p = self.dir.join(name);
            std::fs::write(&p, bytes)?;
            out.push(p);
            Ok(())
        };
        put("graph.json", data.to_json().as_bytes())?;
        put("graph.js", data.to_js().as_bytes())?;
        for (name, bytes) in ASSETS {
            put(name, bytes)?;
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use sha2::{Digest, Sha256};

    use super::*;

    /// A picture each pixel of which says where it is: no two rows or
    /// columns alike, so a flip, a shift or a swap shows.
    fn marked(w: u32, h: u32) -> Rgba {
        let mut img = Rgba::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let i = (y as usize * w as usize + x as usize) * 4;
                img.data[i..i + 4].copy_from_slice(&[
                    (x % 251) as u8,
                    (y % 241) as u8,
                    ((x / 251) * 16 + y / 241) as u8,
                    255,
                ]);
            }
        }
        img
    }

    #[test]
    fn openseadragon_is_the_recorded_build() {
        let (_, js) = ASSETS.iter().find(|(n, _)| *n == "openseadragon.min.js").unwrap();
        let hash = Sha256::digest(js);
        let hex: String = hash.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(
            hex, "14d587cd3ee7c4861f1a41077ce642029364a21029956ba635bd8fb1202cf9ad",
            "assets/openseadragon/README.md records this hash"
        );
        assert_eq!(js.len(), 352_735);
        let readme = include_str!("../assets/openseadragon/README.md");
        assert!(readme.contains(&hex), "the README records the hash");
    }

    #[test]
    fn a_small_picture_has_a_level_for_each_halving_above_192_pixels() {
        let name = |p: &Picture| -> Vec<(u32, u32, String)> {
            p.levels.iter().map(|l| (l.width, l.height, l.file.clone().unwrap())).collect()
        };
        let (p, files) = make_levels("a_room", 64, &marked(512, 300));
        assert_eq!(
            name(&p),
            [(512, 300, "a/a_room.jpg".to_string()), (256, 150, "a/a_room.2.jpg".to_string())],
            "a quarter would be 128 pixels wide"
        );
        assert_eq!(files.len(), 2);
        // 768 pixels give all three; odd sides round up.
        let (p, _) = make_levels("a_room", 64, &marked(769, 301));
        assert_eq!(
            name(&p).iter().map(|l| (l.0, l.1)).collect::<Vec<_>>(),
            [(769, 301), (385, 151), (193, 76)]
        );
        // Narrower than 192 pixels: the full size only.
        let (p, files) = make_levels("tiny", 8, &marked(191, 40));
        assert_eq!((p.levels.len(), files.len()), (1, 1));
        assert!(make_levels("none", 8, &Rgba::new(0, 0)).1.is_empty());
    }

    #[test]
    fn a_level_is_the_picture_over_black() {
        let mut img = Rgba::new(2, 1);
        img.data.copy_from_slice(&[200, 100, 50, 0, 200, 100, 50, 255]);
        let flat = flatten(&img);
        assert_eq!(flat.data, [0, 0, 0, 255, 200, 100, 50, 255]);
    }

    #[test]
    fn a_large_picture_is_cut_into_tiles_that_put_it_back_together() {
        let big = marked(4100, 1030);
        let (picture, files) = make_levels("wide", 128, &big);
        assert_eq!((picture.width, picture.height, picture.levels.len()), (4100, 1030, 3));
        let t = picture.levels[0].tiles.as_ref().unwrap();
        assert_eq!((t.size, t.cols, t.rows), (512, 9, 3));
        assert_eq!(t.files.len(), 27);
        assert!(picture.levels[0].file.is_none());
        assert_eq!(t.files[0], "a/wide/1/0_0.jpg");
        assert_eq!(t.files[9 + 8], "a/wide/1/8_1.jpg");
        // The coarsest level: 1025 by 258, 3 columns and 1 row.
        let q = &picture.levels[2];
        assert_eq!((q.width, q.height), (1025, 258));
        let qt = q.tiles.as_ref().unwrap();
        assert_eq!((qt.cols, qt.rows), (3, 1));
        assert_eq!(qt.files[2], "a/wide/4/2_0.jpg");
        let names: Vec<_> = files.iter().map(|f| f.0.as_str()).collect();
        assert!(t.files.iter().chain(&qt.files).all(|f| names.contains(&f.as_str())));
        assert_eq!(files.len(), 27 + 5 * 2 + 3);

        // The tiles, pixel for pixel: the picture's rows run top down, and
        // the last column and row are what is left.
        let (cols, rows, tiles) = cut(&big);
        assert_eq!((cols, rows, tiles.len()), (9, 3, 27));
        assert_eq!((tiles[8].width, tiles[8].height), (4100 - 8 * 512, 512));
        assert_eq!((tiles[26].width, tiles[26].height), (4, 1030 - 2 * 512));
        for (i, tile) in tiles.iter().enumerate() {
            let (cx, cy) = ((i as u32 % cols) * 512, (i as u32 / cols) * 512);
            for (px, py) in [(0, 0), (tile.width - 1, 0), (0, tile.height - 1), (3, 5)] {
                let (px, py) = (px.min(tile.width - 1), py.min(tile.height - 1));
                assert_eq!(tile.pixel(px, py), big.pixel(cx + px, cy + py), "tile {i} ({px},{py})");
            }
        }
        // The first file written is the first tile, and is a JPEG.
        assert_eq!(&files[0].1[..3], [0xff, 0xd8, 0xff]);
    }

    #[test]
    fn the_same_picture_gives_the_same_files() {
        let img = marked(700, 400);
        assert_eq!(make_levels("x", 64, &img), make_levels("x", 64, &img));
    }
}
