//! The 3D view: the stage drawn into a texture the window shows, turned by
//! dragging (left: orbit; right or middle: pan; wheel: zoom; double-click:
//! frame), with the ground grid, axes, overlays and the selected node drawn
//! over it: in 3D, tested against the scene's depths (faint where hidden),
//! the skeleton and the selection over everything, and names and node
//! markers painted on top.

use glam::{Mat4, Vec3, Vec4};
use mgv_stage::camera::View;
use mgv_stage::overlay::Overlay;
use mgv_stage::{Backdrop, Fit, Stage, Viewport};

use mg_uikit::TokensExt;

use crate::{Action, Selection, Viewer};
use mgv_stage::sky::{SkyRow, Time};

/// The window's GPU and what draws with it.
pub struct Gfx {
    pub render_state: egui_wgpu::RenderState,
    pub stage: Stage,
    pub viewport: Viewport,
    /// The view's picture as the window knows it, its size, and whether
    /// it is the stage over a backdrop (another texture).
    texture: Option<(egui::TextureId, (u32, u32), bool)>,
    /// A frame is asked for when the game's programs are ready (set once).
    waker: bool,
    /// The picture behind the stage in place of the background color.
    pub backdrop: Option<Backdrop>,
    /// The Background popover's Texture field, and how the texture fills
    /// the view.
    pub backdrop_field: String,
    pub backdrop_fit: Fit,
    /// The Background popover's sky: the skyboxes.2da row chosen, and the
    /// time of day whose model it shows.
    pub sky_row: Option<usize>,
    pub sky_time: Time,
}

impl std::fmt::Debug for Gfx {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Gfx").field("stage", &self.stage).finish_non_exhaustive()
    }
}

impl Gfx {
    pub fn new(render_state: egui_wgpu::RenderState) -> Gfx {
        let gpu = mg_render::Gpu::new(render_state.device.clone(), render_state.queue.clone());
        let viewport = Viewport::new(&gpu);
        Gfx {
            render_state,
            stage: Stage::new(gpu),
            viewport,
            texture: None,
            waker: false,
            backdrop: None,
            backdrop_field: String::new(),
            backdrop_fit: Fit::Stretch,
            sky_row: None,
            sky_time: Time::Day,
        }
    }
}

/// Projects world points into a screen rectangle.
pub(crate) struct Projector {
    view_proj: Mat4,
    rect: egui::Rect,
}

impl Projector {
    pub(crate) fn new(camera: &mg_render::Camera, rect: egui::Rect) -> Projector {
        let aspect = rect.width() / rect.height().max(1.0);
        Projector { view_proj: camera.projection(aspect) * camera.view(), rect }
    }

    fn clip(&self, p: Vec3) -> Vec4 {
        self.view_proj * p.extend(1.0)
    }

    fn to_screen(&self, c: Vec4) -> egui::Pos2 {
        let n = c.truncate() / c.w;
        egui::pos2(
            self.rect.left() + (n.x + 1.0) * 0.5 * self.rect.width(),
            self.rect.top() + (1.0 - n.y) * 0.5 * self.rect.height(),
        )
    }

    /// A point on screen, if in front of the camera.
    pub(crate) fn point(&self, p: Vec3) -> Option<egui::Pos2> {
        let c = self.clip(p);
        (c.w > 1e-4).then(|| self.to_screen(c))
    }
}

