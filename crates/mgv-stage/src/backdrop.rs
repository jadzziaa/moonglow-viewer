//! A picture behind the stage in place of its background color: a texture
//! of the load order or a picture file, stretched over the view or tiled
//! at its own size.
//!
//! The stage is drawn twice, on black and on mid-gray (its ground in the
//! same color, so that only its shadow shows). Where a pixel is the same
//! in both, the stage covers it whole; where it goes from black to the
//! gray, the stage does not cover it at all. So each pixel's coverage is 1
//! less the difference (as a share of the gray), and the black drawing is
//! the stage's own color already multiplied by it. The gray is mid-gray,
//! not white, so that light added over it (an effect's glow) is not cut
//! off at white, and the difference is taken from the channel that grew
//! most, the one least cut off. The picture goes under as `color + (1 - coverage) *
//! picture`: edges smoothed by multisampling, see-through meshes, added
//! light (an effect's glow) and the shadow on the ground all show over it
//! as they would over a color, with no change to the renderer.
//!
//! With nothing under it ([`Under::Nothing`]) the same two drawings give a
//! picture with transparency: the coverage is its alpha, and the color the
//! drawing on black divided by it. Light added where nothing covers (a
//! glow in the air) has no coverage, so it takes an alpha as high as its
//! brightest channel: over black it is the same as drawn, and over another
//! color it lays its light over it rather than adding it.

use std::path::Path;
use std::sync::Arc;

use mg_core::ResType;
use mg_image::Rgba;
use mg_render::{Assets, Gpu};
use wgpu::util::DeviceExt;

use crate::render::FORMAT;

/// How the picture fills the view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Fit {
    /// Stretched over the whole view, whatever its shape.
    #[default]
    Stretch,
    /// At its own size in pixels, repeated from the view's top left.
    Tile,
}

/// The picture behind the stage.
#[derive(Clone, PartialEq)]
pub struct Backdrop {
    /// What it was read from: a texture's name or a file's path.
    pub name: String,
    /// The picture, rows top first.
    pub image: Arc<Rgba>,
    pub fit: Fit,
    /// A digest of the picture's pixels, which its `Debug` shows (a
    /// gallery's pictures are kept by what their shot prints).
    digest: u64,
}

impl std::fmt::Debug for Backdrop {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Backdrop")
            .field("name", &self.name)
            .field("size", &(self.image.width, self.image.height))
            .field("fit", &self.fit)
            .field("digest", &format_args!("{:016x}", self.digest))
            .finish()
    }
}

/// The key colors a background can be for cutting the model out by color
/// (chroma key) in another program: pure green, blue and magenta, which
/// the game's textures seldom use.
pub const KEY_COLORS: [(&str, [f32; 3]); 3] =
    [("Green", [0.0, 1.0, 0.0]), ("Blue", [0.0, 0.0, 1.0]), ("Magenta", [1.0, 0.0, 1.0])];

/// What goes under the stage drawn on black and on mid-gray.
#[derive(Debug, Clone, Copy)]
pub enum Under<'a> {
    /// A picture.
    Picture(&'a Backdrop),
    /// Nothing: the picture made has transparency.
    Nothing,
}

/// The colors the stage is drawn on for its coverage: black, then
/// mid-gray (128 of 255, as stored).
pub const ON_BLACK: [f32; 3] = [0.0; 3];
pub const ON_GRAY: [f32; 3] = [GRAY; 3];
const GRAY: f32 = 128.0 / 255.0;

/// The largest picture read, in pixels (a 8192 by 8192 texture).
const MAX_PIXELS: u64 = 8192 * 8192;

