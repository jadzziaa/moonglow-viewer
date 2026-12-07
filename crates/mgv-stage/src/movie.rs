//! Moving pictures written frame by frame: animated PNG, GIF and WebP
//! built in, MP4 and AVI through ffmpeg where it is installed. A
//! [`Movie`] takes each frame as it is drawn (a whole animation set is
//! never held at once) and writes the file at [`Movie::finish`]. The
//! format is the output's extension ([`Format::of`]).
//!
//! The built-in formats give the same bytes for the same frames. Frame
//! times are kept in each format's own unit (GIF's hundredths, WebP's and
//! animated PNG's thousandths of a second) with the rounding carried from
//! frame to frame, so a loop lasts what it should.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};

use mg_image::Rgba;
use thiserror::Error;

/// The program MP4 and AVI are written with, looked for on `PATH`.
pub const FFMPEG: &str = "ffmpeg";

/// A moving picture's file format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// Animated PNG (`.png`, `.apng`).
    Png,
    Gif,
    /// Animated WebP, lossless.
    Webp,
    /// H.264 in MP4, through ffmpeg.
    Mp4,
    /// Motion JPEG in AVI, through ffmpeg.
    Avi,
}

impl Format {
    /// The format of a file by its extension (any case).
    pub fn of(path: &Path) -> Result<Format, MovieError> {
        let ext = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase());
        match ext.as_deref() {
            Some("png" | "apng") => Ok(Format::Png),
            Some("gif") => Ok(Format::Gif),
            Some("webp") => Ok(Format::Webp),
            Some("mp4") => Ok(Format::Mp4),
            Some("avi") => Ok(Format::Avi),
            _ => Err(MovieError::Format(path.display().to_string())),
        }
    }

    /// A format by its name or extension (`gif`, `MP4`).
    pub fn named(name: &str) -> Result<Format, MovieError> {
        Format::of(Path::new(&format!("x.{name}")))
    }

    /// Its extension, for files named from it.
    pub fn extension(self) -> &'static str {
        match self {
            Format::Png => "png",
            Format::Gif => "gif",
            Format::Webp => "webp",
            Format::Mp4 => "mp4",
            Format::Avi => "avi",
        }
    }

    /// Whether ffmpeg writes it.
    pub fn needs_ffmpeg(self) -> bool {
        matches!(self, Format::Mp4 | Format::Avi)
    }

    /// Whether it keeps transparency (GIF only as all or nothing).
    pub fn has_alpha(self) -> bool {
        !self.needs_ffmpeg()
    }

    fn name(self) -> &'static str {
        match self {
            Format::Png => "PNG",
            Format::Gif => "GIF",
            Format::Webp => "WebP",
            Format::Mp4 => "MP4",
            Format::Avi => "AVI",
        }
    }
}

#[derive(Debug, Error)]
pub enum MovieError {
    #[error("{0}: write .png (animated PNG), .gif, .webp, .mp4 or .avi")]
    Format(String),
    #[error(
        "{format} needs ffmpeg, and {program} was not found ({source}): install ffmpeg, or write \
         .gif, .webp or .png, which need nothing more"
    )]
    NoFfmpeg { format: &'static str, program: String, source: std::io::Error },
    #[error("ffmpeg could not write {path}: {said}")]
    Ffmpeg { path: String, said: String },
    #[error("{0}: a frame of another size than the first")]
    Size(String),
    #[error("{path}: GIF pictures are at most 65535 pixels wide and high")]
    TooLarge { path: String },
    #[error("writing {path}: {source}")]
    Io { path: String, source: std::io::Error },
    #[error("writing {path}: {message}")]
    Encode { path: String, message: String },
}

/// A moving picture being written.
pub struct Movie {
    path: PathBuf,
    fps: f32,
    size: Option<(u32, u32)>,
    ticks: Ticks,
    sink: Sink,
}

enum Sink {
    /// Animated PNG: frames and their delays (thousandths), written at
    /// the end (the format counts its frames in its header).
    Png(Vec<(Rgba, u16)>),
    Gif(Option<gif::Encoder<std::io::BufWriter<std::fs::File>>>),
    /// WebP: each frame's image chunk and its duration (thousandths).
    Webp(Vec<(Vec<u8>, u32)>),
    Ffmpeg {
        program: String,
        format: Format,
        running: Option<(Child, ChildStdin)>,
    },
}

impl std::fmt::Debug for Movie {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let format = Format::of(&self.path).ok();
        f.debug_struct("Movie").field("path", &self.path).field("format", &format).finish()
    }
}