/// The 3D view tab.
pub fn ui(app: &mut Viewer, ui: &mut egui::Ui) {
    toolbar(app, ui);
    let select = ui.tokens().select;
    let Some(g) = &mut app.gfx else {
        ui.centered_and_justified(|ui| ui.label("No GPU: the 3D view is off."));
        return;
    };
    let size = ui.available_size().max(egui::vec2(32.0, 32.0));
    let ppp = ui.ctx().pixels_per_point();
    let px = ((size.x * ppp).round() as u32, (size.y * ppp).round() as u32);
    let px = (px.0.clamp(16, 8192), px.1.clamp(16, 8192));

    let camera = g.stage.camera(&app.camera);
    g.stage.casters = app.settings.overlays.casters;
    let gpu = g.stage.gpu().clone();
    // (Drawn again and again: the game's programs are compiled while the
    // frames go on, Moonglow's shader drawing until they are ready.)
    if !g.waker {
        g.waker = true;
        let ctx = ui.ctx().clone();
        g.viewport.renderer().set_game_waker(move || ctx.request_repaint());
    }
    let renderer = g.viewport.renderer();
    renderer.game_shaders = app.settings.game_shaders();
    renderer.game_background = true;
    let mut overlay = Overlay::default();
    if app.settings.show_grid {
        grid(&mut overlay, app.camera.distance);
    }
    if app.settings.show_axes {
        axes(&mut overlay, app.camera.distance * 0.15);
    }
    let walkmesh_doc =
        app.doc.as_ref().is_some_and(|d| d.opened.kind == mgv_library::Kind::Walkmesh);
    let o = app.settings.overlays;
    if o.walkmesh || walkmesh_doc {
        let materials = mgv_stage::posed::surface_materials(&app.lib);
        let mut meshes = g.stage.posed_walkmeshes();
        meshes.extend(g.stage.posed(true).into_iter().filter(|m| m.walkmesh));
        walkmeshes(&mut overlay, &meshes, &materials);
    }
    if o.wireframe || o.normals {
        let meshes = g.stage.posed(false);
        if o.wireframe {
            wireframe(&mut overlay, &meshes);
        }
        if o.normals {
            normals(&mut overlay, &meshes, app.camera.distance * 0.02);
        }
    }
    if o.skeleton {
        skeleton(&mut overlay, &g.stage);
    }
    if let Some(sel) = app.selection {
        selected_box(&mut overlay, &g.stage, sel, select);
    }
    match &g.backdrop {
        // (Over a picture: drawn on black and on mid-gray, the overlays in
        // both, and put over it: `mgv_stage::backdrop`.)
        Some(b) => {
            let stage = &g.stage;
            let on = |bg: [f32; 3]| stage.scene_on(camera.view(), bg);
            let under = mgv_stage::backdrop::Under::Picture(b);
            g.viewport.draw_over(&gpu, app.lib.resman(), &on, &camera, px, under, Some(&overlay));
        }
        None => {
            let scene = g.stage.scene(camera.view());
            g.viewport.draw(&gpu, app.lib.resman(), &scene, &camera, px);
            g.viewport.draw_overlay(&gpu, &overlay, &camera);
        }
    }
    // A program of the game's that reads the clock (wind, flowing water)
    // moves by itself: drawn again while the scene plays.
    let drawn = &g.viewport.renderer().drawn;
    if drawn.timed > 0 && g.stage.playing() {
        ui.ctx().request_repaint_after(std::time::Duration::from_secs_f32(1.0 / 30.0));
    }
    let over = g.backdrop.is_some();
    let (_, shown) = g.viewport.shown().expect("drawn above");
    let id = match g.texture {
        Some((id, s, o)) if s == px && o == over => id,
        Some((id, ..)) => {
            g.render_state.renderer.write().update_egui_texture_from_wgpu_texture(
                &gpu.device,
                shown,
                wgpu::FilterMode::Linear,
                id,
            );
            g.texture = Some((id, px, over));
            id
        }
        None => {
            let id = g.render_state.renderer.write().register_native_texture(
                &gpu.device,
                shown,
                wgpu::FilterMode::Linear,
            );
            g.texture = Some((id, px, over));
            id
        }
    };
    let response = ui.add(
        egui::Image::new(egui::load::SizedTexture::new(id, size))
            .sense(egui::Sense::click_and_drag()),
    );
    let rect = response.rect;
    let proj = Projector::new(&camera, rect);
    let painter = ui.painter_at(rect);
    if o.skeleton {
        skeleton_markers(&painter, &proj, &g.stage);
    }
    if let Some(sel) = app.selection {
        selected(&painter, &proj, &g.stage, sel, select);
    }

    // Camera.
    if response.dragged_by(egui::PointerButton::Primary) {
        let d = response.drag_delta();
        app.camera.orbit(d.x, d.y);
    }
    if response.dragged_by(egui::PointerButton::Secondary)
        || response.dragged_by(egui::PointerButton::Middle)
    {
        let d = response.drag_delta();
        app.camera.pan(d.x, d.y);
    }
    if response.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll != 0.0 {
            app.camera.zoom(scroll);
        }
    }
    // Keys: the view's once clicked, or under the pointer while nothing else
    // holds the keyboard (the ASCII editor and the resource list keep theirs).
    if response.clicked() || response.drag_started() {
        response.request_focus();
    }
    let keys = response.has_focus() || response.hovered() && ui.memory(|m| m.focused().is_none());
    if keys {
        if ui.input(|i| i.key_pressed(egui::Key::F)) {
            app.actions.push(Action::Frame);
        }
        if walk(&mut app.camera, ui) {
            ui.ctx().request_repaint();
        }
    }
    if response.double_clicked() {
        app.actions.push(Action::Frame);
    } else if response.clicked()
        && let Some(at) = response.interact_pointer_pos()
    {
        let picked = pick(&g.stage, &proj, &camera, rect, at);
        app.select(picked, false);
    }
}