impl Backdrop {
    /// A backdrop of `image` (rows top first), read from `name`.
    pub fn new(name: impl Into<String>, image: Arc<Rgba>, fit: Fit) -> Backdrop {
        // (FNV-1a over the size and pixels.)
        let mut digest: u64 = 0xcbf2_9ce4_8422_2325;
        let size = [image.width.to_le_bytes(), image.height.to_le_bytes()];
        for byte in size.iter().flatten().chain(&image.data) {
            digest = (digest ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
        }
        Backdrop { name: name.into(), image, fit, digest }
    }

    /// The picture `source` names: a picture file (TGA, DDS or PNG) where
    /// one is there, else a texture of the load order by its name (with or
    /// without `.tga` or `.dds`), as a model would name it.
    pub fn load(assets: &dyn Assets, source: &str, fit: Fit) -> Result<Backdrop, String> {
        let source = source.trim();
        if source.is_empty() {
            return Err("no texture named".into());
        }
        let path = Path::new(source);
        let image = if path.is_file() {
            read_file(path)?
        } else {
            let name = texture_name(source);
            let t = assets
                .texture(&name)
                .ok_or_else(|| format!("{source}: no such file, and no texture {name}"))?;
            t.texture.to_rgba()
        };
        if image.width == 0 || image.height == 0 {
            return Err(format!("{source}: the picture is empty"));
        }
        Ok(Backdrop::new(source, Arc::new(image.top_down()), fit))
    }
}

/// A texture's name as the load order knows it: lower case, without the
/// `.tga` or `.dds` a file name has.
fn texture_name(source: &str) -> String {
    let lower = source.to_ascii_lowercase();
    let cut = [".tga", ".dds", ".png"].iter().find_map(|e| lower.strip_suffix(e));
    cut.unwrap_or(&lower).to_string()
}

/// A picture file: TGA, DDS or PNG by its extension (rows bottom first).
fn read_file(path: &Path) -> Result<Rgba, String> {
    let shown = path.display();
    let data = std::fs::read(path).map_err(|e| format!("{shown}: {e}"))?;
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let image = match ext.as_str() {
        "tga" => mg_image::read(ResType::TGA, &data).map(|t| t.to_rgba()),
        "dds" => mg_image::read(ResType::DDS, &data).map(|t| t.to_rgba()),
        "png" => mg_image::png::read_picture(&data, MAX_PIXELS),
        _ => return Err(format!("{shown}: not a TGA, DDS or PNG picture")),
    };
    let image = image.map_err(|e| format!("{shown}: {e}"))?;
    if u64::from(image.width) * u64::from(image.height) > MAX_PIXELS {
        return Err(format!("{shown}: larger than 8192 by 8192 pixels"));
    }
    Ok(image)
}

/// A pixel's coverage from the stage drawn on black and on mid-gray.
pub fn coverage(black: [u8; 3], gray: [u8; 3]) -> f32 {
    let f = |v: u8| f32::from(v) / 255.0;
    let gap = (0..3).map(|i| f(gray[i]) - f(black[i])).fold(f32::MIN, f32::max);
    (1.0 - gap / GRAY).clamp(0.0, 1.0)
}

/// A pixel with transparency from the stage drawn on black and on mid-gray
/// (alpha not multiplied in): what [`Layers`] does with nothing under the
/// stage, for one pixel of 8-bit values.
pub fn transparent(black: [u8; 3], gray: [u8; 3]) -> [u8; 4] {
    let f = |v: u8| f32::from(v) / 255.0;
    let lit = black.iter().map(|&v| f(v)).fold(0.0, f32::max);
    let alpha = coverage(black, gray).max(lit);
    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    if alpha <= 0.0 {
        return [0; 4];
    }
    let [r, g, b] = black.map(|v| q(f(v) / alpha));
    [r, g, b, q(alpha)]
}

/// Each pixel's color from the stage drawn on black and on mid-gray, the
/// picture under it: what [`Layers`] does on the GPU, for one pixel of
/// 8-bit values (a test's reference).
pub fn over(black: [u8; 3], gray: [u8; 3], picture: [u8; 3]) -> [u8; 3] {
    let f = |v: u8| f32::from(v) / 255.0;
    let coverage = coverage(black, gray);
    std::array::from_fn(|i| {
        let v = f(black[i]) + (1.0 - coverage) * f(picture[i]);
        (v.clamp(0.0, 1.0) * 255.0).round() as u8
    })
}

const SHADER: &str = r"
struct Params { size: vec2<f32>, tile: u32, nothing: u32 }
@group(0) @binding(0) var on_black: texture_2d<f32>;
@group(0) @binding(1) var on_gray: texture_2d<f32>;
@group(0) @binding(2) var picture: texture_2d<f32>;
@group(0) @binding(3) var linear_sampler: sampler;
@group(0) @binding(4) var<uniform> params: Params;

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
}

