//! The window's graphics adapter, chosen as Moonglow Toolset chooses its
//! own (`mg_render::backend`) and as `mgv` does through
//! `mg_render::Gpu::headless`: Automatic, unless `WGPU_BACKEND` names the
//! backends.
//!
//! Left to itself egui-wgpu makes its instance with every backend, OpenGL
//! among them, and a backend is started as the instance is made, before any
//! adapter is picked: a broken OpenGL driver nobody draws with can end the
//! program there (the toolset's GitHub issue 69). So the instance gets
//! OpenGL only where nothing else draws.

use std::sync::{Arc, Mutex};

use egui_wgpu::WgpuSetupCreateNew;
use mg_render::backend::{self, Fallback, Pick, Platform};
use wgpu::{AdapterInfo, Backends, PowerPreference};

use crate::Viewer;

/// What there is to say of the window's adapter, for the Log panel: filled
/// in as the window opens, told once it has ([`Report::tell`]).
#[derive(Debug, Clone, Default)]
pub struct Report(Arc<Mutex<Said>>);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Said {
    /// The adapter taken, and why.
    taken: Option<String>,
    /// `WGPU_BACKEND`'s names that are no backend.
    unknown: Option<String>,
    /// The adapter is one to fall back on, and what to do about it.
    fallback: Option<String>,
}

impl Report {
    /// Writes it to the viewer's log.
    pub fn tell(&self, viewer: &mut Viewer) {
        let said = self.0.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(taken) = said.taken {
            viewer.info(taken);
        }
        for warning in [said.unknown, said.fallback].into_iter().flatten() {
            viewer.warn(warning);
        }
    }
}

/// `setup` with the backends, the backend options and the adapter that
/// Moonglow's choice gives; the rest of it stays (its device, flags and
/// power preference).
pub fn window_setup(setup: WgpuSetupCreateNew) -> (WgpuSetupCreateNew, Report) {
    let named = std::env::var("WGPU_BACKEND").ok();
    window_setup_for(setup, named.as_deref(), Platform::current(), backend::adapters_of)
}

/// [`window_setup`] for `WGPU_BACKEND`'s value `named`, on `platform`, where
/// an instance of some backends finds `adapters`.
fn window_setup_for(
    mut setup: WgpuSetupCreateNew,
    named: Option<&str>,
    platform: Platform,
    adapters: impl FnMut(Backends) -> Vec<AdapterInfo>,
) -> (WgpuSetupCreateNew, Report) {
    // (Set but naming no backend: as not set, and said.)
    let (from_environment, unknown) = backend::named_backends(named);
    let asked = from_environment.is_some();
    let report = Report::default();
    report.0.lock().unwrap_or_else(|e| e.into_inner()).unknown =
        backend::unknown_backends_said(&unknown, asked);

    let instance = &mut setup.instance_descriptor;
    instance.backends = backend::instance_backends(from_environment, None, platform, adapters);
    instance.backend_options = mg_render::dx12::backend_options();

    // (Given a selector, egui-wgpu neither sorts the adapters by the power
    // preference nor checks them against the window: both are done here.)
    let (power, said) = (setup.power_preference, report.clone());
    setup.native_adapter_selector = Some(Arc::new(move |adapters, surface| {
        let presents = |a: &wgpu::Adapter| surface.is_none_or(|s| a.is_surface_supported(s));
        let (adapter, info, pick) =
            choose(adapters, wgpu::Adapter::get_info, presents, asked, power, platform)?;
        let mut said = said.0.lock().unwrap_or_else(|e| e.into_inner());
        said.taken = Some(taken_said(&info, &pick, platform));
        said.fallback = fallback_said(&info, &pick, platform);
        Ok(adapter.clone())
    }));
    (setup, report)
}

/// The adapter to draw with, of those that `presents` says can draw to the
/// window ([`backend::pick_adapter`] on Automatic, or in wgpu's order where
/// `WGPU_BACKEND` was `asked`).
fn choose<A>(
    adapters: &[A],
    info: impl Fn(&A) -> AdapterInfo,
    presents: impl Fn(&A) -> bool,
    asked: bool,
    power: PowerPreference,
    platform: Platform,
) -> Result<(&A, AdapterInfo, Pick), String> {
    // (The pick counts among the usable ones, not among `adapters`.)
    let usable: Vec<&A> = adapters.iter().filter(|a| presents(a)).collect();
    let infos: Vec<AdapterInfo> = usable.iter().map(|a| info(a)).collect();
    match backend::pick_adapter(&infos, None, asked, power, platform, &[]) {
        Some(pick) => Ok((usable[pick.index], infos[pick.index].clone(), pick)),
        None => {
            let found: Vec<AdapterInfo> = adapters.iter().map(info).collect();
            Err(format!(
                "no graphics adapter can draw to the window (found: {}). The environment variable \
                 WGPU_BACKEND names the backends to try: vulkan, dx12, metal or gl",
                backend::describe_adapters(&found)
            ))
        }
    }
}