/// WASD moves the camera along the ground (W forward, S back, A and D to the
/// sides), Q and E down and up, as fast as the view is far (Shift: three
/// times); whether it moved.
fn walk(camera: &mut mgv_stage::OrbitCamera, ui: &egui::Ui) -> bool {
    use egui::Key;
    let (dt, shift, k) = ui.input(|i| {
        let k = [Key::W, Key::S, Key::D, Key::A, Key::E, Key::Q].map(|k| i.key_down(k));
        (i.stable_dt.min(0.1), i.modifiers.shift, k)
    });
    let axis = |plus: bool, minus: bool| f32::from(u8::from(plus)) - f32::from(u8::from(minus));
    let (forward, right, up) = (axis(k[0], k[1]), axis(k[2], k[3]), axis(k[4], k[5]));
    if forward == 0.0 && right == 0.0 && up == 0.0 {
        return false;
    }
    let speed = camera.distance * if shift { 3.0 } else { 1.0 };
    camera.walk(forward, right, up, speed * dt);
    true
}

/// The 3D View's header's name (a group, and its record).
pub const HEADER: &str = "3D View header";

/// The views the View menu turns the camera to.
const VIEWS: [(View, &str); 7] = [
    (View::ThreeQuarter, "Three-quarter"),
    (View::Front, "Front"),
    (View::Back, "Back"),
    (View::Left, "Left"),
    (View::Right, "Right"),
    (View::Top, "Top"),
    (View::Bottom, "Bottom"),
];