/// Frame times in a unit (`per_second` of them a second), each rounded
/// with the error carried, so the frames add up to the time they cover.
#[derive(Debug, Clone, Copy)]
struct Ticks {
    per_second: f64,
    given: u64,
    frames: u64,
}

impl Ticks {
    fn next(&mut self, fps: f32) -> u64 {
        self.frames += 1;
        let total = (self.frames as f64 * self.per_second / f64::from(fps)).round() as u64;
        let t = total - self.given;
        self.given = total;
        t
    }
}

impl Movie {
    /// Starts a moving picture at `path`, `fps` frames a second, in the
    /// format of its extension. MP4 and AVI need ffmpeg (`program`,
    /// normally [`FFMPEG`]): one that cannot be run is said here, before
    /// any frame is drawn.
    pub fn create(path: &Path, fps: f32, program: &str) -> Result<Movie, MovieError> {
        let format = Format::of(path)?;
        let (sink, per_second) = match format {
            Format::Png => (Sink::Png(Vec::new()), 1000.0),
            Format::Gif => (Sink::Gif(None), 100.0),
            Format::Webp => (Sink::Webp(Vec::new()), 1000.0),
            Format::Mp4 | Format::Avi => {
                let ran = Command::new(program)
                    .arg("-version")
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
                if let Err(source) = ran {
                    let program = program.to_string();
                    return Err(MovieError::NoFfmpeg { format: format.name(), program, source });
                }
                (Sink::Ffmpeg { program: program.into(), format, running: None }, 1000.0)
            }
        };
        Ok(Movie {
            path: path.to_path_buf(),
            fps: fps.clamp(1.0, 240.0),
            size: None,
            ticks: Ticks { per_second, given: 0, frames: 0 },
            sink,
        })
    }

    /// The file being written.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Frames given so far.
    pub fn frames(&self) -> u64 {
        self.ticks.frames
    }

    /// Adds a frame (rows top first; every frame the size of the first).
    pub fn push(&mut self, frame: &Rgba) -> Result<(), MovieError> {
        let size = (frame.width, frame.height);
        if *self.size.get_or_insert(size) != size {
            return Err(MovieError::Size(self.path.display().to_string()));
        }
        let ticks = self.ticks.next(self.fps);
        let path = self.path.display().to_string();
        match &mut self.sink {
            Sink::Png(frames) => {
                frames.push((frame.clone(), ticks.min(u64::from(u16::MAX)) as u16));
            }
            Sink::Gif(encoder) => {
                let (w, h) = match (u16::try_from(size.0), u16::try_from(size.1)) {
                    (Ok(w), Ok(h)) => (w, h),
                    _ => return Err(MovieError::TooLarge { path }),
                };
                let encode = |e: gif::EncodingError| MovieError::Encode {
                    path: path.clone(),
                    message: e.to_string(),
                };
                if encoder.is_none() {
                    let file = std::fs::File::create(&self.path)
                        .map_err(|source| MovieError::Io { path: path.clone(), source })?;
                    let mut e = gif::Encoder::new(std::io::BufWriter::new(file), w, h, &[])
                        .map_err(encode)?;
                    e.set_repeat(gif::Repeat::Infinite).map_err(encode)?;
                    *encoder = Some(e);
                }
                // (A pixel at least half covered is opaque, the rest
                // transparent, as GIF has it.)
                let mut data = frame.data.clone();
                for p in data.as_chunks_mut::<4>().0 {
                    p[3] = if p[3] < 128 { 0 } else { 255 };
                }
                let mut f = gif::Frame::from_rgba_speed(w, h, &mut data, 10);
                f.delay = ticks.min(u64::from(u16::MAX)) as u16;
                // (Each frame replaces the last whole: transparent frames
                // do not pile up.)
                f.dispose = gif::DisposalMethod::Background;
                encoder.as_mut().expect("made above").write_frame(&f).map_err(encode)?;
            }
            Sink::Webp(frames) => {
                let chunk = webp_frame(frame)
                    .map_err(|message| MovieError::Encode { path: path.clone(), message })?;
                frames.push((chunk, ticks.min(0xFF_FFFF) as u32));
            }
            Sink::Ffmpeg { program, format, running } => {
                if running.is_none() {
                    *running = Some(start_ffmpeg(program, *format, size, self.fps, &self.path)?);
                }
                let (_, stdin) = running.as_mut().expect("started above");
                if stdin.write_all(&frame.data).is_err() {
                    // (ffmpeg stopped reading: why is in what it said.)
                    let (child, stdin) = running.take().expect("running");
                    return Err(ffmpeg_ended(child, stdin, &self.path, true));
                }
            }
        }
        Ok(())
    }

