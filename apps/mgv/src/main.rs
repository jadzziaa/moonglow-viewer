//! `mgv`: Moonglow Viewer without a window. Renders models (stills and
//! turntables), reports what a model holds, decompiles, compiles and checks
//! models.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result, anyhow, bail};
use clap::{Args, Parser, Subcommand, ValueEnum};
use mg_mdl::{Model, NodeKind};
use mg_resman::GameInstall;
use mgv_library::Library;
use mgv_mdl::tools::{self, Compiler, EngineCompiler, Nwnmdlcomp};
use mgv_stage::camera::View;
use mgv_stage::headless::{self, Shot};
use mgv_stage::{Stage, Viewport};

mod lock;
mod map;

#[derive(Parser)]
#[command(name = "mgv", version, about = "Moonglow Viewer's command-line tool")]
struct Cli {
    /// The game folder (default: $NWN_ROOT, else where Steam installs it).
    #[arg(long, global = true)]
    root: Option<PathBuf>,
    /// The game's user folder, for override and development (default:
    /// $NWN_HOME or the platform's).
    #[arg(long, global = true)]
    user_dir: Option<PathBuf>,
    /// Leave the user folder out (only the game's own files).
    #[arg(long, global = true)]
    no_user_dir: bool,
    /// Run without the game (only files given on the command line).
    #[arg(long, global = true)]
    no_game: bool,
    /// Haks, modules or ERFs to add above the game (repeatable).
    #[arg(long = "hak", global = true)]
    haks: Vec<PathBuf>,
    /// Folders of loose files to add above the game (repeatable).
    #[arg(long = "folder", global = true)]
    folders: Vec<PathBuf>,
    /// Take the machine's locks for a command that opens a graphics card
    /// device: the quiet lock shared, then one GPU slot, for the command's
    /// life (waits up to MOONGLOW_LOCK_WAIT seconds, else 30 minutes; exit
    /// status 75 where they stay held). Without it nothing is taken.
    #[arg(long, global = true)]
    lock: bool,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Renders a model or blueprint to a PNG.
    Render {
        /// A file, or a resource name (`plc_a01`, `nw_chicken.utc`).
        input: String,
        /// The PNG to write (default: NAME.png).
        #[arg(short, long)]
        output: Option<PathBuf>,
        #[command(flatten)]
        shot: ShotArgs,
    },
    /// Renders a module's area, all its tiles, to one PNG, as Moonglow
    /// Toolset's area view draws it.
    Area {
        /// The module: a .mod file, a module folder, or a nasher project
        /// (its folder or nasher.cfg). Its haks are read in its hak list's
        /// order from the game's hak folders.
        module: PathBuf,
        /// The area, by its resource name (`kz_tradersinn`, not its
        /// name in the toolset).
        area: String,
        /// The PNG to write (default: AREA.png).
        #[arg(short, long)]
        output: Option<PathBuf>,
        #[command(flatten)]
        shot: AreaArgs,
    },
    /// Maps a module: its areas and the links between them (doors,
    /// triggers, scripted jumps), a picture of each linked area, and the
    /// exteriors laid out on one stitched sheet, written to a folder as a
    /// web bundle (open its index.html). With --png-only, sheet.png and
    /// graph.json alone; with --graph-only, the links and the layout alone
    /// as graph.json (no graphics card needed).
    Map {
        /// The module: a .mod file, a module folder, or a nasher project
        /// (its folder or nasher.cfg). Its haks are read in its hak list's
        /// order from the game's hak folders.
        module: PathBuf,
        /// The folder to write into (made if missing).
        #[arg(short, long)]
        output: PathBuf,
        #[command(flatten)]
        map: map::MapArgs,
    },
    /// Renders a model turning once around, as an animated PNG (or frames).
    Turntable {
        input: String,
        /// The moving picture to write, its format by its extension: .png
        /// (animated PNG, the default: NAME.png), .gif, .webp, .mp4 or .avi
        /// (these two through ffmpeg); or a folder for numbered frames with
        /// --frames-only.
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// How many frames.
        #[arg(long, default_value_t = 36)]
        frames: usize,
        /// Write numbered PNG frames into the output folder instead.
        #[arg(long)]
        frames_only: bool,
        #[command(flatten)]
        shot: ShotArgs,
    },
    /// Renders a clip from one camera that never moves: a model with visual
    /// effects (`--vfx`) as they play, from `--time` for `--duration`
    /// seconds at `--fps` frames a second, as an animated PNG and/or
    /// numbered frames.
    Clip {
        input: String,
        /// The moving picture to write, its format by its extension (as
        /// turntable's; default: NAME.png, unless --frames is given).
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Also write each frame as a numbered PNG into this folder.
        #[arg(long)]
        frames: Option<PathBuf>,
        /// Seconds of clip.
        #[arg(long, default_value_t = 2.0)]
        duration: f32,
        /// What the camera is framed on: everything over the whole clip
        /// (the model, its effects and their particles, wherever they go),
        /// or the model alone.
        #[arg(long, value_enum, default_value_t = FramingArg::Clip)]
        frame: FramingArg,
        /// Print what was written, and each effect's facts (whether it
        /// loops, the sounds it names), as JSON.
        #[arg(long)]
        json: bool,
        #[command(flatten)]
        shot: ShotArgs,
    },
    /// Renders moving pictures from one camera that never moves: each of a
    /// model's animations, one file each (`--anim` picks some), or with
    /// `--vfx` the effects' whole sequence; a model with neither, its
    /// emitters for their longest particle's life. One model, or many:
    /// anything `gallery` takes. GIF, WebP and animated PNG are built
    /// in; MP4 and AVI need ffmpeg.
    Animate {
        /// What to animate: a model, blueprint, file or `appearance:ROW`,
        /// or what `gallery` takes (a name pattern, `2da:`, `hak:`,
        /// `folder:`, `list:`).
        source: String,
        /// The folder to write into (default: here). Files are named
        /// NAME_ANIMATION.EXT, NAME_vfxROW.EXT for effects, or NAME.EXT
        /// for emitters alone.
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// The file format: gif, webp, png (animated PNG), mp4 or avi.
        #[arg(long, default_value = "gif")]
        format: String,
        /// What the camera is framed on, for each file: everything over
        /// its whole length, or the model alone.
        #[arg(long, value_enum, default_value_t = FramingArg::Clip)]
        frame: FramingArg,
        /// At most this many items (the first ones).
        #[arg(long)]
        limit: Option<usize>,
        /// Print what was written, as JSON.
        #[arg(long)]
        json: bool,
        #[command(flatten)]
        shot: ShotArgs,
    },
    /// Renders many models into a gallery: thumbnails, index.html and
    /// manifest.json. Re-running skips what has not changed.
    Gallery {
        /// What to show: a name pattern (`plc_*`), a 2DA (`placeables`,
        /// `appearance`, `visualeffects`, `doors`), a hak, module or ERF,
        /// or a folder (prefixes `pattern:`, `2da:`, `hak:`, `folder:`
        /// make it explicit); `list:FILE`: a line each (a model, a
        /// blueprint such as `nw_chicken.utc`, a file or `appearance:ROW`,
        /// then optionally a box to frame it on: min x y z max x y z), or
        /// an earlier gallery's manifest.json, drawn from its cameras.
        source: String,
        /// The folder to write.
        #[arg(short, long)]
        output: PathBuf,
        /// The page's title (default: the source).
        #[arg(long)]
        title: Option<String>,
        /// Render everything again.
        #[arg(long)]
        full: bool,
        /// Draw again the pictures a re-run would keep, and fail if any
        /// comes out different (their new pictures replace the old).
        #[arg(long, conflicts_with = "full")]
        verify_cache: bool,
        /// At most this many items (the first ones).
        #[arg(long)]
        limit: Option<usize>,
        #[command(flatten)]
        shot: ShotArgs,
    },
    /// Renders many models into one picture, a tile each with its name and
    /// size under it (a contact sheet).
    #[command(mut_arg("size", |arg| arg
        .help("Size of each tile in pixels, WIDTHxHEIGHT (labels add height)")
        .default_value("320x320")))]
    Sheet {
        /// What to show: model files, folders of them, resource names, or
        /// anything `gallery` takes (a name pattern, a 2DA, a hak).
        #[arg(required = true)]
        inputs: Vec<String>,
        /// The PNG to write.
        #[arg(short, long)]
        output: PathBuf,
        /// Tiles in a row (default: as square a sheet as they make).
        #[arg(long)]
        columns: Option<usize>,
        /// Leave the names and sizes out.
        #[arg(long)]
        no_labels: bool,
        /// At most this many tiles (the first ones).
        #[arg(long)]
        limit: Option<usize>,
        #[command(flatten)]
        shot: ShotArgs,
    },
    /// Prints what a model holds, as JSON.
    Info { input: String },
    /// Decompiles binary models to ASCII.
    Decompile {
        inputs: Vec<String>,
        /// The folder to write into (default: beside each file, or here for
        /// game resources).
        #[arg(short, long)]
        output: Option<PathBuf>,
        #[arg(long, value_enum, default_value_t = DecompileWith::Native)]
        with: DecompileWith,
        /// Replace existing files.
        #[arg(long)]
        force: bool,
    },
    /// Compiles ASCII models to binary.
    Compile {
        inputs: Vec<String>,
        /// The folder to write into (default: `compiled/` beside each file).
        #[arg(short, long)]
        output: Option<PathBuf>,
        #[arg(long, value_enum, default_value_t = CompileWith::Native)]
        with: CompileWith,
        /// The scratch user folder for the game's compiler (default: one
        /// in the system's temporary folder).
        #[arg(long)]
        scratch: Option<PathBuf>,
        #[arg(long)]
        force: bool,
    },
    /// Checks ASCII models and prints what is wrong, by line.
    Lint {
        inputs: Vec<String>,
        /// Also print notes (keywords nwnmdlcomp drops, …).
        #[arg(long)]
        notes: bool,
        /// Fail on warnings too, not only on errors.
        #[arg(long)]
        strict: bool,
    },
}

