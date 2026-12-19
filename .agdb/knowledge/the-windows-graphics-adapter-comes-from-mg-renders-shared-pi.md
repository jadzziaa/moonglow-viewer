---
type: Decision
title: "The window's graphics adapter comes from mg-render's shared pick"
description: "How the viewer's window picks its wgpu backends and adapter, why egui-wgpu's defaults are not used, and what is left out"
tags: []
status: stable
generated: { by: agdb/0.3.0, at: 2026-12-19T10:52:49Z }
touches: [crates/mgv-ui/src/graphics.rs, apps/moonglow-viewer/src/main.rs]
asks:
  - "Which graphics backend does the viewer's window use, and why not OpenGL?"
  - "Why does the viewer set egui-wgpu's native_adapter_selector?"
  - Why does an AMD GPU on Windows use Direct3D 12 in the viewer?
  - How do I make the viewer use another graphics backend?
fingerprint: v3-185b94ecb774f987.e202ad4d422e5d0b/1234866190bd0bd6/9bc74f8201352891.5d8836a48309560d/1ee566be79459a32/fdc3661a62b01c3f
created: 2026-12-19
author: august
---
mgv_ui::graphics::window_setup changes three fields of egui-wgpu's WgpuSetupCreateNew: the instance's backends (mg_render::backend::instance_backends), its backend options (dx12::backend_options) and native_adapter_selector (pick_adapter). egui's own default starts every backend, OpenGL included, as the instance is made, before any adapter is picked (toolset issue 69); choosing in the selector alone is too late.

Watch out:
- With a selector set, egui-wgpu skips request_adapter: the surface check and the power order are ours. pick.index counts among the filtered adapters, not egui's list.
- Start from WgpuSetupCreateNew::without_display_handle: eframe fills the display handle, which OpenGL needs on Wayland.
- Tests pass WGPU_BACKEND's value and the adapter lister in; never set the variable in a test.
- The viewer has no startup check (mg_render::probe) or failure records, unlike the toolset's window, and no setting. WGPU_BACKEND is the only override.
- The Windows installer ships no dxcompiler.dll, so AMD there runs Direct3D 12 with FXC.