    /// Writes what is left and closes the file.
    pub fn finish(self) -> Result<PathBuf, MovieError> {
        let path = self.path.display().to_string();
        let io = |source: std::io::Error| MovieError::Io { path: path.clone(), source };
        match self.sink {
            Sink::Png(frames) => std::fs::write(&self.path, apng(&frames)).map_err(io)?,
            Sink::Gif(encoder) => {
                if let Some(e) = encoder {
                    let w = e.into_inner().map_err(|e| MovieError::Encode {
                        path: path.clone(),
                        message: e.to_string(),
                    })?;
                    w.into_inner().map_err(|e| io(e.into_error()))?;
                }
            }
            Sink::Webp(frames) => {
                let size = self.size.unwrap_or((1, 1));
                std::fs::write(&self.path, webp(&frames, size)).map_err(io)?;
            }
            Sink::Ffmpeg { running, .. } => {
                if let Some((child, stdin)) = running {
                    let e = ffmpeg_ended(child, stdin, &self.path, false);
                    if !matches!(&e, MovieError::Ffmpeg { said, .. } if said.is_empty()) {
                        return Err(e);
                    }
                }
            }
        }
        Ok(self.path)
    }
}

/// Animated PNG of frames and their delays (thousandths of a second),
/// looping forever.
fn apng(frames: &[(Rgba, u16)]) -> Vec<u8> {
    let Some((first, _)) = frames.first() else { return Vec::new() };
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, first.width, first.height);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_animated(frames.len() as u32, 0).expect("frame count");
        let mut w = enc.write_header().expect("writing to memory");
        for (f, delay) in frames {
            w.set_frame_delay(*delay, 1000).expect("delay");
            w.write_image_data(&f.data).expect("writing to memory");
        }
        w.finish().expect("writing to memory");
    }
    out
}

/// A frame's image chunk for an animated WebP: the `VP8L` chunk (header,
/// data, padding) of the frame encoded lossless on its own.
fn webp_frame(frame: &Rgba) -> Result<Vec<u8>, String> {
    let mut file = Vec::new();
    image_webp::WebPEncoder::new(&mut file)
        .encode(&frame.data, frame.width, frame.height, image_webp::ColorType::Rgba8)
        .map_err(|e| e.to_string())?;
    // (A lossless image with nothing else is RIFF, its size, WEBP, then
    // its one chunk.)
    match file.get(12..) {
        Some(chunk) if chunk.starts_with(b"VP8L") => Ok(chunk.to_vec()),
        _ => Err("the WebP encoder wrote no lossless image".into()),
    }
}

/// A chunk: its four-letter name, its size, its data, a byte of padding
/// where the size is odd.
fn chunk(name: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut c = Vec::with_capacity(data.len() + 9);
    c.extend_from_slice(name);
    c.extend_from_slice(&(data.len() as u32).to_le_bytes());
    c.extend_from_slice(data);
    if data.len() % 2 == 1 {
        c.push(0);
    }
    c
}

/// An animated WebP of frames' image chunks and their durations
/// (thousandths of a second), `size` pixels: each frame covers the whole
/// canvas and is not blended with what was there (so transparent frames
/// do not pile up), and it loops forever.
fn webp(frames: &[(Vec<u8>, u32)], (w, h): (u32, u32)) -> Vec<u8> {
    let three = |v: u32| v.to_le_bytes()[..3].to_vec();
    let mut vp8x = vec![0x10 | 0x02, 0, 0, 0]; // alpha, animation
    vp8x.extend(three(w - 1));
    vp8x.extend(three(h - 1));
    // (A transparent background, looping forever.)
    let anim = [0u8, 0, 0, 0, 0, 0];
    let mut body = b"WEBP".to_vec();
    body.extend(chunk(b"VP8X", &vp8x));
    body.extend(chunk(b"ANIM", &anim));
    for (image, duration) in frames {
        let mut anmf = Vec::with_capacity(image.len() + 16);
        anmf.extend(three(0)); // x / 2
        anmf.extend(three(0)); // y / 2
        anmf.extend(three(w - 1));
        anmf.extend(three(h - 1));
        anmf.extend(three(*duration));
        anmf.push(0x02); // no blending, no disposal
        anmf.extend_from_slice(image);
        body.extend(chunk(b"ANMF", &anmf));
    }
    let mut out = b"RIFF".to_vec();
    out.extend((body.len() as u32).to_le_bytes());
    out.extend(body);
    out
}