/// `mgv area`'s picture: the camera and light options `render` has that
/// apply to an area.
#[derive(Args)]
struct AreaArgs {
    /// Picture size, WIDTHxHEIGHT.
    #[arg(long, default_value = "1024x1024")]
    size: String,
    /// Camera angle around the area, degrees from +X (east): -90, from
    /// the south, puts north at the top.
    #[arg(long, default_value_t = -90.0, allow_hyphen_values = true)]
    yaw: f32,
    /// Camera angle above the ground, degrees: 90 looks straight down;
    /// 55 is the toolset's view of a new area.
    #[arg(long, default_value_t = 90.0, allow_hyphen_values = true)]
    pitch: f32,
    /// Camera distance as a multiple of the framed distance.
    #[arg(long, default_value_t = 1.0)]
    zoom: f32,
    /// Seconds into the tiles' animations.
    #[arg(long, default_value_t = 0.0)]
    time: f32,
    /// Draw the placed creatures, doors, placeables and items too.
    #[arg(long)]
    objects: bool,
    /// Keep the tiles' parts that fade in the game when the camera is
    /// behind them (roofs, vaults, timbers, upper walls). By default they
    /// are left out, as the toolset's Fade Geometry does, to show inside.
    #[arg(long)]
    no_fade: bool,
    /// The area at night (default: what the area shows first).
    #[arg(long, conflicts_with = "day")]
    night: bool,
    /// The area by day.
    #[arg(long)]
    day: bool,
    /// The area's fog.
    #[arg(long)]
    fog: bool,
    /// Light the area with an even working light in place of its own, as
    /// the toolset's area view with its lighting switched off: for review
    /// sheets of dark interiors.
    #[arg(long)]
    even_light: bool,
    /// Brighten the picture by this many stops (1: twice the light; -1:
    /// half). 0, the default, is true to the game.
    #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
    exposure: f32,
    /// Background color around the area: R,G,B in 0–1 (gamma space), or
    /// green, blue or magenta (default: the area's own).
    #[arg(long)]
    background: Option<String>,
    /// A light at the camera, strength 0 (none) to 1, for the sides the
    /// area's lights leave dark.
    #[arg(long, default_value_t = 0.0)]
    key_light: f32,
    /// Draw with Moonglow's own shader only (by default the game's
    /// shaders draw, as in `render`).
    #[arg(long)]
    no_game_shaders: bool,
    /// A map picture: this many pixels a tile (4 to 512), straight down,
    /// north up, the picture exactly the area's grid, so that a point of
    /// the area is a known pixel: meters (X, Y) in an area HEIGHT tiles
    /// high is at pixel (X / 10 * PIXELS, (HEIGHT - Y / 10) * PIXELS).
    /// The camera is far away and its lens narrow (the renderer has no
    /// orthographic camera). --size, --yaw, --pitch and --zoom do not
    /// count.
    #[arg(long, value_name = "PIXELS")]
    map_scale: Option<u32>,
}

impl AreaArgs {
    fn to_shot(&self) -> Result<mgv_stage::area::AreaShot> {
        Ok(mgv_stage::area::AreaShot {
            shot: Shot {
                size: picture_size(&self.size)?,
                time: self.time.max(0.0),
                yaw: Some(self.yaw),
                pitch: Some(self.pitch),
                zoom: self.zoom,
                background: self.background.as_deref().map(background_color).transpose()?,
                key_light: self.key_light.clamp(0.0, 1.0),
                game_shaders: !self.no_game_shaders,
                ..Shot::default()
            },
            objects: self.objects,
            fade: !self.no_fade,
            night: (self.night || self.day).then_some(self.night),
            fog: self.fog,
            even_light: self.even_light,
            exposure: self.exposure.clamp(-8.0, 8.0),
            map_scale: self.map_scale.map(|p| p.clamp(4, 512)),
        })
    }
}

#[derive(Args, Clone)]
struct ShotArgs {
    /// Picture size, WIDTHxHEIGHT.
    #[arg(long, default_value = "512x512")]
    size: String,
    /// The animation to play (default: what the game plays for the model).
    #[arg(long)]
    anim: Option<String>,
    /// Seconds into it.
    #[arg(long, default_value_t = 0.0)]
    time: f32,
    /// Steps per second.
    #[arg(long, default_value_t = 30.0)]
    fps: f32,
    /// The side to look from, relative to the model's front (creatures
    /// face +Y, placeables −Y).
    #[arg(long, value_enum, default_value_t = ViewArg::ThreeQuarter)]
    view: ViewArg,
    /// Camera angle around the model, degrees from +X whichever way it
    /// faces (90: from +Y; -90: from −Y; overrides --view).
    #[arg(long)]
    yaw: Option<f32>,
    /// Camera angle above the ground, degrees.
    #[arg(long)]
    pitch: Option<f32>,
    /// Camera distance as a multiple of the framed distance.
    #[arg(long, default_value_t = 1.0)]
    zoom: f32,
    /// Background color: R,G,B in 0–1 (gamma space), or a key color for
    /// cutting the model out by color: green, blue or magenta.
    #[arg(long)]
    background: Option<String>,
    /// A picture behind the model in place of the background color: a
    /// texture of the load order by name, or a TGA, DDS or PNG file.
    #[arg(long, value_name = "NAME_OR_FILE", conflicts_with = "transparent")]
    background_texture: Option<String>,
    /// A picture with transparency: nothing behind the model, its smooth
    /// edges and see-through parts partly transparent, the ground's shadow
    /// a transparent black.
    #[arg(long)]
    transparent: bool,
    /// How the background texture fills the picture: stretched over it,
    /// or tiled at the texture's own size.
    #[arg(long, value_enum, default_value_t = FitArg::Stretch)]
    background_fit: FitArg,
    /// A skybox about the model, as the game puts one about an area: a
    /// row of skyboxes.2da by number or label (Grass_Clear), or a model by
    /// name. It turns with the camera and covers the background.
    #[arg(long, value_name = "ROW_OR_MODEL", conflicts_with_all = ["transparent", "background_texture"])]
    sky: Option<String>,
    /// The time of day of a --sky row: which of its models.
    #[arg(long, value_enum, default_value_t = SkyTimeArg::Day, requires = "sky")]
    sky_time: SkyTimeArg,
    /// Leave the model's own lights off.
    #[arg(long)]
    no_model_lights: bool,
    /// Visual effects to apply (`visualeffects.2da` rows; repeatable).
    #[arg(long = "vfx")]
    vfx: Vec<u32>,
    /// The light: `studio`, or `env:ROW` / `env:ROW:night` (an
    /// `environment.2da` preset, as an area's light).
    #[arg(long, default_value = "studio")]
    light: String,
    /// The area light's fog.
    #[arg(long)]
    fog: bool,
    /// A light at the camera, so the sides in view are lit whatever the
    /// sun's direction: strength 0 (none) to 1; about 0.3 matches the
    /// studio sun.
    #[arg(long, default_value_t = 0.0)]
    key_light: f32,
    /// PLT colors for a model on its own (a body part, an animation
    /// base): `LAYER=ROW,…` with the layers skin, hair, metal1, metal2,
    /// cloth1, cloth2, leather1, leather2, tattoo1, tattoo2 and palette
    /// rows 0 to 175 (the rest 0), or ten rows in that order. Creatures
    /// and blueprints keep their own.
    #[arg(long)]
    plt_colors: Option<String>,
    /// Show the shadow casters (meshes with `render 0` and `shadow 1`) in
    /// blue in place of the visible meshes.
    #[arg(long)]
    casters: bool,
    /// Draw with Moonglow's own shader only. By default the game's own
    /// shaders draw (compiled from the game, the haks added and the custom
    /// shaders materials name), Moonglow's drawing what does not compile.
    #[arg(long)]
    no_game_shaders: bool,
}

/// `--size`: WIDTHxHEIGHT, each 1 to 8192.
fn picture_size(size: &str) -> Result<(u32, u32)> {
    size.split_once(['x', 'X'])
        .and_then(|(w, h)| Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?)))
        .filter(|(w, h)| (1..=8192).contains(w) && (1..=8192).contains(h))
        .ok_or_else(|| anyhow!("--size: WIDTHxHEIGHT, each 1 to 8192"))
}

/// `--background`: R,G,B in 0–1, or a key color by name.
fn background_color(s: &str) -> Result<[f32; 3]> {
    let key =
        mgv_stage::backdrop::KEY_COLORS.iter().find(|(n, _)| n.eq_ignore_ascii_case(s.trim()));
    if let Some((_, c)) = key {
        return Ok(*c);
    }
    let v: Vec<f32> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    let [r, g, b] = v[..] else { bail!("--background: R,G,B, or green, blue or magenta") };
    Ok([r, g, b])
}

/// The game's shaders drawn with Moonglow's own instead, and why.
fn shader_warnings(failures: &[(String, String)]) {
    for (what, why) in failures {
        eprintln!(
            "mgv: the game's shader {what} is drawn with Moonglow's own shader instead: {why}"
        );
    }
}

/// `--plt-colors`: `LAYER=ROW,…` or ten rows.
fn plt_colors(spec: &str) -> Result<[u8; 10]> {
    const LAYERS: [&str; 10] = [
        "skin", "hair", "metal1", "metal2", "cloth1", "cloth2", "leather1", "leather2", "tattoo1",
        "tattoo2",
    ];
    let row = |s: &str| {
        s.trim()
            .parse::<u8>()
            .ok()
            .filter(|r| *r <= 175)
            .ok_or_else(|| anyhow!("--plt-colors: {s}: a palette row, 0 to 175"))
    };
    let mut colors = [0; 10];
    let parts: Vec<&str> = spec.split(',').collect();
    if parts.iter().all(|p| !p.contains('=')) {
        if parts.len() != 10 {
            bail!("--plt-colors: ten rows ({}), or LAYER=ROW,…", LAYERS.join(", "));
        }
        for (c, p) in colors.iter_mut().zip(&parts) {
            *c = row(p)?;
        }
        return Ok(colors);
    }
    for p in parts {
        let (layer, value) =
            p.split_once('=').ok_or_else(|| anyhow!("--plt-colors: {p}: LAYER=ROW"))?;
        let layer = layer.trim().to_ascii_lowercase();
        let i = LAYERS.iter().position(|l| *l == layer).ok_or_else(|| {
            anyhow!("--plt-colors: no layer {layer} (there are: {})", LAYERS.join(", "))
        })?;
        colors[i] = row(value)?;
    }
    Ok(colors)
}