@fragment fn fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(at.xy);
    let b = textureLoad(on_black, p, 0).rgb;
    let g = textureLoad(on_gray, p, 0).rgb - b;
    let coverage = clamp(1.0 - max(g.r, max(g.g, g.b)) / (128.0 / 255.0), 0.0, 1.0);
    if params.nothing != 0u {
        let alpha = max(coverage, max(b.r, max(b.g, b.b)));
        if alpha <= 0.0 {
            return vec4<f32>(0.0);
        }
        return vec4<f32>(b / alpha, alpha);
    }
    var under: vec3<f32>;
    if params.tile != 0u {
        let n = vec2<i32>(textureDimensions(picture));
        under = textureLoad(picture, p % n, 0).rgb;
    } else {
        under = textureSampleLevel(picture, linear_sampler, at.xy / params.size, 0.0).rgb;
    }
    return vec4<f32>(b + (1.0 - coverage) * under, 1.0);
}
";

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Params {
    size: [f32; 2],
    tile: u32,
    nothing: u32,
}

/// The textures of a view's size: the drawing on black kept, and the
/// picture made of it.
#[derive(Debug)]
struct Sized {
    size: (u32, u32),
    black: wgpu::Texture,
    black_view: wgpu::TextureView,
    out: wgpu::Texture,
    out_view: wgpu::TextureView,
}

/// Puts the stage over its backdrop on the GPU ([`over`] for each pixel).
#[derive(Debug)]
pub(crate) struct Layers {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    sized: Option<Sized>,
    /// The picture as uploaded, and the picture it was made from.
    picture: Option<(Arc<Rgba>, wgpu::TextureView)>,
    /// A texel bound for the picture when nothing is under the stage.
    none: wgpu::TextureView,
}