/// The 3D View's header (proposal section 9.17, the kit's header row):
/// Frame and the View menu at the left; Grid and Axes, the Overlays
/// popover, Shaders, Shadow and Model lights as icon toggles and the
/// background's swatch at the right. In the wide layout (a window from
/// 2560) the toggles carry their words and the Overlays popover unfolds
/// into word toggles; where the row is short, they go into More.
fn toolbar(app: &mut Viewer, ui: &mut egui::Ui) {
    use mg_uikit::Icon;
    use mg_uikit::header::{EditorHeader, Item};
    use mg_uikit::popover::{PopCheck, Popover};
    let wide = app.shell.yields.wide;
    fn toggle<'a>(wide: bool, icon: Icon, words: &str, on: &'a mut bool, tip: &str) -> Item<'a> {
        let item = Item::toggle(Some(icon), words, on).tip(tip);
        if wide { item } else { item.icon_only() }
    }
    let mut shaders = app.settings.game_shaders();
    let mut shadow = app.settings.model_shadows();
    let mut no_gpu_lights = false;
    let has_gpu = app.gfx.is_some();
    let sky = app.gfx.as_ref().and_then(|g| g.stage.sky().map(str::to_string));
    let (lights, mut bg) = match &mut app.gfx {
        Some(g) => (
            &mut g.stage.model_lights,
            Some(BackgroundEdit {
                color: g.stage.lighting.background,
                field: g.backdrop_field.clone(),
                fit: g.backdrop_fit,
                texture: g.backdrop.as_ref().map(|b| (b.name.clone(), mean(&b.image))),
                sky_rows: mgv_stage::sky::rows(&app.lib),
                sky_row: sky.as_ref().and(g.sky_row),
                sky_time: g.sky_time,
                sky,
                ask: None,
            }),
        ),
        None => (&mut no_gpu_lights, None),
    };
    let mut view: Option<View> = None;
    let s = &mut app.settings;
    let o = &mut s.overlays;
    let overlays = Popover::new("Overlays")
        .title(Some(Icon::Overlays), "Overlays")
        .check(
            PopCheck::new(&mut o.walkmesh, "Walkmesh")
                .icon(Icon::Walkmesh)
                .tip("Faces colored by surface material: green walkable, red not"),
        )
        .check(PopCheck::new(&mut o.wireframe, "Wireframe").icon(Icon::Wireframe))
        .check(PopCheck::new(&mut o.normals, "Normals").icon(Icon::ArrowUp))
        .check(
            PopCheck::new(&mut o.skeleton, "Nodes")
                .icon(Icon::NodeDummy)
                .tip("The node tree: bones, hooks, emitters and lights"),
        )
        .check(PopCheck::new(&mut o.casters, "Shadow casters").icon(Icon::Shadow).tip(
            "The meshes that cast shadows without being drawn (render 0, shadow 1), in \
                 blue in place of the visible meshes",
        ));
    let overlays =
        Item::popover(Some(Icon::Overlays), overlays).tip("What the view draws over the scene");
    let overlays = if wide { overlays.unfolds() } else { overlays.icon_only() };
    let view_menu = Item::menu(None, "View", |ui| {
        for (v, name) in VIEWS {
            if ui.button(name).clicked() {
                view = Some(v);
            }
        }
    })
    .tip("Turn the camera to a view");
    let swatch = mg_uikit::metrics::ICON_BUTTON;
    let background = Item::custom("Background", swatch, |ui| {
        if let Some(bg) = &mut bg {
            background_swatch(ui, bg);
        }
    })
    .enabled(has_gpu);
    let out = EditorHeader::new(HEADER)
        .left(Item::button(Icon::Frame, "Frame").tip("Frame the model (F, or double-click)"))
        .left(view_menu)
        .right(toggle(wide, Icon::Grid, "Grid", &mut s.show_grid, "The ground grid"))
        .right(toggle(wide, Icon::Axes, "Axes", &mut s.show_axes, "X red, Y green, Z blue"))
        .right(overlays)
        .right(Item::separator())
        .right(toggle(wide, Icon::Shaders, "Shaders", &mut shaders, crate::SHADERS_HELP))
        .right(toggle(wide, Icon::Shadow, "Shadow", &mut shadow, crate::SHADOW_HELP))
        .right(
            toggle(
                wide,
                Icon::Lightbulb,
                "Model lights",
                lights,
                "Light the scene with the model's own light nodes",
            )
            .enabled(has_gpu),
        )
        .right(background)
        .show(ui);
    if out.clicked("Frame") {
        app.actions.push(Action::Frame);
    }
    if let Some(v) = view {
        app.actions.push(Action::SetView(v));
    }
    if shaders != app.settings.game_shaders() {
        app.settings.game_shaders = Some(shaders);
    }
    if shadow != app.settings.model_shadows() {
        app.settings.model_shadows = Some(shadow);
    }
    if let (Some(g), Some(bg)) = (&mut app.gfx, bg) {
        g.stage.lighting.background = bg.color;
        g.backdrop_field = bg.field;
        if g.backdrop_fit != bg.fit {
            g.backdrop_fit = bg.fit;
            if let Some(b) = &mut g.backdrop {
                b.fit = bg.fit;
            }
        }
        match bg.ask {
            Some(Ask::Apply) => {
                app.actions.push(Action::SetBackdrop(Some(g.backdrop_field.clone())))
            }
            Some(Ask::File) => app.actions.push(Action::BackdropFileDialog),
            Some(Ask::Clear) => {
                app.actions.push(Action::SetBackdrop(None));
                app.actions.push(Action::SetSky(None));
            }
            Some(Ask::Sky(row, time)) => {
                g.sky_time = time;
                g.sky_row = row;
                let model = row.and_then(|r| bg.sky_rows.iter().find(|s| s.row == r)).map(|s| {
                    // (A row without the time's model shows its first.)
                    s.model(time).or_else(|| s.models.iter().flatten().next().map(|m| m.as_str()))
                });
                app.actions.push(Action::SetSky(model.flatten().map(str::to_string)));
            }
            None => {}
        }
    }
}