fn taken_said(info: &AdapterInfo, pick: &Pick, platform: Platform) -> String {
    let on = backend::describe_adapters(std::slice::from_ref(info));
    let mut said = format!("Graphics: {on}; {pick}");
    if platform == Platform::Windows {
        said += &format!("; {}", mg_render::dx12::compiler());
    }
    said
}

/// The warning of an adapter nobody asked for that draws wrong or slowly.
fn fallback_said(info: &AdapterInfo, pick: &Pick, platform: Platform) -> Option<String> {
    let fallback: Fallback = pick.fallback.filter(|_| !pick.asked_for())?;
    Some(format!(
        "The viewer draws through {} on {}, {}",
        backend::backend_name(info.backend),
        info.name,
        fallback.said(platform)
    ))
}

#[cfg(test)]
mod tests {
    use wgpu::{Backend, DeviceType};

    use super::*;

    const NVIDIA: u32 = 0x10de;
    const HIGH: PowerPreference = PowerPreference::HighPerformance;

    fn adapter(backend: Backend, vendor: u32, kind: DeviceType) -> AdapterInfo {
        AdapterInfo { vendor, device: 7, ..AdapterInfo::new(kind, backend) }
    }

    /// The setup where an instance finds those of `there` that are of its
    /// backends, and the sets of backends that were started to look.
    fn setup(
        named: Option<&str>,
        platform: Platform,
        there: &[AdapterInfo],
    ) -> (WgpuSetupCreateNew, Report, Vec<Backends>) {
        let mut started = Vec::new();
        let (setup, report) = window_setup_for(
            WgpuSetupCreateNew::without_display_handle(),
            named,
            platform,
            |backends| {
                started.push(backends);
                there.iter().filter(|a| backends.contains(a.backend.into())).cloned().collect()
            },
        );
        (setup, report, started)
    }

    fn pick(
        adapters: &[(AdapterInfo, bool)],
        asked: bool,
        platform: Platform,
    ) -> Result<(AdapterInfo, Pick), String> {
        choose(adapters, |a| a.0.clone(), |a| a.1, asked, HIGH, platform).map(|(a, info, pick)| {
            assert_eq!(a.0, info, "the adapter given is the one picked");
            (info, pick)
        })
    }

    #[test]
    fn opengl_is_not_started_where_a_gpu_draws_without_it() {
        for (platform, backend, wanted) in [
            (Platform::Linux, Backend::Vulkan, Backends::VULKAN),
            (Platform::Windows, Backend::Dx12, Backends::VULKAN | Backends::DX12),
            (Platform::MacOs, Backend::Metal, Backends::METAL),
        ] {
            let there = [
                adapter(backend, NVIDIA, DeviceType::DiscreteGpu),
                adapter(Backend::Gl, NVIDIA, DeviceType::Other),
            ];
            let (setup, _, started) = setup(None, platform, &there);
            assert_eq!(setup.instance_descriptor.backends, wanted, "{platform:?}");
            assert!(started.iter().all(|b| !b.contains(Backends::GL)), "{platform:?}: {started:?}");
        }
    }

    #[test]
    fn opengl_is_there_where_nothing_else_draws() {
        let gl = adapter(Backend::Gl, NVIDIA, DeviceType::Other);
        let software = adapter(Backend::Vulkan, 0, DeviceType::Cpu);
        for there in [vec![gl.clone()], vec![software, gl], vec![]] {
            let (setup, _, started) = setup(None, Platform::Linux, &there);
            assert_eq!(setup.instance_descriptor.backends, Backends::VULKAN | Backends::GL);
            // (Looking for the others did not start it.)
            assert_eq!(started, [Backends::VULKAN]);
        }
    }

    #[test]
    fn wgpu_backend_decides_and_nothing_is_started_to_look() {
        let there = [adapter(Backend::Vulkan, NVIDIA, DeviceType::DiscreteGpu)];
        for (named, backends) in [
            ("gl", Backends::GL),
            ("DX12, vk", Backends::DX12 | Backends::VULKAN),
            ("vulkan,nonsense", Backends::VULKAN),
        ] {
            let (setup, _, started) = setup(Some(named), Platform::Linux, &there);
            assert_eq!(setup.instance_descriptor.backends, backends, "{named}");
            assert!(started.is_empty(), "{named}");
        }
    }

    #[test]
    fn wgpu_backend_naming_no_backend_is_as_not_set_and_said() {
        let there = [adapter(Backend::Vulkan, NVIDIA, DeviceType::DiscreteGpu)];
        for (named, said) in [("", false), ("nonsense", true)] {
            let (setup, report, _) = setup(Some(named), Platform::Linux, &there);
            assert_eq!(setup.instance_descriptor.backends, Backends::VULKAN, "{named:?}");
            let mut viewer = Viewer::new(crate::Settings::default(), Box::new(crate::NoDialogs));
            let before = viewer.log.len();
            report.tell(&mut viewer);
            let told: Vec<&str> = viewer.log[before..].iter().map(|l| l.text.as_str()).collect();
            assert_eq!(told.iter().any(|t| t.contains("nonsense")), said, "{told:?}");
        }
    }