/// Starts ffmpeg writing `format` to `path` from raw RGBA frames of
/// `size` on its standard input. H.264 and Motion JPEG take even sizes,
/// so an odd side gets one more row or column (black).
fn start_ffmpeg(
    program: &str,
    format: Format,
    (w, h): (u32, u32),
    fps: f32,
    path: &Path,
) -> Result<(Child, ChildStdin), MovieError> {
    let codec: &[&str] = match format {
        Format::Mp4 => &["-c:v", "libx264", "-pix_fmt", "yuv420p", "-movflags", "+faststart"],
        _ => &["-c:v", "mjpeg", "-q:v", "2", "-pix_fmt", "yuvj420p"],
    };
    let mut child = Command::new(program)
        .args(["-hide_banner", "-loglevel", "error", "-nostdin", "-y"])
        .args(["-f", "rawvideo", "-pix_fmt", "rgba", "-s", &format!("{w}x{h}")])
        .args(["-framerate", &fps.to_string(), "-i", "pipe:0"])
        .args(["-vf", "pad=ceil(iw/2)*2:ceil(ih/2)*2"])
        .args(codec)
        .arg(path)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|source| MovieError::NoFfmpeg {
            format: format.name(),
            program: program.into(),
            source,
        })?;
    let stdin = child.stdin.take().expect("piped");
    Ok((child, stdin))
}