#[derive(Clone, Copy, ValueEnum)]
enum FramingArg {
    Clip,
    Model,
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum SkyTimeArg {
    Dawn,
    Day,
    Dusk,
    Night,
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum FitArg {
    Stretch,
    Tile,
}

#[derive(Clone, Copy, ValueEnum)]
enum ViewArg {
    Front,
    Back,
    Left,
    Right,
    Top,
    Bottom,
    ThreeQuarter,
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum DecompileWith {
    Native,
    Nwnmdlcomp,
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum CompileWith {
    /// Moonglow Viewer's own compiler, in process: no game, no display.
    /// Every kind of model, skin meshes with up to 64 bones included; it
    /// keeps the part numbers of the compiled model of the same name.
    Native,
    /// The same as `native`.
    Auto,
    /// The game's own compiler (it runs the game; no skin meshes).
    Engine,
    /// nwnmdlcomp (it drops EE's fields; 17 bones a skin).
    Nwnmdlcomp,
}

fn main() -> ExitCode {
    // (The release names the compiled programs in their cache: each
    // release compiles them anew.)
    mg_core::release::set(env!("CARGO_PKG_VERSION"));
    // (The game's programs, once compiled, kept for the next run.)
    mgv_stage::set_shader_cache(mgv_stage::shader_cache_dir());
    let cli = Cli::parse();
    // (Held until the command ends.)
    let _locks = match lock::take(&cli) {
        Ok(held) => held,
        Err(said) => {
            eprintln!("mgv: {said}");
            return ExitCode::from(lock::REFUSED);
        }
    };
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            if e.downcast_ref::<std::io::Error>()
                .is_some_and(|e| e.kind() == std::io::ErrorKind::BrokenPipe)
            {
                return ExitCode::SUCCESS;
            }
            eprintln!("mgv: {e:#}");
            ExitCode::FAILURE
        }
    }
}

fn install(cli: &Cli) -> Option<GameInstall> {
    if cli.no_game {
        return None;
    }
    let mut install = match &cli.root {
        Some(root) => GameInstall::new(root, None, "en"),
        None => GameInstall::detect()?,
    };
    if cli.no_user_dir {
        install.user_dir = None;
    } else if let Some(u) = &cli.user_dir {
        install.user_dir = Some(u.clone());
    }
    Some(install)
}

fn library(cli: &Cli) -> Result<Library> {
    let install = install(cli);
    if let Some(i) = &install
        && !GameInstall::is_install(&i.root)
    {
        bail!("{}: not a game folder (pass --root or set NWN_ROOT)", i.root.display());
    }
    let mut lib = Library::open(install).context("opening the game's resources")?;
    for h in &cli.haks {
        lib.add_archive(h)?;
    }
    for f in &cli.folders {
        lib.add_folder(f);
    }
    Ok(lib)
}

/// The game's resources with a module over them, as the game loads it:
/// its haks in its hak list's order (a hak found nowhere is said and left
/// out), the module itself, and the `--hak` and `--folder` given above
/// all of it, as the other commands put them.
fn module_game(cli: &Cli, path: &Path) -> Result<mg_rules::GameData> {
    let Some(install) = install(cli) else { bail!("mgv area reads the game: drop --no-game") };
    if !GameInstall::is_install(&install.root) {
        bail!("{}: not a game folder (pass --root or set NWN_ROOT)", install.root.display());
    }
    let module = mg_module::Module::open(path).with_context(|| path.display().to_string())?;
    let mut game = mg_rules::GameData::open(&install).context("opening the game's resources")?;
    for h in &cli.haks {
        let erf = mg_resman::ErfContainer::open(h).with_context(|| h.display().to_string())?;
        let label = format!("archive:{}", h.display());
        game.resman.add(mgv_library::ARCHIVES, label, mg_resman::LayerClass::Erf, erf);
    }
    for d in &cli.folders {
        let folder = mg_resman::DirContainer::open(d);
        let label = format!("folder:{}", d.display());
        game.resman.add(mgv_library::FOLDERS, label, mg_resman::LayerClass::Directory, folder);
    }
    let over = module.game_data_over(game, &install).with_context(|| path.display().to_string())?;
    for said in &over.missing_said {
        eprintln!("mgv: warning: {said}");
    }
    if let Some(e) = &over.wrong_haks {
        eprintln!("mgv: warning: {e}");
    }
    Ok(over.game)
}

/// `mgv area`'s picture of `area` in `module` (the game's shaders that
/// fail said, as `render` says them).
fn area_picture(
    cli: &Cli,
    module: &Path,
    area: &str,
    shot: &AreaArgs,
) -> Result<mgv_stage::area::AreaPicture> {
    let a = shot.to_shot()?;
    let game = module_game(cli, module)?;
    let (are, git) = area_files(&game, area)?;
    let gpu = mg_render::Gpu::headless().ok_or_else(|| anyhow!("no GPU adapter found"))?;
    let mut vp = Viewport::new(&gpu);
    let drawn = mgv_stage::area::area_picture(&gpu, &mut vp, &game, &are, &git, &a)
        .map_err(|e| anyhow!("{area}: {e}"))?;
    shader_warnings(vp.shader_failures());
    Ok(drawn)
}

/// An area's ARE and GIT from the load order, by resource name.
fn area_files(game: &mg_rules::GameData, area: &str) -> Result<(mg_gff::Struct, mg_gff::Struct)> {
    let name = mg_core::ResRef::from_str(area)
        .map_err(|_| anyhow!("{area}: an area's resource name, 16 characters at most"))?;
    let read = |t: mg_core::ResType| -> Result<mg_gff::Struct> {
        let data = game.resman.get(&mg_resman::ResKey::new(name, t)).map_err(|_| {
            anyhow!("{area}: no {} in the module or its haks", t.extension().unwrap_or("?"))
        })?;
        let gff = mg_gff::Gff::read(&data).with_context(|| format!("reading {area}"))?;
        Ok(gff.root)
    };
    Ok((read(mg_core::ResType::ARE)?, read(mg_core::ResType::GIT)?))
}

fn run(cli: Cli) -> Result<()> {
    match &cli.cmd {
        Cmd::Render { input, output, shot } => {
            let mut lib = library(&cli)?;
            let (mut stage, mut vp, name) = staged(&mut lib, input, shot)?;
            let img = headless::still(&mut stage, &mut vp, &lib, &shot.to_shot(&lib)?);
            shader_warnings(vp.shader_failures());
            let out = output.clone().unwrap_or_else(|| PathBuf::from(format!("{name}.png")));
            mgv_stage::render::save_png(&img, &out)
                .with_context(|| format!("writing {}", out.display()))?;
            eprintln!("{}", out.display());
        }
        Cmd::Area { module, area, output, shot } => {
            let drawn = area_picture(&cli, module, area, shot)?;
            if drawn.failed_tiles > 0 {
                eprintln!(
                    "mgv: {area}: {} of {} tiles drawn as nothing (their models did not load)",
                    drawn.failed_tiles, drawn.tiles
                );
            }
            let out = output.clone().unwrap_or_else(|| PathBuf::from(format!("{area}.png")));
            mgv_stage::render::save_png(&drawn.picture, &out)
                .with_context(|| format!("writing {}", out.display()))?;
            eprintln!("{}", out.display());
        }
        Cmd::Map { module, output, map } => map::run(&cli, module, output, map)?,
        Cmd::Turntable { input, output, frames, frames_only, shot } => {
            if let (Some(o), false) = (output, frames_only) {
                check_movie(o, shot.transparent)?;
            }
            let mut lib = library(&cli)?;
            let (mut stage, mut vp, name) = staged(&mut lib, input, shot)?;
            let s = shot.to_shot(&lib)?;
            let images = headless::turntable(&mut stage, &mut vp, &lib, &s, *frames);
            shader_warnings(vp.shader_failures());
            if *frames_only {
                let dir = output.clone().unwrap_or_else(|| PathBuf::from(&name));
                std::fs::create_dir_all(&dir)?;
                for (i, img) in images.iter().enumerate() {
                    let p = dir.join(format!("{name}_{i:03}.png"));
                    mgv_stage::render::save_png(img, &p)?;
                }
                eprintln!("{}", dir.display());
            } else {
                let out = output.clone().unwrap_or_else(|| PathBuf::from(format!("{name}.png")));
                write_movie(&out, &images, &s)?;
                eprintln!("{}", out.display());
            }
        }
        Cmd::Clip { input, output, frames, duration, frame, json, shot } => {
            if let Some(o) = output {
                check_movie(o, shot.transparent)?;
            }
            let mut lib = library(&cli)?;
            let s = shot.to_shot(&lib)?;
            if !(duration.is_finite() && *duration > 0.0) {
                bail!("--duration: seconds, more than 0");
            }
            let count = ((duration * s.fps).round() as usize).max(1);
            if count > 10_000 {
                bail!("{count} frames: --duration × --fps makes at most 10000");
            }
            let gpu = mg_render::Gpu::headless().ok_or_else(|| anyhow!("no GPU adapter found"))?;
            // Two stages set up alike: the first steps through the clip to
            // find where everything goes, the second is drawn with one
            // camera fitted to all of it.
            let framing = match frame {
                FramingArg::Clip => headless::Framing::Clip,
                FramingArg::Model => headless::Framing::Model,
            };
            let mut first = staged_on(&gpu, &mut lib, input, shot, true)?;
            let effect_actors: Vec<mgv_stage::ActorId> =
                first.effects.iter().flat_map(|e| e.actors.iter().copied()).collect();
            let points =
                headless::clip_points(&mut first.stage, &lib, &s, count, framing, &effect_actors);
            let cam = s.camera_on(first.stage.front, &points);
            let mut set = staged_on(&gpu, &mut lib, input, shot, false)?;
            let mut vp = Viewport::new(&gpu);
            let images = headless::clip(&mut set.stage, &mut vp, &lib, &s, count, &cam);
            shader_warnings(vp.shader_failures());
            let name = set.name.clone();
            let mut files = Vec::new();
            if let Some(dir) = frames {
                std::fs::create_dir_all(dir).with_context(|| dir.display().to_string())?;
                for (i, img) in images.iter().enumerate() {
                    let p = dir.join(format!("{name}_{i:04}.png"));
                    mgv_stage::render::save_png(img, &p)
                        .with_context(|| format!("writing {}", p.display()))?;
                    files.push(p);
                }
            }
            let animation = match (output, frames) {
                (Some(o), _) => Some(o.clone()),
                (None, None) => Some(PathBuf::from(format!("{name}.png"))),
                (None, Some(_)) => None,
            };
            if let Some(out) = &animation {
                write_movie(out, &images, &s)?;
            }
            if *json {
                let facts = clip_json(&lib, &set, &s, count, *frame, &cam, &animation, &files);
                println!("{}", serde_json::to_string_pretty(&facts)?);
            } else {
                for p in animation.iter().chain(frames.iter()) {
                    eprintln!("{}", p.display());
                }
            }
        }
        Cmd::Animate { source, output, format, frame, limit, json, shot } => {
            let mut lib = library(&cli)?;
            let dir = output.clone().unwrap_or_else(|| PathBuf::from("."));
            let run = animate(&mut lib, source, &dir, format, *frame, *limit, shot)?;
            if *json {
                println!("{}", serde_json::to_string_pretty(&run.json())?);
            } else {
                for w in &run.written {
                    eprintln!("{}", w.path.display());
                }
            }
            if !run.failed.is_empty() {
                let n =
                    run.written.iter().map(|w| &w.input).collect::<std::collections::BTreeSet<_>>();
                bail!(
                    "{} failed ({} written): {}",
                    run.failed.len(),
                    n.len(),
                    run.failed.join(", ")
                );
            }
        }
        Cmd::Gallery { source, output, title, full, verify_cache, limit, shot } => {
            let mut lib = library(&cli)?;
            let src = mgv_gallery::Source::parse(source)?;
            let mut items = mgv_gallery::select(&mut lib, &src)?;
            if let Some(n) = limit {
                items.truncate(*n);
            }
            if items.is_empty() {
                bail!("{source}: nothing to show");
            }
            let gpu = mg_render::Gpu::headless().ok_or_else(|| anyhow!("no GPU adapter found"))?;
            let opts = mgv_gallery::Options {
                shot: shot.to_shot(&lib)?,
                animation: shot.anim.clone(),
                out: output.clone(),
                title: title.clone().unwrap_or_else(|| source.clone()),
                incremental: !*full,
                verify: *verify_cache,
            };
            let start = std::time::Instant::now();
            let run = mgv_gallery::run(&mut lib, &gpu, &items, &opts, &mut |i, n, item| {
                eprint!(
                    "\r[{}/{n}] {:<40}",
                    i + 1,
                    item.label.chars().take(40).collect::<String>()
                );
            })?;
            eprintln!();
            shader_warnings(&run.shader_failures);
            let entries = run.entries;
            let rendered = entries.iter().filter(|e| e.rendered && e.error.is_none()).count();
            let kept = entries.iter().filter(|e| !e.rendered).count();
            let failed: Vec<&mgv_gallery::Entry> =
                entries.iter().filter(|e| e.error.is_some()).collect();
            for e in &failed {
                eprintln!("mgv: {}: {}", e.item.label, e.error.as_deref().unwrap_or_default());
            }
            eprintln!(
                "{} pictures ({rendered} rendered, {kept} unchanged, {} failed) in {:.1} s: {}",
                entries.len(),
                failed.len(),
                start.elapsed().as_secs_f32(),
                output.join("index.html").display()
            );
            if !run.stale.is_empty() {
                let shown: Vec<&str> = run.stale.iter().take(10).map(String::as_str).collect();
                bail!(
                    "{} kept pictures differ from what their inputs draw now (drawn anew): {}{}",
                    run.stale.len(),
                    shown.join(", "),
                    if run.stale.len() > 10 { ", …" } else { "" }
                );
            }
        }
        Cmd::Sheet { inputs, output, columns, no_labels, limit, shot } => {
            let mut lib = library(&cli)?;
            let mut items = Vec::new();
            for input in inputs {
                let path = Path::new(input);
                let model = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("mdl"));
                if path.is_file() && model {
                    let stem = path
                        .file_stem()
                        .map(|s| s.to_string_lossy().to_lowercase())
                        .unwrap_or_default();
                    items.push(mgv_gallery::Item {
                        id: stem.clone(),
                        label: stem,
                        group: None,
                        what: mgv_gallery::What::File(path.to_path_buf()),
                        frame: mgv_gallery::Frame::Subject,
                    });
                    continue;
                }
                let found = mgv_gallery::select(&mut lib, &mgv_gallery::Source::parse(input)?)?;
                if found.is_empty() {
                    bail!("{input}: nothing to show");
                }
                items.extend(found);
            }
            if let Some(n) = limit {
                items.truncate(*n);
            }
            let gpu = mg_render::Gpu::headless().ok_or_else(|| anyhow!("no GPU adapter found"))?;
            let opts = mgv_gallery::sheet::Options {
                shot: shot.to_shot(&lib)?,
                animation: shot.anim.clone(),
                columns: columns.unwrap_or(0),
                labels: !*no_labels,
            };
            let sheet =
                mgv_gallery::sheet::render(&mut lib, &gpu, &items, &opts, &mut |i, n, item| {
                    eprint!(
                        "\r[{}/{n}] {:<40}",
                        i + 1,
                        item.label.chars().take(40).collect::<String>()
                    );
                });
            eprintln!();
            shader_warnings(&sheet.shader_failures);
            for (label, e) in &sheet.failed {
                eprintln!("mgv: {label}: {e}");
            }
            mgv_stage::render::save_png(&sheet.image, output)
                .with_context(|| output.display().to_string())?;
            eprintln!(
                "{} tiles ({} failed): {}",
                items.len(),
                sheet.failed.len(),
                output.display()
            );
            if sheet.failed.len() == items.len() {
                bail!("nothing could be shown");
            }
        }
        Cmd::Info { input } => {
            let mut lib = library(&cli)?;
            let opened = lib.open_input(input)?;
            let model = Model::read(&opened.data).map_err(|e| anyhow!("{input}: {e}"))?;
            let info = info(&lib, &opened.name(), &model, &opened.data);
            println!("{}", serde_json::to_string_pretty(&info)?);
        }
        Cmd::Decompile { inputs, output, with, force } => {
            let mut lib = library(&cli)?;
            let tool = (*with == DecompileWith::Nwnmdlcomp)
                .then(|| Nwnmdlcomp::find(lib.install().map(|i| i.root.clone())))
                .map(|t| t.ok_or_else(|| anyhow!("nwnmdlcomp not found")))
                .transpose()?;
            for input in inputs {
                let opened = lib.open_input(input)?;
                let name = opened.name();
                let text = match &tool {
                    None => mg_mdl::decompile(&opened.data).map_err(|e| anyhow!("{input}: {e}"))?,
                    Some(t) => t.decompile(&opened.data, &name)?,
                };
                let dir = out_dir(output.as_deref(), opened.path.as_deref(), None);
                let out = dir.join(format!("{name}.mdl"));
                if opened.path.as_deref().is_some_and(|p| same_file(p, &out)) {
                    bail!("{}: would replace the binary it was read from; pass -o", out.display());
                }
                write_new(&out, text.as_bytes(), *force)?;
                eprintln!("{}", out.display());
            }
        }
        Cmd::Compile { inputs, output, with, scratch, force } => {
            let mut lib = library(&cli)?;
            let root = lib.install().map(|i| i.root.clone());
            let player = lib.install().and_then(|i| i.user_dir.clone());
            for input in inputs {
                let opened = lib.open_input(input)?;
                let name = opened.name();
                if mg_mdl::is_binary(&opened.data) {
                    bail!("{input}: already compiled");
                }
                let text = String::from_utf8_lossy(&opened.data).into_owned();
                let model = Model::read(&opened.data).map_err(|e| anyhow!("{input}: {e}"))?;
                let compiler = match with {
                    CompileWith::Auto => tools::choose_compiler(&model),
                    CompileWith::Nwnmdlcomp => Compiler::Nwnmdlcomp,
                    CompileWith::Engine => Compiler::Engine,
                    CompileWith::Native => Compiler::Native,
                };
                let search: Vec<PathBuf> = opened
                    .path
                    .as_deref()
                    .and_then(Path::parent)
                    .map(Path::to_path_buf)
                    .into_iter()
                    .collect();
                let binary = match compiler {
                    Compiler::Nwnmdlcomp => Nwnmdlcomp::find(root.clone())
                        .ok_or_else(|| anyhow!("nwnmdlcomp not found"))?
                        .compile(&text, &name, &search)?,
                    Compiler::Engine => {
                        let root = root
                            .as_deref()
                            .ok_or_else(|| anyhow!("the game's compiler needs the game"))?;
                        let dir = scratch.clone().unwrap_or_else(|| {
                            std::env::temp_dir().join(format!("mgv-engine-{}", std::process::id()))
                        });
                        let c = EngineCompiler::new(root, dir, player.as_deref())?;
                        c.compile(&text, &name)?
                    }
                    Compiler::Native => {
                        let find = |rm: &mg_resman::ResMan, n: &str| {
                            let key = mg_resman::ResKey::parse(n, mg_core::ResType::MDL)?;
                            rm.get(&key).ok().map(|d| d.into_owned())
                        };
                        // The game's own files, for the compiled model of
                        // this name under the text being compiled.
                        let game = root.as_deref().and_then(|r| {
                            mg_resman::ResMan::for_game(&GameInstall::new(r, None, "en")).ok()
                        });
                        let lookup = |n: &str| find(lib.resman(), n);
                        let before = |n: &str| {
                            lookup(n)
                                .filter(|d| mg_mdl::is_binary(d))
                                .or_else(|| game.as_ref().and_then(|g| find(g, n)))
                        };
                        let out = mg_mdl::compile::compile_named(
                            text.as_bytes(),
                            &name,
                            &lookup,
                            &before,
                        )
                        .map_err(|e| anyhow!("{input}: {e}"))?;
                        for (line, note) in &out.notes {
                            eprintln!("{input}:{line}: {note}");
                        }
                        out.binary
                    }
                };
                let dir = out_dir(output.as_deref(), opened.path.as_deref(), Some("compiled"));
                let out = dir.join(format!("{name}.mdl"));
                write_new(&out, &binary, *force)?;
                eprintln!("{}", out.display());
            }
        }
        Cmd::Lint { inputs, notes, strict } => {
            let mut lib = library(&cli)?;
            let mut worst = mg_mdl::lint::Severity::Info;
            for input in inputs {
                let opened = lib.open_input(input)?;
                if mg_mdl::is_binary(&opened.data) {
                    eprintln!("{input}: compiled; nothing to check");
                    continue;
                }
                let text = String::from_utf8_lossy(&opened.data);
                for d in mg_mdl::lint::check(&text) {
                    if d.severity == mg_mdl::lint::Severity::Info && !notes {
                        continue;
                    }
                    worst = worst.max(d.severity);
                    let sev = format!("{:?}", d.severity).to_lowercase();
                    println!("{input}:{}: {sev}: {}", d.line + 1, d.message);
                }
            }
            if worst == mg_mdl::lint::Severity::Error {
                bail!("errors found");
            }
            if *strict && worst == mg_mdl::lint::Severity::Warning {
                bail!("warnings found");
            }
        }
    }
    Ok(())
}

impl ShotArgs {
    fn to_shot(&self, lib: &Library) -> Result<Shot> {
        let (w, h) = picture_size(&self.size)?;
        let background = self.background.as_deref().map(background_color).transpose()?;
        Ok(Shot {
            size: (w, h),
            time: self.time.max(0.0),
            fps: self.fps.clamp(1.0, 240.0),
            view: match self.view {
                ViewArg::Front => View::Front,
                ViewArg::Back => View::Back,
                ViewArg::Left => View::Left,
                ViewArg::Right => View::Right,
                ViewArg::Top => View::Top,
                ViewArg::Bottom => View::Bottom,
                ViewArg::ThreeQuarter => View::ThreeQuarter,
            },
            yaw: self.yaw,
            pitch: self.pitch,
            zoom: self.zoom,
            background,
            backdrop: match &self.background_texture {
                Some(s) => {
                    let fit = match self.background_fit {
                        FitArg::Stretch => mgv_stage::Fit::Stretch,
                        FitArg::Tile => mgv_stage::Fit::Tile,
                    };
                    let b = mgv_stage::Backdrop::load(lib.resman(), s, fit);
                    Some(b.map_err(|e| anyhow!("--background-texture: {e}"))?)
                }
                None => None,
            },
            transparent: self.transparent,
            sky: match &self.sky {
                Some(s) => {
                    use mgv_stage::sky::Time;
                    let time = match self.sky_time {
                        SkyTimeArg::Dawn => Time::Dawn,
                        SkyTimeArg::Day => Time::Day,
                        SkyTimeArg::Dusk => Time::Dusk,
                        SkyTimeArg::Night => Time::Night,
                    };
                    let model = mgv_stage::sky::resolve(lib, s, time);
                    Some(model.map_err(|e| anyhow!("--sky: {e}"))?)
                }
                None => None,
            },
            key_light: self.key_light.clamp(0.0, 1.0),
            plt_colors: self.plt_colors.as_deref().map(plt_colors).transpose()?,
            casters: self.casters,
            game_shaders: !self.no_game_shaders,
        })
    }
}

/// Opens an input and puts it on a stage with a GPU: a file, a resource,
/// or `appearance:ROW` (a creature by `appearance.2da` row).
fn staged(lib: &mut Library, input: &str, shot: &ShotArgs) -> Result<(Stage, Viewport, String)> {
    let gpu = mg_render::Gpu::headless().ok_or_else(|| anyhow!("no GPU adapter found"))?;
    let set = staged_on(&gpu, lib, input, shot, true)?;
    Ok((set.stage, Viewport::new(&gpu), set.name))
}

/// Frames as a moving picture in the format of `path`'s extension
/// (`mgv_stage::movie`).
fn write_movie(path: &Path, frames: &[mgv_stage::Rgba], shot: &Shot) -> Result<()> {
    check_movie(path, shot.transparent)?;
    let mut movie = mgv_stage::movie::Movie::create(path, shot.fps, mgv_stage::movie::FFMPEG)?;
    for f in frames {
        movie.push(f)?;
    }
    movie.finish()?;
    Ok(())
}

/// Whether a moving picture can be written at `path`, before anything is
/// drawn: its extension names a format, one with transparency where it
/// is asked for, and ffmpeg is there for MP4 and AVI.
fn check_movie(path: &Path, transparent: bool) -> Result<()> {
    use mgv_stage::movie::{FFMPEG, Format, Movie};
    let format = Format::of(path)?;
    if transparent && !format.has_alpha() {
        bail!(
            "--transparent: {} keeps no transparency; write .gif, .webp or .png",
            format.extension()
        );
    }
    if format.needs_ffmpeg() {
        // (Nothing is written before the first frame.)
        Movie::create(path, 1.0, FFMPEG)?;
    }
    Ok(())
}

/// What one run of `animate` covers: an input, its name in the files'
/// names, and how its camera is framed.
fn animate_items(
    lib: &mut Library,
    source: &str,
    limit: Option<usize>,
) -> Result<Vec<(String, String, mgv_gallery::Frame)>> {
    let prefixed = source.split_once(':').is_some_and(|(k, _)| k.len() > 1 && k != "appearance");
    let path = Path::new(source);
    let archive = path.is_file()
        && path.extension().is_some_and(|e| {
            ["hak", "mod", "erf", "nwm"]
                .contains(&e.to_string_lossy().to_ascii_lowercase().as_str())
        });
    let many = prefixed
        || source.contains(['*', '?'])
        || path.is_dir()
        || archive
        || mgv_gallery::Table::parse(source).is_some();
    if !many {
        return Ok(vec![(String::new(), source.to_string(), mgv_gallery::Frame::Subject)]);
    }
    let src = mgv_gallery::Source::parse(source)?;
    let mut items = mgv_gallery::select(lib, &src)?;
    if let Some(n) = limit {
        items.truncate(n);
    }
    if items.is_empty() {
        bail!("{source}: nothing to animate");
    }
    Ok(items.into_iter().map(|i| (i.id, i.what.input(), i.frame)).collect())
}

/// `mgv animate`: each item's moving pictures, written into `dir` as they
/// are drawn. An item that fails is said and the rest go on.
#[allow(clippy::too_many_arguments)]
fn animate(
    lib: &mut Library,
    source: &str,
    dir: &Path,
    format: &str,
    framing: FramingArg,
    limit: Option<usize>,
    shot: &ShotArgs,
) -> Result<Animated> {
    use mgv_stage::movie::Format;
    let format = Format::named(format)
        .map_err(|_| anyhow!("--format {format}: gif, webp, png (animated PNG), mp4 or avi"))?;
    check_movie(Path::new(&format!("x.{}", format.extension())), shot.transparent)?;
    let s = shot.to_shot(lib)?;
    let items = animate_items(lib, source, limit)?;
    std::fs::create_dir_all(dir).with_context(|| dir.display().to_string())?;
    let gpu = mg_render::Gpu::headless().ok_or_else(|| anyhow!("no GPU adapter found"))?;
    let mut vp = Viewport::new(&gpu);
    let mut run = Animated { format, fps: s.fps, written: Vec::new(), failed: Vec::new() };
    for (id, input, frame) in &items {
        match animate_one(lib, &gpu, &mut vp, input, id, frame, dir, format, framing, shot, &s) {
            Ok(done) => run.written.extend(done),
            Err(e) => {
                eprintln!("mgv: {input}: {e:#}");
                run.failed.push(input.clone());
            }
        }
    }
    shader_warnings(vp.shader_failures());
    Ok(run)
}

/// What a run of `animate` wrote, and the inputs that failed.
struct Animated {
    format: mgv_stage::movie::Format,
    fps: f32,
    written: Vec<Written>,
    failed: Vec<String>,
}

impl Animated {
    /// `animate --json`.
    fn json(&self) -> serde_json::Value {
        let files: Vec<_> = (self.written.iter())
            .map(|w| {
                serde_json::json!({ "file": w.path, "input": w.input, "animation": w.shows,
                                    "seconds": w.seconds, "frames": w.frames })
            })
            .collect();
        serde_json::json!({ "format": self.format.extension(), "fps": self.fps,
                            "files": files, "failed": self.failed })
    }
}

/// A file written by `animate`: what it shows (an animation's name,
/// `vfx` or `emitters`), its seconds and frames.
#[derive(Debug, Clone, PartialEq)]
struct Written {
    path: PathBuf,
    input: String,
    shows: String,
    seconds: f32,
    frames: usize,
}

/// One item's moving pictures: each animation (on a stage set up anew
/// for each, so each starts as `mgv render --anim` starts it), or the
/// effects' sequence, or the emitters. Each is drawn twice, once to find
/// where everything goes and once from a camera fitted to all of it.
#[allow(clippy::too_many_arguments)]
fn animate_one(
    lib: &mut Library,
    gpu: &mg_render::Gpu,
    vp: &mut Viewport,
    input: &str,
    id: &str,
    frame: &mgv_gallery::Frame,
    dir: &Path,
    format: mgv_stage::movie::Format,
    framing: FramingArg,
    shot: &ShotArgs,
    s: &Shot,
) -> Result<Vec<Written>> {
    use mgv_stage::animate::{animation_length, clip_each, corners, effect_length, emitter_life};
    let still = ShotArgs { anim: None, ..shot.clone() };
    let first = staged_on(gpu, lib, input, &still, true)?;
    let name = if id.is_empty() { first.name.clone() } else { id.to_string() };
    let base = first.stage.actors().first().map(|_| mgv_stage::ActorId(0));
    // What to draw: (the file's suffix, what it shows, the animation to
    // play, seconds of it, seconds to fill emitters first).
    let mut plays: Vec<(String, String, Option<String>, f32, f32)> = Vec::new();
    let effects: Vec<mgv_stage::ActorId> =
        first.effects.iter().flat_map(|e| e.actors.iter().copied()).collect();
    let emitters = emitter_life(&first.stage);
    if !shot.vfx.is_empty() {
        let length = effect_length(&first.stage, &effects);
        let (length, fill) = match (length > 0.0, emitters) {
            (true, _) => (length, 0.0),
            (false, Some(l)) => (l, l),
            (false, None) => bail!("its effects play nothing and have no emitters"),
        };
        let rows: Vec<String> = shot.vfx.iter().map(u32::to_string).collect();
        plays.push((format!("_vfx{}", rows.join("_")), "vfx".into(), None, length, fill));
    } else {
        let patterns: Vec<&str> =
            shot.anim.iter().flat_map(|a| a.split(',')).map(str::trim).collect();
        let names: Vec<String> = base
            .and_then(|b| first.stage.actor(b))
            .map(|a| a.animations.names().map(str::to_string).collect())
            .unwrap_or_default();
        let picked: Vec<&String> = names
            .iter()
            .filter(|n| patterns.is_empty() || patterns.iter().any(|p| mgv_gallery::matches(p, n)))
            .collect();
        if !patterns.is_empty() && picked.is_empty() {
            bail!("no animation matches {} (it has: {})", patterns.join(","), names.join(", "));
        }
        for p in patterns.iter().filter(|p| !names.iter().any(|n| mgv_gallery::matches(p, n))) {
            eprintln!("mgv: {input}: no animation matches {p}");
        }
        for n in picked {
            let length = base.and_then(|b| animation_length(&first.stage, b, n)).unwrap_or(0.0);
            if length <= 0.0 {
                continue;
            }
            // (With emitters, at least as long as a particle lives, after
            // as long to fill: in whole loops of the animation, which then
            // starts where it starts alone.)
            let (seconds, fill) = match emitters {
                Some(l) => (length.max(l), (l / length).ceil() * length),
                None => (length, 0.0),
            };
            plays.push((format!("_{n}"), n.clone(), Some(n.clone()), seconds, fill));
        }
        if plays.is_empty() {
            match emitters {
                Some(l) => plays.push((String::new(), "emitters".into(), None, l, l)),
                None => bail!("it has no animations and no emitters"),
            }
        }
    }
    drop(first);
    let mut out = Vec::new();
    for (suffix, what, anim, seconds, fill) in plays {
        let args = ShotArgs { anim: anim.clone(), ..shot.clone() };
        let at = Shot { time: s.time + fill, ..s.clone() };
        let count = mgv_stage::animate::frame_count(&at, seconds);
        let cam = match *frame {
            mgv_gallery::Frame::Camera(c) => c,
            mgv_gallery::Frame::Box(lo, hi) => {
                let set = staged_on(gpu, lib, input, &args, false)?;
                at.camera_on(set.stage.front, &corners(lo, hi))
            }
            mgv_gallery::Frame::Subject => {
                let mut set = staged_on(gpu, lib, input, &args, false)?;
                let fx: Vec<mgv_stage::ActorId> =
                    set.effects.iter().flat_map(|e| e.actors.iter().copied()).collect();
                let f = match framing {
                    FramingArg::Clip => headless::Framing::Clip,
                    FramingArg::Model => headless::Framing::Model,
                };
                let points = headless::clip_points(&mut set.stage, lib, &at, count, f, &fx);
                at.camera_on(set.stage.front, &points)
            }
        };
        let mut set = staged_on(gpu, lib, input, &args, false)?;
        let path = dir.join(format!("{name}{suffix}.{}", format.extension()));
        let mut movie = mgv_stage::movie::Movie::create(&path, at.fps, mgv_stage::movie::FFMPEG)?;
        clip_each(&mut set.stage, vp, lib, &at, count, &cam, |img| movie.push(&img))?;
        let path = movie.finish()?;
        out.push(Written { path, input: input.to_string(), shows: what, seconds, frames: count });
    }
    Ok(out)
}

/// A stage set up for a picture.
struct Staged {
    stage: Stage,
    name: String,
    /// The effects applied, with their actors.
    effects: Vec<mgv_stage::vfx::Applied>,
}

/// Sets up a stage on `gpu`: the input, its effects, its animation and
/// light. `tell`: say on standard error what could not be found (once, where
/// a clip sets the same stage up twice).
fn staged_on(
    gpu: &mg_render::Gpu,
    lib: &mut Library,
    input: &str,
    shot: &ShotArgs,
    tell: bool,
) -> Result<Staged> {
    let mut stage = Stage::new(gpu.clone());
    let (shown, name) = match input.strip_prefix("appearance:") {
        Some(row) => {
            let row: u16 = row.parse().map_err(|_| anyhow!("appearance:ROW takes a row number"))?;
            let look = mgv_stage::subject::CreatureLook::new(row);
            let shown = mgv_stage::subject::show_creature(&mut stage, lib, &look)?;
            (shown, format!("appearance_{row}"))
        }
        None => {
            let opened = lib.open_input(input)?;
            (mgv_stage::subject::show(&mut stage, lib, &opened)?, opened.name())
        }
    };
    let size = shown.size;
    let mut effects = Vec::new();
    for row in &shot.vfx {
        let effect = mgv_stage::vfx::row(lib, *row)
            .ok_or_else(|| anyhow!("visualeffects.2da has no row {row}"))?;
        let applied =
            mgv_stage::vfx::apply(&mut stage, lib, shown.base, shown.target, &effect, size)?;
        for m in applied.missing.iter().filter(|_| tell) {
            eprintln!("mgv: {}: model {m} not found", effect.label);
        }
        effects.push(applied);
    }
    for m in shown.missing.iter().filter(|_| tell) {
        eprintln!("mgv: {input}: model {m} not found");
    }
    shown.play_animation(&mut stage, shot.anim.as_deref()).map_err(|e| anyhow!("{input}: {e}"))?;
    stage.model_lights = !shot.no_model_lights;
    stage.lighting = lighting(lib, &shot.light, shot.fog)?;
    Ok(Staged { stage, name, effects })
}

/// What `clip --json` prints: the clip, its camera, and each effect's
/// facts for a page that plays it: whether it loops (a duration effect, as
/// long as it lasts) or plays once, its animations' lengths, the sounds it
/// names, and the programmed effects (`progfx.2da`) the viewer does not draw.
#[allow(clippy::too_many_arguments)]
fn clip_json(
    lib: &Library,
    set: &Staged,
    shot: &Shot,
    frames: usize,
    framing: FramingArg,
    cam: &mgv_stage::OrbitCamera,
    animation: &Option<PathBuf>,
    files: &[PathBuf],
) -> serde_json::Value {
    use serde_json::json;
    let effects: Vec<serde_json::Value> = set
        .effects
        .iter()
        .map(|a| {
            let e = &a.effect;
            // The longest of each animation among its models.
            let length = |anim: &str| {
                a.actors
                    .iter()
                    .filter_map(|id| set.stage.actor(*id))
                    .filter_map(|actor| actor.animations.find(anim))
                    .map(|x| x.length)
                    .fold(None, |m: Option<f32>, l| Some(m.map_or(l, |m| m.max(l))))
            };
            let progfx: Vec<serde_json::Value> = e
                .progfx
                .iter()
                .zip(["impact", "duration", "cessation"])
                .filter_map(|(row, when)| Some((mgv_stage::vfx::progfx(lib, (*row)?)?, when)))
                .map(|(p, when)| {
                    json!({ "when": when, "row": p.row, "label": p.label, "type": p.kind,
                            "sounds": p.sounds })
                })
                .collect();
            let [impact, duration, cessation] = &e.sounds;
            json!({
                "row": e.row,
                "label": e.label,
                "type": mgv_stage::vfx::kind_letter(e.kind).to_string(),
                // A duration effect lasts until it is removed, its
                // `duration` animation looping; the others play once.
                "loops": e.kind == mgv_stage::vfx::Kind::Duration,
                "models": a.actors.iter().filter_map(|id| set.stage.actor(*id))
                    .map(|actor| actor.name.clone()).collect::<Vec<_>>(),
                "missing_models": a.missing,
                "lengths": { "impact": length("impact"), "duration": length("duration"),
                             "cessation": length("cessation") },
                "sounds": { "impact": impact, "duration": duration, "cessation": cessation },
                "progfx": progfx,
            })
        })
        .collect();
    json!({
        "input": set.name,
        "frames": frames,
        "fps": shot.fps,
        "start": shot.time,
        "duration": frames as f32 / shot.fps,
        "size": [shot.size.0, shot.size.1],
        "framing": match framing { FramingArg::Clip => "clip", FramingArg::Model => "model" },
        "camera": { "yaw_degrees": cam.yaw.to_degrees(), "pitch_degrees": cam.pitch.to_degrees(),
                    "distance": cam.distance, "target": cam.target.to_array() },
        "animation": animation,
        "frame_files": files,
        "effects": effects,
    })
}

/// `studio` or `env:ROW[:night]`.
fn lighting(lib: &Library, spec: &str, fog: bool) -> Result<mgv_stage::Lighting> {
    if spec == "studio" {
        return Ok(mgv_stage::Lighting::studio());
    }
    let rest =
        spec.strip_prefix("env:").ok_or_else(|| anyhow!("--light: studio or env:ROW[:night]"))?;
    let (row, night) = match rest.strip_suffix(":night") {
        Some(r) => (r, true),
        None => (rest.strip_suffix(":day").unwrap_or(rest), false),
    };
    let envs = mgv_stage::lighting::environments(lib);
    let e = match row.parse::<usize>() {
        Ok(r) => envs.iter().find(|e| e.row == r),
        Err(_) => envs.iter().find(|e| e.label.eq_ignore_ascii_case(row)),
    }
    .ok_or_else(|| {
        let names: Vec<String> = envs.iter().map(|e| format!("{} {}", e.row, e.label)).collect();
        anyhow!("--light: no environment {row} (there are: {})", names.join(", "))
    })?;
    let settings = if night { e.night } else { e.day };
    Ok(mgv_stage::Lighting::area(&mgv_stage::lighting::AreaSettings { fog, ..settings }, lib))
}

/// Where outputs go: the given folder, else beside the input (in `sub`),
/// else the current folder.
fn out_dir(output: Option<&Path>, input: Option<&Path>, sub: Option<&str>) -> PathBuf {
    match (output, input.and_then(Path::parent)) {
        (Some(o), _) => o.to_path_buf(),
        (None, Some(p)) => sub.map_or_else(|| p.to_path_buf(), |s| p.join(s)),
        (None, None) => PathBuf::from("."),
    }
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

/// Writes a file, refusing to replace one unless `force`.
fn write_new(path: &Path, data: &[u8], force: bool) -> Result<()> {
    if path.exists() && !force {
        bail!("{}: exists (pass --force to replace it)", path.display());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, data).with_context(|| format!("writing {}", path.display()))
}

/// What a model holds.
fn info(lib: &Library, name: &str, m: &Model, data: &[u8]) -> serde_json::Value {
    use serde_json::json;
    let mut types = std::collections::BTreeMap::<&str, usize>::new();
    let (mut faces, mut vertices) = (0, 0);
    for n in &m.nodes {
        *types.entry(n.kind.type_name()).or_default() += 1;
        if let NodeKind::Mesh(mesh) = &n.kind {
            faces += mesh.faces.len();
            vertices += mesh.vertices.len();
        }
    }
    let (textures, missing) = textures(lib, m);
    let animations: Vec<serde_json::Value> = m
        .animations
        .iter()
        .map(|a| json!({ "name": a.name, "length": a.length, "events": a.events.len() }))
        .collect();
    let inherited: Vec<String> =
        mg_render::anim::animations(&std::sync::Arc::new(m.clone()), &|n| lib.model(n))
            .into_iter()
            .map(|(n, _)| n)
            .filter(|n| !m.animations.iter().any(|a| a.name.eq_ignore_ascii_case(n)))
            .collect();
    json!({
        "name": name,
        "internal_name": m.name,
        "format": if mg_mdl::is_binary(data) { "binary" } else { "ascii" },
        "classification": format!("{:?}", m.classification).to_lowercase(),
        "supermodel": m.supermodel,
        "animation_scale": m.animation_scale,
        "nodes": m.nodes.len(),
        "node_types": types,
        "faces": faces,
        "vertices": vertices,
        "textures": textures,
        "missing_textures": missing,
        "animations": animations,
        "inherited_animations": inherited,
    })
}

/// The textures the game loads to draw a model, and those of them found
/// nowhere (no MTR, image, PLT or TXI of the name): the toolset's walk
/// (`mg_preview::files`, as `mg model-files` and the Appearance Gallery
/// list them), started from the model as read, which a file opened from
/// disk need not be under its name in the load order. With its own
/// textures come its emitters' chunk models' and those its materials and
/// TXI files name; never its supermodels' (the engine draws none of a
/// supermodel's meshes), never `standardmaterial`.
fn textures(lib: &Library, m: &Model) -> (BTreeSet<String>, Vec<String>) {
    let mut g = mg_preview::files::Gatherer::new(lib.resman());
    g.add_read_model(m);
    let names = g.texture_names();
    let missing = names.iter().filter(|(_, missing)| *missing).map(|(n, _)| n.clone()).collect();
    (names.into_iter().map(|(n, _)| n).collect(), missing)
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use mgv_library::Library;

    use std::path::Path;

    use super::{Cli, Cmd, FramingArg, animate, animate_items, plt_colors, textures};

    /// A door: a mesh with a 3D tool's default material, one with a
    /// texture found nowhere, and an emitter whose chunk model is drawn
    /// with a texture of its own.
    const DOOR: &str = "newmodel door\nsetsupermodel door NULL\nclassification door\n\
        beginmodelgeom door\nnode dummy door\n  parent NULL\nendnode\n\
        node trimesh slab\n  parent door\n  bitmap StandardMaterial\n  verts 3\n\
          0 0 0\n    1 0 0\n    0 0 1\n  faces 1\n    0 1 2 1 0 0 0 0\nendnode\n\
        node trimesh hinge\n  parent door\n  bitmap scr_zgone\n  verts 3\n\
          0 0 0\n    1 0 0\n    0 0 1\n  faces 1\n    0 1 2 1 0 0 0 0\nendnode\n\
        node trimesh frame\n  parent door\n  bitmap scr_gone\n  verts 3\n\
          0 0 0\n    1 0 0\n    0 0 1\n  faces 1\n    0 1 2 1 0 0 0 0\nendnode\n\
        node emitter debris\n  parent door\n  update Explosion\n  render Normal\n\
          blend Normal\n  texture scr_puff\n  chunkName scr_chunk\n  xgrid 1\n  ygrid 1\n\
        endnode\nendmodelgeom door\ndonemodel door\n";

    /// The chunk the door's emitter throws.
    const CHUNK: &str = "newmodel scr_chunk\nsetsupermodel scr_chunk NULL\n\
        classification effect\nbeginmodelgeom scr_chunk\n\
        node trimesh scr_chunk\n  parent NULL\n  bitmap scr_rock\n  verts 3\n\
          0 0 0\n    1 0 0\n    0 0 1\n  faces 1\n    0 1 2 1 0 0 0 0\nendnode\n\
        endmodelgeom scr_chunk\ndonemodel scr_chunk\n";

    /// `mgv info`'s textures are the toolset's walk from the model as read
    /// (a file whose name is no resource name, too): its emitter's chunk
    /// model's, never `standardmaterial`, and what is found nowhere still
    /// said missing.
    #[test]
    fn info_s_textures_follow_chunks_and_skip_the_default_material() {
        let dir = std::env::temp_dir().join(format!("mgv-info-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let tga = [0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1, 0, 24, 0, 0, 0, 0];
        for (name, data) in [
            ("a_door_named_past_sixteen.mdl", DOOR.as_bytes()),
            ("scr_chunk.mdl", CHUNK.as_bytes()),
            ("scr_rock.tga", &tga[..]),
            ("scr_puff.tga", &tga[..]),
        ] {
            std::fs::write(dir.join(name), data).unwrap();
        }
        let mut lib = mgv_library::Library::open(None).unwrap();
        let path = dir.join("a_door_named_past_sixteen.mdl");
        let opened = lib.open_input(path.to_str().unwrap()).unwrap();
        let model = mg_mdl::Model::read(&opened.data).unwrap();
        let (names, missing) = textures(&lib, &model);
        let names: Vec<String> = names.into_iter().collect();
        assert_eq!(names, ["scr_gone", "scr_puff", "scr_rock", "scr_zgone"]);
        assert_eq!(missing, ["scr_gone", "scr_zgone"], "sorted, not in the order met");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A model with two animations, `rise` (1 s) and `sway` (0.5 s).
    const WALKER: &str = "newmodel walker\nsetsupermodel walker NULL\nclassification character\n\
        beginmodelgeom walker\nnode dummy walker\n  parent NULL\nendnode\n\
        node trimesh tri\n  parent walker\n  diffuse 1 1 1\n  verts 3\n    0 0 0\n    1 0 0\n    0 1 0\n\
          faces 1\n    0 1 2 1 0 0 0 0\nendnode\nendmodelgeom walker\n\
        newanim rise walker\n  length 1\n  transtime 0\n  node dummy walker\n    parent NULL\n  endnode\n\
          node trimesh tri\n    parent walker\n    positionkey\n      0 0 0 0\n      1 0 0 1\n    endlist\n  endnode\n\
        doneanim rise walker\n\
        newanim sway walker\n  length 0.5\n  transtime 0\n  node dummy walker\n    parent NULL\n  endnode\n\
          node trimesh tri\n    parent walker\n    orientationkey\n      0 0 0 1 0\n      0.5 0 0 1 1.57\n    endlist\n  endnode\n\
        doneanim sway walker\n\
        donemodel walker\n";

    #[test]
    fn sheet_size_is_per_tile() {
        let size = |command, extra: &[&str]| {
            let mut args = vec!["mgv", command, "walker", "-o", "out"];
            args.extend(extra);
            match Cli::try_parse_from(args).unwrap().cmd {
                Cmd::Sheet { shot, .. } | Cmd::Render { shot, .. } => shot.size,
                _ => unreachable!(),
            }
        };
        assert_eq!(size("sheet", &[]), "320x320");
        assert_eq!(size("sheet", &["--size", "512x512"]), "512x512");
        assert_eq!(size("render", &[]), "512x512");
    }

    /// A loose model turns in place during sway. Changing only the animation
    /// must also invalidate the gallery's previous picture.
    #[test]
    fn sheet_and_gallery_match_render_at_the_requested_pose() {
        mg_testkit::gpu::hold();
        if mg_render::Gpu::headless().is_none() {
            eprintln!("skipped: no GPU adapter");
            return;
        }
        let dir = mg_testkit::scratch_dir("mgv_batch_pose");
        let model = dir.join("walker.mdl");
        std::fs::write(&model, WALKER).unwrap();
        let draw = |command: &str, anim: &str, extra: &[&str]| {
            let gallery = command == "gallery";
            let input = if gallery { &dir } else { &model };
            let output =
                dir.join(if gallery { "gallery".into() } else { format!("{command}.png") });
            let mut args =
                vec!["mgv", command, input.to_str().unwrap(), "-o", output.to_str().unwrap()];
            args.extend(["--no-game", "--no-user-dir", "--no-game-shaders"]);
            args.extend(["--anim", anim, "--time", "0.25", "--size", "96x96"]);
            args.extend(extra);
            super::run(Cli::try_parse_from(args).unwrap()).unwrap();
            std::fs::read(if gallery { output.join("images/walker.png") } else { output }).unwrap()
        };
        let still = draw("render", "sway", &[]);
        assert!(draw("sheet", "sway", &["--no-labels"]) == still, "one tile matches render");
        assert!(draw("gallery", "rise", &[]) != still, "the poses differ");
        assert!(draw("gallery", "sway", &[]) == still, "gallery changed pose");
        assert!(draw("gallery", "sway", &["--verify-cache"]) == still, "verified the pose");
    }

    /// `mgv animate`: a file per animation, named for it, as many frames
    /// as it lasts; `--anim` picks by pattern; an item of a list that
    /// fails is said and the others are written; the format by name, and
    /// no transparency where it keeps none.
    #[test]
    fn animate_writes_a_file_per_animation() {
        mg_testkit::gpu::hold();
        if mg_render::Gpu::headless().is_none() {
            eprintln!("skipped: no GPU adapter");
            return;
        }
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-output/animate");
        let _ = std::fs::remove_dir_all(&dir);
        let models = dir.join("models");
        std::fs::create_dir_all(&models).unwrap();
        std::fs::write(models.join("walker.mdl"), WALKER).unwrap();
        let mut lib = Library::open(None).unwrap();
        lib.add_folder(&models);
        let args = |extra: &[&str]| {
            let mut a = vec!["mgv", "animate", "walker", "--size", "32x32", "--fps", "10"];
            a.extend(extra);
            let cli = Cli::try_parse_from(a).unwrap();
            let Cmd::Animate { shot, .. } = cli.cmd else { panic!("not animate") };
            shot
        };
        let out = dir.join("gif");
        let run =
            animate(&mut lib, "walker", &out, "gif", FramingArg::Clip, None, &args(&[])).unwrap();
        let got: Vec<(String, usize)> = (run.written.iter())
            .map(|w| (w.path.file_name().unwrap().to_string_lossy().into_owned(), w.frames))
            .collect();
        assert_eq!(got, [("walker_rise.gif".into(), 10), ("walker_sway.gif".into(), 5)]);
        assert!(run.written.iter().all(|w| w.path.is_file()));
        assert_eq!(run.json()["files"][1]["animation"], "sway");
        let webp = dir.join("webp");
        let run = animate(
            &mut lib,
            "walker",
            &webp,
            "WebP",
            FramingArg::Clip,
            None,
            &args(&["--anim", "s*"]),
        )
        .unwrap();
        assert_eq!(run.written.len(), 1);
        assert_eq!(run.written[0].path, webp.join("walker_sway.webp"));
        // A list: the model, and one that is not there.
        let list = dir.join("list.txt");
        std::fs::write(&list, "walker\nnonesuch\n").unwrap();
        let source = format!("list:{}", list.display());
        let run = animate(
            &mut lib,
            &source,
            &dir.join("list"),
            "png",
            FramingArg::Clip,
            None,
            &args(&[]),
        )
        .unwrap();
        assert_eq!(run.failed, ["nonesuch"]);
        assert_eq!(run.written.len(), 2, "the model's files are written");
        let e = animate(&mut lib, "walker", &out, "jpg", FramingArg::Clip, None, &args(&[]));
        assert!(e.err().unwrap().to_string().contains("gif, webp, png"));
        let e = animate(
            &mut lib,
            "walker",
            &out,
            "avi",
            FramingArg::Clip,
            None,
            &args(&["--transparent"]),
        );
        assert!(e.err().unwrap().to_string().contains("no transparency"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The game's own: an effect's file lasts its whole sequence (the
    /// sequence's length, at the frames a second asked for), a campfire's
    /// animations at least as long as its flames live.
    #[test]
    fn animate_takes_lengths_from_the_game_s_models() {
        let root = mg_testkit::corpus!();
        mg_testkit::gpu::hold();
        if mg_render::Gpu::headless().is_none() {
            return;
        }
        let dir =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-output/animate-game");
        let _ = std::fs::remove_dir_all(&dir);
        let mut lib = Library::open(Some(mg_resman::GameInstall::new(root, None, "en"))).unwrap();
        let args = |extra: &[&str]| {
            let mut a = vec!["mgv", "animate", "x", "--size", "48x48", "--fps", "10"];
            a.extend(extra);
            let Cmd::Animate { shot, .. } = Cli::try_parse_from(a).unwrap().cmd else { panic!() };
            shot
        };
        // (visualeffects.2da row 4: a duration effect on the target.)
        let fx = args(&["--vfx", "4"]);
        let run = animate(&mut lib, "c_ghast", &dir, "gif", FramingArg::Clip, None, &fx).unwrap();
        assert_eq!(run.written.len(), 1);
        let w = &run.written[0];
        assert_eq!(w.path, dir.join("c_ghast_vfx4.gif"));
        assert!(w.seconds > 0.0 && w.frames == (w.seconds * 10.0).round() as usize, "{w:?}");
        let fire = args(&["--anim", "on"]);
        let run =
            animate(&mut lib, "plc_campfr", &dir, "webp", FramingArg::Clip, None, &fire).unwrap();
        let w = &run.written[0];
        assert_eq!(w.path, dir.join("plc_campfr_on.webp"));
        assert!(w.seconds >= 0.5, "as long as its flames live: {w:?}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// What `animate` takes as many items, and as one.
    #[test]
    fn animate_takes_one_or_many() {
        let mut lib = Library::open(None).unwrap();
        let one = animate_items(&mut lib, "plc_a01", None).unwrap();
        assert_eq!(one, [(String::new(), "plc_a01".to_string(), mgv_gallery::Frame::Subject)]);
        for single in ["nw_chicken.utc", "appearance:6", "c_ghast.mdl"] {
            assert_eq!(animate_items(&mut lib, single, None).unwrap().len(), 1, "{single}");
        }
        // (Many: a list, a pattern; with no game, a pattern finds nothing.)
        assert!(animate_items(&mut lib, "plc_*", None).is_err());
        assert!(animate_items(&mut lib, "list:/nonexistent/list.txt", None).is_err());
    }

    /// The stock door `dwc_gen_02` lists what the toolset's Appearance
    /// Gallery and `mg model-files` list for it: `plc_rck` from its
    /// emitter's chunk model, no `standardmaterial`. Other stock models
    /// (a placeable, a tile with a TXI's texture, a PLT body part, a
    /// creature with its supermodel) list the same as the toolset too.
    #[test]
    fn info_lists_the_toolset_s_textures() {
        let root = mg_testkit::corpus!();
        let install = mg_resman::GameInstall::new(root, None, "en");
        let lib = mgv_library::Library::open(Some(install)).unwrap();
        let listed = |name: &str| {
            let model = lib.model(name).expect("a base-game model");
            let (names, missing) = textures(&lib, &model);
            let preview = mg_preview::Preview::model(name);
            let walk = mg_preview::files::textures(lib.game(), &preview).textures;
            let walked: std::collections::BTreeSet<String> =
                walk.iter().map(|t| t.name.clone()).collect();
            let walk_missing: Vec<String> =
                walk.iter().filter(|t| t.missing).map(|t| t.name.clone()).collect();
            assert_eq!((&names, &missing), (&walked, &walk_missing), "{name}");
            (names, missing)
        };
        for name in ["plc_a01", "tdm01_a01_01", "pmh0_chest001", "c_drggreen"] {
            assert!(!listed(name).0.is_empty(), "{name}");
        }
        let (names, missing) = listed("dwc_gen_02");
        assert!(names.contains("plc_rck"), "{names:?}");
        assert!(!names.contains(mg_preview::files::DEFAULT_MATERIAL), "{names:?}");
        assert_eq!(missing, ["fxpa_cloud02"]);
        // A creature's supermodel chain (c_ghast's animations come from
        // c_ghoul, c_ghoul's from a_ba) gives none of its textures: 0.7.0
        // listed c_ghoul's and a_ba's too, most of them in no game file.
        let (names, missing) = listed("c_ghast");
        assert_eq!(names.into_iter().collect::<Vec<_>>(), ["c_ghast"]);
        assert!(missing.is_empty(), "{missing:?}");
    }

    #[test]
    fn the_game_s_shaders_unless_switched_off() {
        let shot = |args: &[&str]| {
            let cli = Cli::try_parse_from(args).unwrap();
            let Cmd::Render { shot, .. } = &cli.cmd else { panic!("not render") };
            shot.to_shot(&Library::open(None).unwrap()).unwrap().game_shaders
        };
        assert!(shot(&["mgv", "render", "plc_a01"]));
        assert!(!shot(&["mgv", "render", "plc_a01", "--no-game-shaders"]));
    }

    #[test]
    fn a_clip_s_arguments() {
        let cli = Cli::try_parse_from([
            "mgv",
            "clip",
            "nw_bandit001.utc",
            "--vfx",
            "10752",
            "--duration",
            "2",
            "--fps",
            "12",
            "--frame",
            "model",
            "--frames",
            "out",
        ])
        .unwrap();
        let Cmd::Clip { duration, shot, frames, .. } = &cli.cmd else { panic!("not clip") };
        let s = shot.to_shot(&Library::open(None).unwrap()).unwrap();
        assert_eq!(((duration * s.fps).round() as usize, shot.vfx.as_slice()), (24, &[10752][..]));
        assert_eq!(frames.as_deref(), Some(std::path::Path::new("out")));
    }

    /// `--background-texture` reads a file (or a texture by name) and
    /// `--background-fit` how it fills the picture; one not found fails.
    #[test]
    fn a_background_texture_s_arguments() {
        let lib = Library::open(None).unwrap();
        let dir = std::env::temp_dir().join(format!("mgv-bg-args-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("stone.tga");
        // (An uncompressed 32-bit TGA, 2 by 1: red, blue; stored BGRA.)
        let mut tga = vec![0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 1, 0, 32, 8];
        tga.extend([0, 0, 255, 255, 255, 0, 0, 255]);
        std::fs::write(&file, tga).unwrap();
        let shot = |extra: &[&str]| {
            let mut args = vec!["mgv", "render", "plc_a01"];
            args.extend(extra);
            let cli = Cli::try_parse_from(args).unwrap();
            let Cmd::Render { shot, .. } = &cli.cmd else { panic!("not render") };
            shot.to_shot(&lib)
        };
        let f = file.to_str().unwrap();
        let b = shot(&["--background-texture", f, "--background-fit", "tile"]).unwrap();
        let b = b.backdrop.unwrap();
        assert_eq!((b.image.width, b.image.height, b.fit), (2, 1, mgv_stage::Fit::Tile));
        assert_eq!(&b.image.data[..4], &[255, 0, 0, 255]);
        let b = shot(&["--background-texture", f]).unwrap().backdrop.unwrap();
        assert_eq!(b.fit, mgv_stage::Fit::Stretch, "stretched by default");
        assert!(shot(&[]).unwrap().backdrop.is_none());
        let e = shot(&["--background-texture", "no_such_tex"]).unwrap_err().to_string();
        assert!(e.starts_with("--background-texture: no_such_tex"), "{e}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// `mgv area` looks straight down with north up, leaves the fading
    /// parts out and the objects too unless asked; night or day is the
    /// area's own unless one is asked for, and not both.
    #[test]
    fn map_writes_a_module_s_graph() {
        let root = mg_testkit::corpus!();
        let module = root.join("data/nwm/Chapter2.nwm");
        if !module.is_file() {
            eprintln!("skipped: no {}", module.display());
            return;
        }
        let out = mg_testkit::scratch_dir("mgv_map_graph");
        let (root, m, o) =
            (root.to_str().unwrap(), module.to_str().unwrap(), out.to_str().unwrap());
        let parse = |extra: &[&str]| {
            let mut args = vec!["mgv", "--root", root, "--no-user-dir", "map", m, "-o", o];
            args.extend(extra);
            Cli::try_parse_from(args).unwrap()
        };
        super::run(parse(&["--graph-only"])).unwrap();
        let graph: serde_json::Value =
            serde_json::from_slice(&std::fs::read(out.join("graph.json")).unwrap()).unwrap();
        assert_eq!(graph["counts"]["areas"], 79);
        assert_eq!(graph["entry"], "a08_barracks");
        assert!(Cli::try_parse_from(["mgv", "map", "x.mod"]).is_err(), "-o is required");
    }

    #[test]
    fn area_s_arguments() {
        let shot = |extra: &[&str]| {
            let mut args = vec!["mgv", "area", "x.mod", "a1"];
            args.extend(extra);
            let cli = Cli::try_parse_from(args)?;
            let Cmd::Area { shot, .. } = &cli.cmd else { panic!("not area") };
            Ok::<_, clap::Error>(shot.to_shot().unwrap())
        };
        let a = shot(&[]).unwrap();
        assert_eq!(
            (a.shot.yaw, a.shot.pitch, a.shot.size),
            (Some(-90.0), Some(90.0), (1024, 1024))
        );
        assert!(a.fade && !a.objects && !a.fog && !a.even_light);
        assert_eq!(a.exposure, 0.0, "true to the game");
        let lit = shot(&["--even-light", "--exposure", "-1.5"]).unwrap();
        assert!(lit.even_light);
        assert_eq!(lit.exposure, -1.5);
        assert_eq!(shot(&["--exposure", "20"]).unwrap().exposure, 8.0, "kept to 8 stops");
        assert_eq!(a.night, None);
        assert_eq!(shot(&["--night"]).unwrap().night, Some(true));
        assert_eq!(shot(&["--day"]).unwrap().night, Some(false));
        assert!(shot(&["--night", "--day"]).is_err(), "one or the other");
        let b = shot(&["--objects", "--no-fade", "--yaw", "-60", "--pitch", "55"]).unwrap();
        assert!(b.objects && !b.fade);
        assert_eq!((b.shot.yaw, b.shot.pitch), (Some(-60.0), Some(55.0)));
    }

    /// A shipped module's area is drawn whole (every tile's model loaded,
    /// the picture not one color), the same picture each time, its door
    /// and placeables added with `--objects` in one camera; an area the
    /// module lacks is an error that names it.
    #[test]
    fn a_shipped_module_s_area_is_drawn_whole() {
        let root = mg_testkit::corpus!();
        let module = root.join("data/nwm/Chapter1.nwm");
        if !module.is_file() {
            eprintln!("skipped: no {}", module.display());
            return;
        }
        mg_testkit::gpu::hold();
        if mg_render::Gpu::headless().is_none() {
            return;
        }
        let draw = |area: &str, extra: &[&str]| {
            let root = root.to_str().unwrap();
            let mut args =
                vec!["mgv", "--root", root, "--no-user-dir", "area", "x", area, "--size", "96x96"];
            args.extend(extra);
            let cli = Cli::try_parse_from(args).unwrap();
            let Cmd::Area { shot, .. } = &cli.cmd else { panic!("not area") };
            super::area_picture(&cli, &module, area, shot)
        };
        let a = draw("prisonmainfloor", &[]).unwrap();
        assert!(a.tiles > 0);
        assert_eq!(a.failed_tiles, 0, "every tile's model loaded");
        assert_eq!(a.objects, 0);
        let first = &a.picture.data[..4];
        assert!(a.picture.data.chunks(4).any(|p| p != first), "not one color");
        assert_eq!(draw("prisonmainfloor", &[]).unwrap().picture, a.picture, "the same each time");
        // Pitched, what the tiles show fills the picture across its
        // longer side and stands in its middle.
        let pitched = draw("prisonmainfloor", &["--pitch", "55", "--yaw", "-60"]).unwrap();
        let (x0, y0, x1, y1) = mgv_stage::area::shown_box(&pitched.picture, [0, 0, 0]).unwrap();
        let fill = ((x1 - x0) / 2.0).max((y1 - y0) / 2.0);
        assert!(fill > 0.85, "fills the picture: {fill}");
        assert!(((x0 + x1) / 2.0).abs() < 0.1 && ((y0 + y1) / 2.0).abs() < 0.1, "centered");
        let with = draw("prisonmainfloor", &["--objects"]).unwrap();
        assert!(with.objects > 0);
        assert_ne!(with.picture, a.picture);
        let e = draw("no_such_area", &[]).unwrap_err().to_string();
        assert!(e.contains("no_such_area"), "{e}");
    }

    /// A builder's project (`MG_TDOD`), its haks found in the user's hak
    /// folder as the game finds them: the first areas of its area list
    /// drawn with every tile's model. (Read only; skipped unset.)
    #[test]
    fn a_builder_s_areas_are_drawn_whole() {
        let Some(project) = mg_testkit::builder_project() else { return };
        let root = mg_testkit::corpus!();
        mg_testkit::gpu::hold();
        if mg_render::Gpu::headless().is_none() {
            return;
        }
        let Some(user) = mg_resman::default_user_dir() else { return };
        let module = mg_module::Module::open(project).unwrap();
        let areas = module.areas().unwrap();
        assert!(!areas.is_empty());
        for area in areas.iter().take(3) {
            let name = area.to_string();
            let (root, user) = (root.to_str().unwrap(), user.to_str().unwrap());
            let args =
                ["mgv", "--root", root, "--user-dir", user, "area", "x", &name, "--size", "96x96"];
            let cli = Cli::try_parse_from(args).unwrap();
            let Cmd::Area { shot, .. } = &cli.cmd else { panic!("not area") };
            let a = super::area_picture(&cli, project, &name, shot).unwrap();
            assert_eq!(a.failed_tiles, 0, "{name}: every tile's model loaded");
        }
    }

    /// `--transparent` asks for a picture with transparency, and not with a
    /// background texture; `--background` takes the key colors by name.
    #[test]
    fn transparency_and_key_colors() {
        let lib = Library::open(None).unwrap();
        let shot = |extra: &[&str]| {
            let mut args = vec!["mgv", "render", "plc_a01"];
            args.extend(extra);
            let cli = Cli::try_parse_from(args)?;
            let Cmd::Render { shot, .. } = &cli.cmd else { panic!("not render") };
            Ok::<_, clap::Error>(shot.to_shot(&lib).unwrap())
        };
        assert!(shot(&["--transparent"]).unwrap().transparent);
        assert!(!shot(&[]).unwrap().transparent);
        assert!(shot(&["--transparent", "--background-texture", "x"]).is_err(), "one or the other");
        assert_eq!(shot(&["--background", "Magenta"]).unwrap().background, Some([1.0, 0.0, 1.0]));
        assert_eq!(shot(&["--background", "green"]).unwrap().background, Some([0.0, 1.0, 0.0]));
        assert_eq!(shot(&["--background", "0,0,1"]).unwrap().background, Some([0.0, 0.0, 1.0]));
    }

    /// `--sky` takes a model by name (a skyboxes.2da row needs the game's
    /// table: the stage's corpus tests), lower case; it is one or the
    /// other with transparency and a background texture, and
    /// `--sky-time` goes with it.
    #[test]
    fn a_sky_s_arguments() {
        let dir = std::env::temp_dir().join(format!("mgv-sky-args-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mdl = "newmodel mysky\nsetsupermodel mysky NULL\nclassification effect\n\
                   beginmodelgeom mysky\nnode dummy mysky\n  parent NULL\nendnode\n\
                   endmodelgeom mysky\ndonemodel mysky\n";
        std::fs::write(dir.join("mysky.mdl"), mdl).unwrap();
        let mut lib = Library::open(None).unwrap();
        lib.add_folder(&dir);
        let shot = |extra: &[&str]| {
            let mut args = vec!["mgv", "render", "plc_a01"];
            args.extend(extra);
            let cli = Cli::try_parse_from(args).map_err(|e| e.to_string())?;
            let Cmd::Render { shot, .. } = &cli.cmd else { panic!("not render") };
            shot.to_shot(&lib).map_err(|e| e.to_string())
        };
        assert_eq!(shot(&["--sky", "MySky"]).unwrap().sky.as_deref(), Some("mysky"));
        assert_eq!(shot(&[]).unwrap().sky, None);
        let e = shot(&["--sky", "nonesuch"]).unwrap_err();
        assert!(e.contains("--sky") && e.contains("nonesuch"), "{e}");
        assert!(shot(&["--sky", "mysky", "--transparent"]).is_err(), "one or the other");
        assert!(shot(&["--sky", "mysky", "--background-texture", "x"]).is_err());
        assert!(shot(&["--sky-time", "night"]).is_err(), "a time of day of a sky");
        assert!(shot(&["--sky", "mysky", "--sky-time", "dusk"]).is_ok());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn plt_colors_by_layer_or_in_order() {
        assert_eq!(plt_colors("metal1=40, Leather1=12").unwrap(), [0, 0, 40, 0, 0, 0, 12, 0, 0, 0]);
        assert_eq!(plt_colors("1,2,3,4,5,6,7,8,9,175").unwrap(), [1, 2, 3, 4, 5, 6, 7, 8, 9, 175]);
        for bad in ["1,2,3", "metal1=176", "steel=1", "metal1", "skin=1,2"] {
            assert!(plt_colors(bad).is_err(), "{bad}");
        }
    }
}