/// What the Background popover edits: the color, and the texture shown
/// in its place (its name and mean color, for the swatch), the field
/// that names one and how it fills the view; the sky about the stage
/// (skyboxes.2da's rows, the row chosen, its time of day and the model
/// shown); what was asked of it.
struct BackgroundEdit {
    color: [f32; 3],
    field: String,
    fit: Fit,
    texture: Option<(String, egui::Color32)>,
    sky_rows: Vec<SkyRow>,
    sky_row: Option<usize>,
    sky_time: Time,
    sky: Option<String>,
    ask: Option<Ask>,
}

/// What the popover's Texture and Sky rows ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ask {
    /// A skyboxes.2da row's sky (none: no sky) at a time of day.
    Sky(Option<usize>, Time),
    /// Show the texture the field names.
    Apply,
    /// Choose a file for it.
    File,
    /// Back to the color: no texture, no sky.
    Clear,
}

/// A picture's mean color (gamma space).
fn mean(img: &mg_image::Rgba) -> egui::Color32 {
    let n = (img.data.len() / 4).max(1) as u64;
    let mut sum = [0u64; 3];
    for p in img.data.as_chunks::<4>().0 {
        for c in 0..3 {
            sum[c] += u64::from(p[c]);
        }
    }
    let [r, g, b] = sum.map(|s| (s / n) as u8);
    egui::Color32::from_rgb(r, g, b)
}

/// The background's color as the kit's swatch button (the mock's
/// `.swatch`), named "Background", and egui's color picker hung from it,
/// the key colors under it (one click each: pure green, blue or magenta,
/// the texture cleared), and the Texture row: a texture of the load order or a picture
/// file in place of the color, stretched or tiled. With a texture shown
/// the swatch shows its mean color, split by a diagonal.
fn background_swatch(ui: &mut egui::Ui, edit: &mut BackgroundEdit) {
    let bg = edit.color;
    let t = ui.tokens();
    let side = mg_uikit::metrics::ICON_BUTTON;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ColorWell, true, "Background"));
    let popup = egui::Popup::from_toggle_button_response(&response)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    let open = egui::Popup::is_id_open(ui.ctx(), popup.get_id());
    let color: egui::Color32 = egui::Rgba::from_rgb(bg[0], bg[1], bg[2]).into();
    let look =
        mg_uikit::SwatchLook { hovered: response.hovered(), open, focused: response.has_focus() };
    let texture = edit.texture.clone();
    mg_uikit::paint_swatch_button(ui.painter(), &t, rect, look, |p, inner| {
        p.rect_filled(inner, 0.0, color);
        if let Some((_, mean)) = &texture {
            let corners = vec![inner.right_top(), inner.right_bottom(), inner.left_bottom()];
            p.add(egui::Shape::convex_polygon(corners, *mean, egui::Stroke::NONE));
        }
    });
    let tip = match (&texture, &edit.sky) {
        (Some((name, _)), _) => format!("Background: {name}"),
        (None, Some(sky)) => format!("Background: sky {sky}"),
        (None, None) => "Background".into(),
    };
    let _ = response.on_hover_text(tip);
    popup.show(|ui| {
        let mut c = color;
        if egui::color_picker::color_picker_color32(ui, &mut c, egui::color_picker::Alpha::Opaque) {
            let r = egui::Rgba::from(c);
            edit.color = [r.r(), r.g(), r.b()];
        }
        ui.horizontal(|ui| {
            ui.label("Key color");
            for (name, c) in mgv_stage::backdrop::KEY_COLORS {
                let tip = format!("Pure {}, to cut the model out by color", name.to_lowercase());
                if ui.button(name).on_hover_text(tip).clicked() {
                    edit.color = c;
                    if texture.is_some() || edit.sky.is_some() {
                        edit.ask = Some(Ask::Clear);
                    }
                }
            }
        });
        ui.separator();
        ui.label(egui::RichText::new("Texture").strong());
        ui.horizontal(|ui| {
            let field = egui::TextEdit::singleline(&mut edit.field)
                .hint_text("Texture name or file")
                .desired_width(170.0);
            let r = ui.add(field).on_hover_text("A texture of the game or a hak, or a file's path");
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                edit.ask = Some(Ask::Apply);
            }
            if ui.button("Show").on_hover_text("Show this texture behind the model").clicked() {
                edit.ask = Some(Ask::Apply);
            }
        });
        ui.horizontal(|ui| {
            ui.radio_value(&mut edit.fit, Fit::Stretch, "Stretch")
                .on_hover_text("Stretch the texture over the whole view");
            ui.radio_value(&mut edit.fit, Fit::Tile, "Tile")
                .on_hover_text("Repeat the texture at its own size");
            if ui.button("Open File…").on_hover_text("Choose a TGA, DDS or PNG file").clicked() {
                edit.ask = Some(Ask::File);
            }
            let shown = texture.is_some() || edit.sky.is_some();
            let clear = ui.add_enabled(shown, egui::Button::new("Clear"));
            if clear.on_hover_text("Show the color again").clicked() {
                edit.ask = Some(Ask::Clear);
            }
        });
        ui.separator();
        ui.label(egui::RichText::new("Sky").strong());
        // (One click each, as the key colors: a dropdown in the popover
        // would close it.)
        let (mut row, mut time) = (edit.sky_row, edit.sky_time);
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut row, None, "(None)").on_hover_text("No sky");
            for s in &edit.sky_rows {
                let tip = format!("Row {} of skyboxes.2da", s.row);
                ui.selectable_value(&mut row, Some(s.row), &s.label).on_hover_text(tip);
            }
        });
        ui.horizontal(|ui| {
            for t in Time::ALL {
                ui.add_enabled_ui(row.is_some(), |ui| ui.radio_value(&mut time, t, t.name()));
            }
        });
        if (row, time) != (edit.sky_row, edit.sky_time) {
            edit.ask = Some(Ask::Sky(row, time));
        }
    });
}

