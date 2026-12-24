// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The pictures' programs: their sources, and on Windows the steps from WGSL to the graphics card's code — one file for
// the app (gfx.rs) and the build (build.rs), which compiles every one and puts the code inside the app.

pub const LOOKS: usize = 8;
pub(crate) const HEAD: &str = include_str!("wgsl/head.wgsl");
pub(crate) const TAIL: &str = include_str!("wgsl/tail.wgsl");
pub(crate) const VIS: &str = include_str!("wgsl/vis.wgsl");
/// The scenes a backdrop can be: a background (the app's THEMES, by name) or a theme's own.
pub const SCENES: &[(&str, &str)] = &[("Smoke", include_str!("wgsl/smoke.wgsl"))];
/// The other backgrounds (scenes.wgsl, then the user's own pictures, moving: scenes-word.wgsl, scenes-blue.wgsl,
/// scenes-glow.wgsl, scenes-water.wgsl …): each from its "//# Name" line to the next.
const MORE: &str = concat!(include_str!("wgsl/scenes.wgsl"), include_str!("wgsl/scenes-word.wgsl"), include_str!("wgsl/scenes-blue.wgsl"), include_str!("wgsl/scenes-glow.wgsl"), include_str!("wgsl/scenes-water.wgsl"), include_str!("wgsl/scenes-forms.wgsl"), include_str!("wgsl/scenes-space.wgsl"), include_str!("wgsl/scenes-light.wgsl"), include_str!("wgsl/scenes-depth.wgsl"), include_str!("wgsl/scenes-wall.wgsl"), include_str!("wgsl/themes.wgsl")); // (then the themes' own: themes.rs)
pub(crate) fn more() -> impl Iterator<Item = (&'static str, &'static str)> {
    // (split once: the scenes' 440 KB were read through at every gfx::scene — many times a frame, Settings' rows most)
    static MORE_SPLIT: std::sync::OnceLock<Vec<(&'static str, &'static str)>> = std::sync::OnceLock::new();
    MORE_SPLIT.get_or_init(|| MORE.split("\n//# ").skip(1).filter_map(|s| s.split_once('\n')).map(|(name, src)| (name.trim(), src)).collect()).iter().copied()
}
/// (scenes.wgsl's are all backgrounds: the corners darkened, the beat's breath — VIG — unless one says otherwise itself)
pub fn vig(src: String) -> String {
    if src.contains("const VIG") { src } else { format!("const VIG = true;\n{src}") }
}

/// A scene's whole program. (MOTION: how fast a scene that asks may move - a tenth with less motion asked for)
pub fn assemble(head: &str, src: &str, tail: &str, motion: bool) -> String {
    format!("{head}const MOTION = {};\n{src}{tail}", if motion { "1." } else { ".1" })
}

/// A scene's programs: (entry, a vertex one, the fragment one it's linked with).
#[cfg(windows)]
pub fn entries(dots: bool, cells: bool) -> Vec<(&'static str, bool, &'static str)> {
    let mut e = vec![("vs_full", true, "fs_bg"), ("fs_bg", false, "")];
    if dots {
        e.extend([("vs_dots", true, "fs_dots"), ("fs_dots", false, "")]);
    }
    if cells {
        e.push(("fs_cells", false, ""));
    }
    e
}

/// What a shipped program is found by: its whole WGSL and its entry (the same hasher in the build and the app, one
/// compiler's).
#[cfg(windows)]
pub fn key(src: &str, entry: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (src, entry).hash(&mut h);
    h.finish()
}

#[cfg(windows)]
pub fn parse(src: &str) -> Option<(naga::Module, naga::valid::ModuleInfo)> {
    let module = naga::front::wgsl::parse_str(src).ok()?;
    let info = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&module).ok()?;
    Some((module, info))
}

/// One entry's HLSL, its name in it, and the compiler's target.
#[cfg(windows)]
pub fn hlsl(module: &naga::Module, info: &naga::valid::ModuleInfo, options: &naga::back::hlsl::Options, entry: &str, vertex: bool, with: &str) -> Option<(String, String, &'static str)> {
    use naga::back::hlsl;
    let mut src = String::new();
    let stage = if vertex { naga::ShaderStage::Vertex } else { naga::ShaderStage::Fragment };
    let pipeline = hlsl::PipelineOptions { entry_point: Some((stage, entry.to_string())) };
    let frag = if with.is_empty() { None } else { Some(hlsl::FragmentEntryPoint::new(module, with)?) };
    let mut names = hlsl::Writer::new(&mut src, options, &pipeline).write(module, info, frag.as_ref()).ok()?;
    let real = names.entry_point_names.pop()?.ok()?;
    Some((src, real, if vertex { "vs_5_1" } else { "ps_5_1" }))
}

// (wgpu-hal 30's own choices for gfx.rs `layout`'s shape: dx12/device.rs create_pipeline_layout)
#[cfg(windows)]
pub fn options(phone: bool) -> naga::back::hlsl::Options {
    use naga::back::hlsl;
    let at = |space, register| hlsl::BindTarget { space, register, binding_array_size: None, dynamic_storage_buffer_offsets_index: None, restrict_indexing: false };
    let of = |binding| naga::ResourceBinding { group: 0, binding };
    let textures: &[u32] = if phone { &[2, 3, 6] } else { &[2, 3] };
    let mut binding_map = hlsl::BindingMap::default();
    binding_map.insert(of(0), at(0, 0));
    for (r, b) in textures.iter().enumerate() {
        binding_map.insert(of(*b), at(0, r as u32));
    }
    binding_map.insert(of(1), at(255, 0));
    let mut sampler_buffer_binding_map = hlsl::SamplerIndexBufferBindingMap::default();
    sampler_buffer_binding_map.insert(hlsl::SamplerIndexBufferKey { group: 0 }, at(0, textures.len() as u32));
    hlsl::Options {
        shader_model: hlsl::ShaderModel::V5_1,
        binding_map,
        fake_missing_bindings: false,
        special_constants_binding: Some(at(0, 1)),
        sampler_heap_target: hlsl::SamplerHeapBindTargets { standard_samplers: at(0, 0), comparison_samplers: at(0, 2048) },
        sampler_buffer_binding_map,
        zero_initialize_workgroup_memory: true,
        restrict_indexing: true,
        force_loop_bounding: true,
        mesh_shader_primitive_indices_clamp: true,
        ray_query_initialization_tracking: true,
        immediates_target: None,
        dynamic_storage_buffer_offsets_targets: Default::default(),
        external_texture_binding_map: Default::default(),
        task_dispatch_limits: None,
    }
}

#[cfg(windows)]
pub fn fxc(source: &str, entry: &str, target: &str) -> Option<Vec<u8>> {
    use windows::core::PCSTR;
    use windows::Win32::Graphics::Direct3D::{Fxc, ID3DBlob};
    let z = |s: &str| std::ffi::CString::new(s).ok();
    let (entry, target) = (z(entry)?, z(target)?);
    let (mut code, mut said): (Option<ID3DBlob>, Option<ID3DBlob>) = (None, None);
    unsafe {
        Fxc::D3DCompile(source.as_ptr().cast(), source.len(), PCSTR::null(), None, None, PCSTR(entry.as_ptr().cast()), PCSTR(target.as_ptr().cast()), Fxc::D3DCOMPILE_ENABLE_STRICTNESS, 0, &mut code, Some(&mut said)).ok()?;
        let code = code?;
        Some(std::slice::from_raw_parts(code.GetBufferPointer().cast::<u8>(), code.GetBufferSize()).to_vec())
    }
}