impl Layers {
    pub(crate) fn new(gpu: &Gpu) -> Layers {
        let device = &gpu.device;
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("backdrop"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let texture = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("backdrop"),
            entries: &[
                texture(0),
                texture(1),
                texture(2),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("backdrop"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("backdrop"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("backdrop"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let none = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("backdrop none"),
            size: extent((1, 1)),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let none = none.create_view(&Default::default());
        Layers { pipeline, layout, sampler, sized: None, picture: None, none }
    }

    /// Keeps the drawing on black (`color`, the targets' resolved color),
    /// for [`Layers::compose`] after the drawing on gray.
    pub(crate) fn keep_black(&mut self, gpu: &Gpu, color: &wgpu::Texture, size: (u32, u32)) {
        let sized = self.sized(gpu, size);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_texture(
            color.as_image_copy(),
            sized.black.as_image_copy(),
            extent(size),
        );
        gpu.submit([encoder.finish()]);
    }

    /// The stage over what is `under` it, from the drawing on black kept
    /// and the drawing on gray in `gray` (the targets' resolved color
    /// view).
    pub(crate) fn compose(
        &mut self,
        gpu: &Gpu,
        gray: &wgpu::TextureView,
        under: Under,
        size: (u32, u32),
    ) {
        let device = &gpu.device;
        let backdrop = match under {
            Under::Picture(b) => Some(b),
            Under::Nothing => None,
        };
        let fresh = backdrop
            .is_some_and(|b| self.picture.as_ref().is_none_or(|(p, _)| !Arc::ptr_eq(p, &b.image)));
        if let (true, Some(backdrop)) = (fresh, backdrop) {
            let img = &backdrop.image;
            let texture = device.create_texture_with_data(
                &gpu.queue,
                &wgpu::TextureDescriptor {
                    label: Some("backdrop picture"),
                    size: extent((img.width, img.height)),
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: FORMAT,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                },
                wgpu::util::TextureDataOrder::LayerMajor,
                &img.data,
            );
            self.picture = Some((img.clone(), texture.create_view(&Default::default())));
        }
        let params = Params {
            size: [size.0 as f32, size.1 as f32],
            tile: u32::from(backdrop.is_some_and(|b| b.fit == Fit::Tile)),
            nothing: u32::from(backdrop.is_none()),
        };
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("backdrop"),
            contents: bytemuck::bytes_of(&params),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        self.sized(gpu, size);
        let Some(sized) = &self.sized else { return };
        let picture = match (backdrop, &self.picture) {
            (Some(_), Some((_, p))) => p,
            _ => &self.none,
        };
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("backdrop"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&sized.black_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(gray),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(picture),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry { binding: 4, resource: buffer.as_entire_binding() },
            ],
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("backdrop"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &sized.out_view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
        gpu.submit([encoder.finish()]);
    }

    /// The picture last made, and its view.
    pub(crate) fn out(&self) -> Option<(&wgpu::Texture, &wgpu::TextureView)> {
        self.sized.as_ref().map(|s| (&s.out, &s.out_view))
    }

    fn sized(&mut self, gpu: &Gpu, size: (u32, u32)) -> &Sized {
        if self.sized.as_ref().is_none_or(|s| s.size != size) {
            let make = |label, usage| {
                let t = gpu.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: extent(size),
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: FORMAT,
                    usage,
                    view_formats: &[],
                });
                let v = t.create_view(&Default::default());
                (t, v)
            };
            use wgpu::TextureUsages as U;
            let (black, black_view) = make("on black", U::COPY_DST | U::TEXTURE_BINDING);
            let (out, out_view) =
                make("over backdrop", U::RENDER_ATTACHMENT | U::COPY_SRC | U::TEXTURE_BINDING);
            self.sized = Some(Sized { size, black, black_view, out, out_view });
        }
        self.sized.as_ref().expect("made above")
    }
}

fn extent((width, height): (u32, u32)) -> wgpu::Extent3d {
    wgpu::Extent3d { width, height, depth_or_array_layers: 1 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coverage_from_black_and_gray() {
        // Covered whole: the stage's color; not at all: the picture's.
        assert_eq!(over([10, 20, 30], [10, 20, 30], [200, 200, 200]), [10, 20, 30]);
        assert_eq!(over([0, 0, 0], [128, 128, 128], [7, 99, 201]), [7, 99, 201]);
        // Half covered by red: half red, half the picture.
        assert_eq!(over([128, 0, 0], [192, 64, 64], [0, 0, 200]), [128, 0, 100]);
        // Light added (a glow): the same on both, added to the picture.
        assert_eq!(over([50, 40, 0], [178, 168, 128], [100, 100, 100]), [150, 140, 100]);
        // A glow cut off at white on the gray: its least cut channel.
        assert_eq!(over([200, 100, 0], [255, 228, 128], [100, 100, 100]), [255, 200, 100]);
    }

    #[test]
    fn transparency_from_black_and_gray() {
        // Covered whole, not at all, half.
        assert_eq!(transparent([10, 20, 30], [10, 20, 30]), [10, 20, 30, 255]);
        assert_eq!(transparent([0, 0, 0], [128, 128, 128]), [0; 4]);
        assert_eq!(transparent([100, 0, 0], [164, 64, 64]), [200, 0, 0, 128]);
        // A glow where nothing covers: as bright as drawn over black.
        assert_eq!(transparent([200, 100, 0], [255, 228, 128]), [255, 128, 0, 200]);
    }

    #[test]
    fn texture_names_lose_their_extension() {
        assert_eq!(texture_name("TTR01_Grass01.tga"), "ttr01_grass01");
        assert_eq!(texture_name("c_dragon"), "c_dragon");
    }

    #[test]
    fn a_missing_source_says_so() {
        struct None_;
        impl Assets for None_ {
            fn texture(&self, _: &str) -> Option<mg_render::LoadedTexture> {
                None
            }
        }
        let e = Backdrop::load(&None_, "no_such_texture", Fit::Tile).unwrap_err();
        assert!(e.contains("no texture no_such_texture"), "{e}");
        assert!(Backdrop::load(&None_, "  ", Fit::Tile).is_err());
        let dir = std::env::temp_dir().join("mgv-backdrop-bad.png");
        std::fs::write(&dir, b"not a png").unwrap();
        assert!(Backdrop::load(&None_, dir.to_str().unwrap(), Fit::Tile).is_err());
        let _ = std::fs::remove_file(dir);
    }
}