/// A colour for the overlay (gamma space, alpha).
fn rgba(c: egui::Color32) -> [f32; 4] {
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    [r, g, b, a].map(|v| f32::from(v) / 255.0)
}

/// The ground grid: 1 m cells over a 10 m tile, finer or coarser with
/// distance.
fn grid(overlay: &mut Overlay, distance: f32) {
    let step: f32 = if distance > 60.0 {
        10.0
    } else if distance < 2.0 {
        0.1
    } else {
        1.0
    };
    let half = (step * 10.0).max(5.0);
    let n = (half / step).round() as i32;
    let weak = rgba(egui::Color32::from_white_alpha(40));
    let strong = rgba(egui::Color32::from_white_alpha(80));
    for i in -n..=n {
        let v = i as f32 * step;
        let color = if i == 0 { strong } else { weak };
        overlay.culled_line(Vec3::new(v, -half, 0.0), Vec3::new(v, half, 0.0), color);
        overlay.culled_line(Vec3::new(-half, v, 0.0), Vec3::new(half, v, 0.0), color);
    }
}

/// X (red), Y (green: creatures face +Y, most placeables −Y) and Z (blue,
/// up).
fn axes(overlay: &mut Overlay, len: f32) {
    for (dir, color) in [
        (Vec3::X, egui::Color32::from_rgb(0xE5, 0x48, 0x4D)),
        (Vec3::Y, egui::Color32::from_rgb(0x4C, 0xC3, 0x5A)),
        (Vec3::Z, egui::Color32::from_rgb(0x4A, 0x8E, 0xE8)),
    ] {
        overlay.culled_line(Vec3::ZERO, dir * len, rgba(color));
    }
}

/// A node's world transform as of the last step.
pub(crate) fn node_world(stage: &Stage, sel: Selection) -> Option<Mat4> {
    let a = stage.actor(sel.actor)?;
    Some(a.world() * *a.pose().get(sel.node)?)
}