/// ffmpeg's end, its input closed: what it said where it failed (empty
/// where it did not), or that it stopped reading (`broke`).
fn ffmpeg_ended(mut child: Child, stdin: ChildStdin, path: &Path, broke: bool) -> MovieError {
    drop(stdin);
    let mut said = String::new();
    if let Some(mut e) = child.stderr.take() {
        let _ = e.read_to_string(&mut said);
    }
    let ok = child.wait().is_ok_and(|s| s.success());
    let said = match (ok && !broke, said.trim()) {
        (true, _) => String::new(),
        (false, "") => "it stopped with no message".into(),
        // (Its last lines: a build without the codec says so there.)
        (false, s) => {
            let lines: Vec<&str> = s.lines().collect();
            lines[lines.len().saturating_sub(4)..].join(" / ")
        }
    };
    MovieError::Ffmpeg { path: path.display().to_string(), said }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(w: u32, h: u32, i: u8) -> Rgba {
        let mut f = Rgba::new(w, h);
        for (n, p) in f.data.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            *p = [i.wrapping_mul(40), n as u8, 200, if n % 3 == 0 { 0 } else { 255 }];
        }
        f
    }

    fn dir(name: &str) -> PathBuf {
        let d = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-output")
            .join(format!("movie-{name}"));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn write(path: &Path, frames: u8, fps: f32) -> Vec<u8> {
        let mut m = Movie::create(path, fps, FFMPEG).unwrap();
        for i in 0..frames {
            m.push(&frame(5, 3, i)).unwrap();
        }
        std::fs::read(m.finish().unwrap()).unwrap()
    }

    #[test]
    fn formats_by_extension() {
        assert_eq!(Format::of(Path::new("a/B.GIF")).unwrap(), Format::Gif);
        assert_eq!(Format::of(Path::new("x.apng")).unwrap(), Format::Png);
        assert_eq!(Format::named("mp4").unwrap(), Format::Mp4);
        assert!(Format::of(Path::new("x.jpg")).is_err());
        assert!(Format::of(Path::new("x")).is_err());
        assert!(Format::Avi.needs_ffmpeg() && !Format::Avi.has_alpha());
    }

    /// Frame times add up to the time the frames cover, in each unit.
    #[test]
    fn frame_times_carry_their_rounding() {
        let mut gif = Ticks { per_second: 100.0, given: 0, frames: 0 };
        let t: Vec<u64> = (0..30).map(|_| gif.next(30.0)).collect();
        assert_eq!(t.iter().sum::<u64>(), 100, "one second of 30 frames: {t:?}");
        assert!(t.iter().all(|&d| d == 3 || d == 4));
        let mut ms = Ticks { per_second: 1000.0, given: 0, frames: 0 };
        let t: Vec<u64> = (0..7).map(|_| ms.next(24.0)).collect();
        assert_eq!(t.iter().sum::<u64>(), (7000.0f64 / 24.0).round() as u64);
    }

    /// A GIF: read back, its frames' size, delays and transparency, and
    /// the same bytes twice.
    #[test]
    fn a_gif_reads_back() {
        let d = dir("gif");
        let bytes = write(&d.join("a.gif"), 4, 20.0);
        assert_eq!(write(&d.join("b.gif"), 4, 20.0), bytes, "the same bytes");
        let mut opts = gif::DecodeOptions::new();
        opts.set_color_output(gif::ColorOutput::RGBA);
        let mut dec = opts.read_info(&bytes[..]).unwrap();
        assert_eq!((dec.width(), dec.height()), (5, 3));
        let mut n = 0;
        while let Some(f) = dec.read_next_frame().unwrap() {
            assert_eq!(f.delay, 5);
            assert_eq!(f.buffer[3], 0, "a transparent pixel stays transparent");
            assert_eq!(f.buffer[7], 255);
            n += 1;
        }
        assert_eq!(n, 4);
    }

    /// An animated WebP: read back with image-webp, every frame's pixels
    /// exact (lossless), its durations and loop; the same bytes twice.
    #[test]
    fn a_webp_reads_back() {
        let d = dir("webp");
        let bytes = write(&d.join("a.webp"), 3, 25.0);
        assert_eq!(write(&d.join("b.webp"), 3, 25.0), bytes, "the same bytes");
        let mut dec = image_webp::WebPDecoder::new(std::io::Cursor::new(&bytes)).unwrap();
        assert!(dec.is_animated() && dec.has_alpha());
        assert_eq!((dec.dimensions(), dec.num_frames()), ((5, 3), 3));
        assert_eq!(dec.loop_count(), image_webp::LoopCount::Forever);
        assert_eq!(dec.loop_duration(), 120);
        let mut buf = vec![0; dec.output_buffer_size().unwrap()];
        for i in 0..3 {
            assert_eq!(dec.read_frame(&mut buf).unwrap(), 40);
            let want = frame(5, 3, i);
            // (Where it is transparent the color is not kept.)
            for (got, want) in buf.as_chunks::<4>().0.iter().zip(want.data.as_chunks::<4>().0) {
                assert_eq!(got[3], want[3]);
                if want[3] == 255 {
                    assert_eq!(got, want, "frame {i}");
                }
            }
        }
    }

    /// An animated PNG keeps each frame's delay.
    #[test]
    fn an_animated_png_reads_back() {
        let d = dir("apng");
        let bytes = write(&d.join("a.png"), 3, 30.0);
        let dec = png::Decoder::new(std::io::Cursor::new(bytes));
        let mut r = dec.read_info().unwrap();
        assert_eq!(r.info().animation_control().unwrap().num_frames, 3);
        let mut buf = vec![0; r.output_buffer_size().unwrap()];
        let mut delays = Vec::new();
        for _ in 0..3 {
            r.next_frame(&mut buf).unwrap();
            delays.push(r.info().frame_control().unwrap().delay_num);
        }
        assert_eq!(delays, [33, 34, 33]);
    }

    /// MP4 and AVI without ffmpeg: said before any frame, with what to do.
    #[test]
    fn no_ffmpeg_is_said() {
        let d = dir("no-ffmpeg");
        for name in ["a.mp4", "a.avi"] {
            let e = Movie::create(&d.join(name), 10.0, "mgv-no-such-ffmpeg").err().unwrap();
            let e = e.to_string();
            assert!(e.contains("needs ffmpeg") && e.contains(".gif, .webp or .png"), "{e}");
        }
    }

    /// With ffmpeg installed: an MP4 and an AVI of an odd size, which
    /// ffprobe reads as the frames given.
    #[test]
    fn ffmpeg_writes_mp4_and_avi() {
        if Command::new(FFMPEG).arg("-version").output().is_err() {
            eprintln!("skipped: no ffmpeg");
            return;
        }
        let d = dir("ffmpeg");
        for name in ["a.mp4", "a.avi"] {
            let path = d.join(name);
            write(&path, 6, 12.0);
            let probe = Command::new("ffprobe")
                .args(["-v", "error", "-count_frames", "-select_streams", "v:0"])
                .args(["-show_entries", "stream=nb_read_frames,width,height", "-of", "csv=p=0"])
                .arg(&path)
                .output();
            let Ok(probe) = probe else { continue };
            let said = String::from_utf8_lossy(&probe.stdout).trim().to_string();
            assert_eq!(said, "6,4,6", "{name}: width, height (even), frames");
        }
    }
}