    #[test]
    fn the_rest_of_the_setup_stays() {
        let mut given = WgpuSetupCreateNew::without_display_handle();
        given.instance_descriptor.flags = wgpu::InstanceFlags::DEBUG;
        given.power_preference = PowerPreference::LowPower;
        let device = given.device_descriptor.clone();
        let (setup, _) = window_setup_for(given, None, Platform::Linux, |_| Vec::new());
        assert_eq!(setup.instance_descriptor.flags, wgpu::InstanceFlags::DEBUG);
        assert_eq!(setup.power_preference, PowerPreference::LowPower);
        assert!(Arc::ptr_eq(&setup.device_descriptor, &device));
        assert!(setup.native_adapter_selector.is_some());
    }

    #[test]
    fn an_amd_gpu_on_windows_is_taken_through_direct3d_12() {
        let gpu = |b| (adapter(b, backend::AMD, DeviceType::DiscreteGpu), true);
        let there = [gpu(Backend::Vulkan), gpu(Backend::Dx12)];
        let (taken, why) = pick(&there, false, Platform::Windows).unwrap();
        assert_eq!((taken.backend, why.why), (Backend::Dx12, backend::Why::AmdOnWindows));
        // WGPU_BACKEND decides over it.
        let (taken, why) = pick(&there, true, Platform::Windows).unwrap();
        assert_eq!((taken.backend, why.asked_for()), (Backend::Vulkan, true));
        // Another maker's stays with wgpu's order.
        let gpu = |b| (adapter(b, NVIDIA, DeviceType::DiscreteGpu), true);
        let there = [gpu(Backend::Vulkan), gpu(Backend::Dx12)];
        assert_eq!(pick(&there, false, Platform::Windows).unwrap().0.backend, Backend::Vulkan);
    }

    #[test]
    fn an_adapter_that_cannot_draw_to_the_window_is_passed_over() {
        let discrete = adapter(Backend::Vulkan, NVIDIA, DeviceType::DiscreteGpu);
        let integrated = adapter(Backend::Vulkan, 0x8086, DeviceType::IntegratedGpu);
        let there = [(discrete.clone(), false), (integrated.clone(), true)];
        assert_eq!(pick(&there, false, Platform::Linux).unwrap().0, integrated);
        let there = [(integrated, true), (discrete.clone(), true)];
        assert_eq!(pick(&there, false, Platform::Linux).unwrap().0, discrete);
    }

    #[test]
    fn without_an_adapter_the_error_says_what_was_found_and_the_way_out() {
        let there = [(adapter(Backend::Vulkan, NVIDIA, DeviceType::DiscreteGpu), false)];
        let error = pick(&there, false, Platform::Linux).unwrap_err();
        assert!(error.contains("Vulkan") && error.contains("WGPU_BACKEND"), "{error}");
        assert!(pick(&[], false, Platform::Linux).unwrap_err().contains("none"));
    }

    #[test]
    fn a_fallback_is_warned_of_unless_it_was_asked_for() {
        let gl = [(adapter(Backend::Gl, NVIDIA, DeviceType::Other), true)];
        let (info, why) = pick(&gl, false, Platform::Linux).unwrap();
        let said = fallback_said(&info, &why, Platform::Linux).unwrap();
        assert!(said.contains("OpenGL") && said.contains("Vulkan driver"), "{said}");
        let (info, why) = pick(&gl, true, Platform::Linux).unwrap();
        assert_eq!(fallback_said(&info, &why, Platform::Linux), None);
        let gpu = [(adapter(Backend::Vulkan, NVIDIA, DeviceType::DiscreteGpu), true)];
        let (info, why) = pick(&gpu, false, Platform::Linux).unwrap();
        assert_eq!(fallback_said(&info, &why, Platform::Linux), None);
    }

    /// The setup opens a device through egui-wgpu (with no window) on this
    /// machine's GPU, on one of the backends it was given.
    #[test]
    fn the_setup_opens_a_device() {
        mg_testkit::gpu::hold();
        if mg_render::Gpu::headless().is_none() {
            eprintln!("skipped: no GPU adapter");
            return;
        }
        let (setup, report) = window_setup(WgpuSetupCreateNew::without_display_handle());
        let backends = setup.instance_descriptor.backends;
        let rs = egui_kittest::wgpu::create_render_state(
            egui_wgpu::WgpuSetup::CreateNew(setup),
            egui_wgpu::RendererOptions::PREDICTABLE,
        );
        let info = rs.adapter.get_info();
        assert!(backends.contains(info.backend.into()), "{info:?} of {backends:?}");
        let taken = report.0.lock().unwrap().taken.clone().expect("the selector ran");
        assert!(taken.contains(backend::backend_name(info.backend)), "{taken}");
        println!("{backends:?}: {taken}");
    }
}