/// The selected mesh's box, over everything.
/// (Its color is the theme's `select`, the selection in a 3D view.)
fn selected_box(overlay: &mut Overlay, stage: &Stage, sel: Selection, color: egui::Color32) {
    let Some(a) = stage.actor(sel.actor) else { return };
    let Some(world) = node_world(stage, sel) else { return };
    let Some(m) = a.model.meshes.iter().find(|m| m.node == sel.node) else { return };
    let corner = |i: usize| {
        world.transform_point3(Vec3::new(
            if i & 1 == 0 { m.min.x } else { m.max.x },
            if i & 2 == 0 { m.min.y } else { m.max.y },
            if i & 4 == 0 { m.min.z } else { m.max.z },
        ))
    };
    let edges = [
        (0, 1),
        (2, 3),
        (4, 5),
        (6, 7),
        (0, 2),
        (1, 3),
        (4, 6),
        (5, 7),
        (0, 4),
        (1, 5),
        (2, 6),
        (3, 7),
    ];
    for (i, j) in edges {
        overlay.xray_line(corner(i), corner(j), rgba(color));
    }
}

/// The selected node's name, and a cross where it is if it has no mesh.
fn selected(
    painter: &egui::Painter,
    proj: &Projector,
    stage: &Stage,
    sel: Selection,
    color: egui::Color32,
) {
    let Some(a) = stage.actor(sel.actor) else { return };
    let Some(world) = node_world(stage, sel) else { return };
    let stroke = egui::Stroke::new(1.5, color);
    if !a.model.meshes.iter().any(|m| m.node == sel.node)
        && let Some(p) = proj.point(world.w_axis.truncate())
    {
        let r = 6.0;
        painter.line_segment([p - egui::vec2(r, 0.0), p + egui::vec2(r, 0.0)], stroke);
        painter.line_segment([p - egui::vec2(0.0, r), p + egui::vec2(0.0, r)], stroke);
    }
    let name = &a.model.model.nodes[sel.node].name;
    if let Some(p) = proj.point(world.w_axis.truncate()) {
        painter.text(
            p + egui::vec2(8.0, -8.0),
            egui::Align2::LEFT_BOTTOM,
            name,
            egui::FontId::proportional(13.0),
            color,
        );
    }
}

/// What a click picks: the nearest drawn face under the pointer (its
/// mesh's node), else the node nearest the click on screen within 16
/// points (dummies, hooks, emitters, lights).
fn pick(
    stage: &Stage,
    proj: &Projector,
    camera: &mg_render::Camera,
    rect: egui::Rect,
    at: egui::Pos2,
) -> Option<Selection> {
    // The pointer's ray: through the near and far planes.
    let ndc = glam::Vec2::new(
        (at.x - rect.left()) / rect.width() * 2.0 - 1.0,
        1.0 - (at.y - rect.top()) / rect.height() * 2.0,
    );
    let aspect = rect.width() / rect.height().max(1.0);
    let inv = (camera.projection(aspect) * camera.view()).inverse();
    let near = inv.project_point3(ndc.extend(0.0));
    let far = inv.project_point3(ndc.extend(1.0));
    let meshes = stage.posed(false);
    if let Some((i, _)) = mgv_stage::posed::ray_hit(&meshes, near, far - near)
        && let mgv_stage::posed::Owner::Actor(actor) = meshes[i].owner
    {
        return Some(Selection { actor, node: meshes[i].node });
    }
    let mut best: Option<(f32, Selection)> = None;
    for (i, a) in stage.actors().iter().enumerate().filter(|(_, a)| a.visible) {
        let actor = mgv_stage::ActorId(i);
        for (node, n) in a.model.model.nodes.iter().enumerate() {
            if n.parent.is_none() || n.mesh().is_some() {
                continue;
            }
            let Some(pose) = a.pose().get(node) else { continue };
            let Some(p) = proj.point((a.world() * *pose).w_axis.truncate()) else { continue };
            let d = p.distance(at);
            if d < 16.0 && best.is_none_or(|(b, _)| d < b) {
                best = Some((d, Selection { actor, node }));
            }
        }
    }
    best.map(|(_, s)| s)
}

/// A colour per surface material: greens for what creatures walk on, reds
/// for what they do not, each material its own shade.
fn surface_color(material: u32, materials: &[(String, bool)]) -> egui::Color32 {
    let walk = materials.get(material as usize).is_none_or(|(_, w)| *w);
    let shade = (material.wrapping_mul(53) % 90) as u8;
    if walk {
        egui::Color32::from_rgba_unmultiplied(40 + shade / 2, 150 + shade, 70, 90)
    } else {
        egui::Color32::from_rgba_unmultiplied(170 + shade / 2, 40 + shade / 3, 50, 90)
    }
}

