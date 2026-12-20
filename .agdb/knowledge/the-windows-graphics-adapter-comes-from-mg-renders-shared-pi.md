---
type: Decision
title: The window's graphics adapter comes from mg-render's shared pick
description: How the window chooses a graphics adapter, why it limits OpenGL startup and how the Windows installer supplies DXC.
tags: []
status: stable
generated: { by: codex/gpt-6.3-astra, at: 2026-12-20T13:07:23Z }
touches: [crates/mgv-ui/src/graphics.rs, apps/moonglow-viewer/src/main.rs, packaging/windows/dxc.ps1, packaging/windows/moonglow-viewer.iss]
asks:
  - "Which graphics backend does the viewer's window use, and why not OpenGL?"
  - "Why does the viewer set egui-wgpu's native_adapter_selector?"
  - Why does the Viewer use Direct3D 12 and ship DXC for AMD on Windows?
  - How do I make the viewer use another graphics backend?
fingerprint: v3-55622d92e967f6fa.e202ad4d422e5d0b/1234866190bd0bd6/9bc74f8201352891.5d8836a48309560d/1ee566be79459a32/fdc3661a62b01c3f.5dfd95043c00d4a8.4bebbe4760092ca4
created: 2026-12-19
author: august
---
mgv_ui::graphics::window_setup changes three fields of egui-wgpu's WgpuSetupCreateNew: the instance's backends (mg_render::backend::instance_backends), its backend options (dx12::backend_options) and native_adapter_selector (pick_adapter). egui's own default starts every backend, OpenGL included, as the instance is made, before any adapter is picked (toolset issue 69); choosing in the selector alone is too late.

Watch out:
- With a selector set, egui-wgpu skips request_adapter: the surface check and the power order are ours. pick.index counts among the filtered adapters, not egui's list.
- Start from WgpuSetupCreateNew::without_display_handle: eframe fills the display handle, which OpenGL needs on Wayland.
- Tests pass WGPU_BACKEND's value and the adapter lister in; never set the variable in a test.
- On OpenGL, a four-sample request can produce one-sample targets. Every overlay pass must call gpu.samples(SAMPLES) as the scene does. A fixed count crashed the first native frame on XWayland. The stage test overlays_show_faintly_where_the_scene_hides_them reproduces it with WGPU_BACKEND=gl EGL_PLATFORM=surfaceless on the workbench. Passed after matching counts, as did opening both native backends on Wayland and XWayland.
- The viewer has no startup check (mg_render::probe) or failure records, unlike the toolset's window, and no setting. WGPU_BACKEND is the only override.
- Direct3D 12 needs DXC for some normal-mapped game materials. The Viewer installer includes the same x64 dxcompiler.dll and notices as Toolset 5.33.0. Keep the pin, archive digest and third-party notices in sync. Both programs load the compiler beside the executable. The Windows Log line shows the choice. WGPU_DX12_COMPILER=fxc permits an older driver at the cost of shader fallbacks. When checking an installer, verify the DLL by digest and ensure dxil.dll is absent.