/// Walkmesh faces, filled by surface material, and their edges.
fn walkmeshes(
    overlay: &mut Overlay,
    meshes: &[mgv_stage::posed::Posed],
    materials: &[(String, bool)],
) {
    for m in meshes {
        for (f, mat) in m.faces.iter().zip(&m.materials) {
            let [Some(a), Some(b), Some(c)] = f.map(|i| m.positions.get(i as usize).copied())
            else {
                continue;
            };
            let fill = surface_color(*mat, materials);
            overlay.triangle(a, b, c, rgba(fill));
            let edge = rgba(fill.gamma_multiply(2.0).to_opaque().gamma_multiply(0.8));
            for (p, q) in [(a, b), (b, c), (c, a)] {
                overlay.line(p, q, edge);
            }
        }
    }
}

/// The most edges drawn as a wireframe.
const MAX_EDGES: usize = 1_000_000;

fn wireframe(overlay: &mut Overlay, meshes: &[mgv_stage::posed::Posed]) {
    let color = rgba(egui::Color32::from_white_alpha(90));
    let mut drawn = 0;
    for m in meshes {
        let mut edges = std::collections::HashSet::new();
        for f in &m.faces {
            for (a, b) in [(f[0], f[1]), (f[1], f[2]), (f[2], f[0])] {
                edges.insert((a.min(b), a.max(b)));
            }
        }
        for (a, b) in edges {
            if drawn >= MAX_EDGES {
                return;
            }
            let (Some(p), Some(q)) = (m.positions.get(a as usize), m.positions.get(b as usize))
            else {
                continue;
            };
            overlay.line(*p, *q, color);
            drawn += 1;
        }
    }
}

fn normals(overlay: &mut Overlay, meshes: &[mgv_stage::posed::Posed], len: f32) {
    let color = rgba(egui::Color32::from_rgb(0x5B, 0xC8, 0xF0));
    for m in meshes {
        for (p, n) in m.positions.iter().zip(&m.normals) {
            overlay.line(*p, *p + *n * len, color);
        }
    }
}

/// Every node joined to its parent, over everything.
fn skeleton(overlay: &mut Overlay, stage: &Stage) {
    let color = rgba(egui::Color32::from_rgba_unmultiplied(255, 214, 102, 170));
    for a in stage.actors().iter().filter(|a| a.visible) {
        let at = |i: usize| a.pose().get(i).map(|m| (a.world() * *m).w_axis.truncate());
        for (i, n) in a.model.model.nodes.iter().enumerate() {
            if let (Some(p), Some(q)) = (at(i), n.parent.and_then(at)) {
                overlay.xray_line(q, p, color);
            }
        }
    }
}

/// The nodes as dots: lights, emitters, meshes and others in their colours.
fn skeleton_markers(painter: &egui::Painter, proj: &Projector, stage: &Stage) {
    for a in stage.actors().iter().filter(|a| a.visible) {
        for (i, n) in a.model.model.nodes.iter().enumerate() {
            let Some(p) = a.pose().get(i).map(|m| (a.world() * *m).w_axis.truncate()) else {
                continue;
            };
            let Some(sp) = proj.point(p) else { continue };
            let color = match n.kind {
                mg_mdl::NodeKind::Light(_) => egui::Color32::from_rgb(255, 240, 150),
                mg_mdl::NodeKind::Emitter(_) => egui::Color32::from_rgb(120, 220, 255),
                mg_mdl::NodeKind::Mesh(_) => egui::Color32::from_rgb(200, 200, 200),
                _ => egui::Color32::from_rgb(255, 180, 60),
            };
            painter.circle_filled(sp, 2.5, color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projection() {
        let cam = mg_render::Camera::orbit(Vec3::ZERO, 10.0, 0.0, 0.0);
        let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(200.0, 100.0));
        let p = Projector::new(&cam, rect);
        let centre = p.point(Vec3::ZERO).unwrap();
        assert!((centre.x - 100.0).abs() < 1e-3 && (centre.y - 50.0).abs() < 1e-3);
        // Behind the camera (the eye is at +X 10).
        assert!(p.point(Vec3::new(20.0, 0.0, 0.0)).is_none());
    }
}
