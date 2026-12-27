// SPDX-License-Identifier: GPL-3.0-or-later
//! Isolated Vulkan device probe used by `preflight.rs`.
//!
//! Running `vkCreateInstance` inside a short-lived helper invocation (`--probe-vulkan`) keeps third-party Vulkan layers or buggy
//! drivers from tearing down the launcher window or unloading active driver threads inside the GUI process. When the first pass
//! fails, crashes, times out, or only exposes a software renderer, it collects loader diagnostics (`VK_LOADER_DEBUG`, environment
//! variables, and Windows Vulkan registry entries) and retries once with all Vulkan layers disabled (`VK_LOADER_LAYERS_DISABLE=~all~`).

use super::{parse_gpu, Gpu, Vulkan};
use serde::{Deserialize, Serialize};
use std::ffi::c_void;
use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub const PROBE_ARG: &str = "--probe-vulkan";
const SENTINEL: &str = "PKP_VK_PROBE_V1 ";
const PROBE_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_STDERR_LINES: usize = 24;
const MAX_STDERR_BYTES: usize = 4096;
const MAX_LAYERS: usize = 64;
const LAYER_PROPS_BYTES: usize = 520;

const VK_ENV_VARS: &[&str] = &[
    "VK_INSTANCE_LAYERS",
    "VK_LAYER_PATH",
    "VK_ADD_LAYER_PATH",
    "VK_IMPLICIT_LAYER_PATH",
    "VK_ADD_IMPLICIT_LAYER_PATH",
    "VK_LOADER_LAYERS_ENABLE",
    "VK_LOADER_LAYERS_DISABLE",
    "VK_ICD_FILENAMES",
    "VK_DRIVER_FILES",
    "RESHADE_BASE_PATH_OVERRIDE",
    "ENABLE_VKBASALT",
    "MANGOHUD",
];

const LAYER_ENV_REMOVES: &[&str] = &[
    "VK_INSTANCE_LAYERS",
    "VK_LOADER_LAYERS_ENABLE",
    "VK_LAYER_PATH",
    "VK_ADD_LAYER_PATH",
    "VK_IMPLICIT_LAYER_PATH",
    "VK_ADD_IMPLICIT_LAYER_PATH",
    "ENABLE_VK_LAYER_RESHADE",
    "ENABLE_VKBASALT",
    "MANGOHUD",
];

static USE_CHILD_PROBE: AtomicBool = AtomicBool::new(false);

pub fn enable_child_probe() {
    USE_CHILD_PROBE.store(true, Ordering::Relaxed);
}

pub struct ProbeOutput {
    pub vulkan: Vulkan,
    pub notes: Vec<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
struct DirectResult {
    vulkan: Vulkan,
    loader_version: Option<(u32, u32, u32)>,
    layers: Vec<String>,
    loader_path: Option<String>,
}

struct ChildOutcome {
    result: Option<DirectResult>,
    status: Option<i32>,
    timed_out: bool,
    spawn_err: Option<String>,
    stderr: String,
}

pub use sys::LOADER_NAME;

/// vkGetInstanceProcAddr
type GetProc = unsafe extern "system" fn(*mut c_void, *const u8) -> *mut c_void;

/// Runs the Vulkan probe: in-process unless `enable_child_probe()` was called (GUI launcher startup).
pub fn probe() -> ProbeOutput {
    if !USE_CHILD_PROBE.load(Ordering::Relaxed) {
        let direct = probe_direct();
        return ProbeOutput { vulkan: direct.vulkan, notes: Vec::new() };
    }

    let pass1 = run_child_once(false);
    if let Some(ref res) = pass1.result {
        if matches!(res.vulkan, Vulkan::Gpus(_)) && !should_retry_without_layers(&res.vulkan) {
            return ProbeOutput { vulkan: res.vulkan.clone(), notes: Vec::new() };
        }
        if let Vulkan::NoLoader(_) = res.vulkan {
            let mut notes = Vec::new();
            append_direct_details(&mut notes, "pass 1", res);
            append_stderr(&mut notes, "pass 1 loader", &pass1.stderr);
            return ProbeOutput { vulkan: res.vulkan.clone(), notes };
        }
    }

    let mut notes = Vec::new();
    notes.push(describe_outcome("pass 1", &pass1));
    if let Some(ref res) = pass1.result {
        append_direct_details(&mut notes, "pass 1", res);
    }
    notes.extend(collect_env_notes());
    notes.extend(sys::registry_notes());
    append_stderr(&mut notes, "pass 1 loader", &pass1.stderr);

    let pass2 = run_child_once(true);
    let pass1_gpus_only_software = matches!(pass1.result.as_ref().map(|r| &r.vulkan), Some(Vulkan::Gpus(_)));
    if let Some(ref res2) = pass2.result {
        if let Vulkan::Gpus(ref g2) = res2.vulkan {
            let accepted = if pass1_gpus_only_software { has_real_gpu(g2) } else { !g2.is_empty() };
            if accepted {
                let names = format_gpu_list(g2);
                notes.push(format!("retry without Vulkan layers (VK_LOADER_LAYERS_DISABLE=~all~) succeeded: {names}"));
                for note in &notes {
                    diagnostic!("preflight vulkan: {note}");
                }
                return ProbeOutput { vulkan: res2.vulkan.clone(), notes };
            }
        }
    }

    notes.push(describe_outcome("pass 2 (layers disabled)", &pass2));
    if let Some(ref res2) = pass2.result {
        append_direct_details(&mut notes, "pass 2", res2);
    }
    append_stderr(&mut notes, "pass 2 loader", &pass2.stderr);
    for note in &notes {
        diagnostic!("preflight vulkan: {note}");
    }

    let final_vulkan = if let Some(res1) = pass1.result {
        res1.vulkan
    } else if let Some(res2) = pass2.result {
        res2.vulkan
    } else if pass1.timed_out {
        Vulkan::Failed("Vulkan probe timed out".into())
    } else if let Some(code) = pass1.status {
        Vulkan::Failed(format!("Vulkan probe exited unexpectedly (status {code})"))
    } else if let Some(err) = pass1.spawn_err {
        Vulkan::Failed(format!("Vulkan probe could not start ({err})"))
    } else {
        Vulkan::Failed("Vulkan probe did not return a result".into())
    };
    ProbeOutput { vulkan: final_vulkan, notes }
}

/// Entry point for the isolated `--probe-vulkan` child process.
pub fn run_probe_child() -> i32 {
    use std::io::Write;
    let res = probe_direct();
    match serde_json::to_string(&res) {
        Ok(json) => {
            println!("{SENTINEL}{json}");
            let _ = std::io::stdout().flush();
            0
        }
        Err(e) => {
            eprintln!("preflight vulkan: failed to serialize probe result: {e}");
            2
        }
    }
}

fn has_real_gpu(gpus: &[Gpu]) -> bool {
    gpus.iter().any(|g| !g.software)
}

fn format_gpu_list(gpus: &[Gpu]) -> String {
    gpus.iter()
        .map(|g| format!("{} (Vulkan {}.{}{})", g.name, g.api.0, g.api.1, if g.software { ", software" } else { "" }))
        .collect::<Vec<_>>()
        .join("; ")
}

fn describe_outcome(label: &str, out: &ChildOutcome) -> String {
    if let Some(ref res) = out.result {
        match &res.vulkan {
            Vulkan::Gpus(g) => format!("{label}: enumerated {}", format_gpu_list(g)),
            Vulkan::NoLoader(e) => format!("{label}: loader missing ({e})"),
            Vulkan::Failed(e) => format!("{label}: {e}"),
        }
    } else if out.timed_out {
        format!("{label}: timed out after {}s", PROBE_TIMEOUT.as_secs())
    } else if let Some(ref e) = out.spawn_err {
        format!("{label}: failed to spawn probe ({e})")
    } else if let Some(code) = out.status {
        format!("{label}: exited with status {code} without output")
    } else {
        format!("{label}: ended without output")
    }
}

fn append_direct_details(notes: &mut Vec<String>, label: &str, res: &DirectResult) {
    if let Some(ref p) = res.loader_path {
        notes.push(format!("{label} loader path: {p}"));
    }
    if let Some((maj, min, patch)) = res.loader_version {
        notes.push(format!("{label} loader version: {maj}.{min}.{patch}"));
    }
    if !res.layers.is_empty() {
        notes.push(format!("{label} instance layers ({}): {}", res.layers.len(), res.layers.join(", ")));
    }
}

fn append_stderr(notes: &mut Vec<String>, label: &str, stderr: &str) {
    for line in cap_stderr_lines(stderr, MAX_STDERR_LINES, MAX_STDERR_BYTES) {
        notes.push(format!("{label}: {line}"));
    }
}

fn collect_env_notes() -> Vec<String> {
    let mut out = Vec::new();
    for key in VK_ENV_VARS {
        if let Ok(val) = std::env::var(key) {
            if !val.is_empty() {
                out.push(format!("env {key}={val}"));
            }
        }
    }
    out
}

fn run_child_once(disable_layers: bool) -> ChildOutcome {
    let exe = match std::env::current_exe() {
        Ok(p) => p,
        Err(e) => {
            return ChildOutcome { result: None, status: None, timed_out: false, spawn_err: Some(e.to_string()), stderr: String::new() };
        }
    };
    // Intentionally bypass host::command so a Linux AppImage keeps the LD_LIBRARY_PATH its own binary needs to start.
    let mut cmd = Command::new(exe);
    cmd.arg(PROBE_ARG)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("VK_LOADER_DEBUG", "error,warn");
    if disable_layers {
        cmd.env("VK_LOADER_LAYERS_DISABLE", "~all~");
        for key in LAYER_ENV_REMOVES {
            cmd.env_remove(key);
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            return ChildOutcome { result: None, status: None, timed_out: false, spawn_err: Some(e.to_string()), stderr: String::new() };
        }
    };
    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();
    let stdout_thread = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut r) = stdout_pipe {
            let _ = r.read_to_end(&mut buf);
        }
        String::from_utf8_lossy(&buf).into_owned()
    });
    let stderr_thread = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut r) = stderr_pipe {
            let _ = r.read_to_end(&mut buf);
        }
        String::from_utf8_lossy(&buf).into_owned()
    });

    let deadline = Instant::now() + PROBE_TIMEOUT;
    let mut timed_out = false;
    let mut status = None;
    loop {
        match child.try_wait() {
            Ok(Some(st)) => {
                status = st.code();
                break;
            }
            Ok(None) => {
                if Instant::now() >= deadline {
                    timed_out = true;
                    let _ = child.kill();
                    let _ = child.wait();
                    break;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(_) => break,
        }
    }
    let stdout = stdout_thread.join().unwrap_or_default();
    let stderr = stderr_thread.join().unwrap_or_default();
    let result = parse_probe_stdout(&stdout);
    ChildOutcome { result, status, timed_out, spawn_err: None, stderr }
}

/// Pure helper: clamps loader API version to at most 1.3 (matching the game runtime) while letting older GPUs enumerate.
fn requested_api_version(loader: Option<(u32, u32, u32)>) -> u32 {
    let (maj, min) = match loader {
        None => (1, 0),
        Some((maj, min, _)) if (maj, min) > (1, 3) => (1, 3),
        Some((maj, min, _)) => (maj, min),
    };
    (maj << 22) | (min << 12)
}

fn should_retry_without_layers(v: &Vulkan) -> bool {
    match v {
        Vulkan::NoLoader(_) => false,
        Vulkan::Failed(_) => true,
        Vulkan::Gpus(g) => g.iter().all(|x| x.software),
    }
}

fn parse_probe_stdout(stdout: &str) -> Option<DirectResult> {
    stdout.lines().rev().find_map(|line| {
        let json = line.trim().strip_prefix(SENTINEL)?;
        serde_json::from_str(json).ok()
    })
}

fn parse_layer_names(buf: &[u8], count: usize) -> Vec<String> {
    let mut names = Vec::new();
    let max_items = count.min(MAX_LAYERS).min(buf.len() / LAYER_PROPS_BYTES);
    for i in 0..max_items {
        let base = i * LAYER_PROPS_BYTES;
        let field = &buf[base..base + 256];
        let end = field.iter().position(|&b| b == 0).unwrap_or(field.len());
        let name = String::from_utf8_lossy(&field[..end]).trim().to_string();
        if !name.is_empty() {
            names.push(name);
        }
    }
    names
}

fn cap_stderr_lines(stderr: &str, max_lines: usize, max_bytes: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut used = 0usize;
    for raw in stderr.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if out.len() >= max_lines || used >= max_bytes {
            break;
        }
        let room = max_bytes - used;
        let kept = if line.len() <= room {
            line.to_string()
        } else {
            let mut end = room;
            while end > 0 && !line.is_char_boundary(end) {
                end -= 1;
            }
            line[..end].to_string()
        };
        if kept.is_empty() {
            break;
        }
        used += kept.len();
        out.push(kept);
    }
    out
}

fn probe_direct() -> DirectResult {
    sys::probe_direct()
}

/// Makes an instance through the loader's vkGetInstanceProcAddr and lists its devices. The loader runs the driver in this
/// process. The Windows and non-Windows probes share it.
unsafe fn list_gpus(gpa: GetProc) -> (Vulkan, Option<(u32, u32, u32)>, Vec<String>) {
    #[repr(C)]
    struct AppInfo {
        s_type: u32,
        next: *const c_void,
        app_name: *const u8,
        app_version: u32,
        engine_name: *const u8,
        engine_version: u32,
        api_version: u32,
    }
    #[repr(C)]
    struct InstanceInfo {
        s_type: u32,
        next: *const c_void,
        flags: u32,
        app: *const AppInfo,
        layers: u32,
        layer_names: *const *const u8,
        exts: u32,
        ext_names: *const *const u8,
    }
    type EnumVersion = unsafe extern "system" fn(*mut u32) -> i32;
    type EnumLayers = unsafe extern "system" fn(*mut u32, *mut u8) -> i32;
    type Create = unsafe extern "system" fn(*const InstanceInfo, *const c_void, *mut *mut c_void) -> i32;
    type Enum = unsafe extern "system" fn(*mut c_void, *mut u32, *mut *mut c_void) -> i32;
    type Props = unsafe extern "system" fn(*mut c_void, *mut u64);
    type Destroy = unsafe extern "system" fn(*mut c_void, *const c_void);

    let loader_version = {
        let fn_ptr = gpa(std::ptr::null_mut(), b"vkEnumerateInstanceVersion\0".as_ptr());
        if !fn_ptr.is_null() {
            let enum_ver: EnumVersion = std::mem::transmute(fn_ptr);
            let mut v = 0u32;
            if enum_ver(&mut v) == 0 {
                Some(((v >> 22) & 0x7F, (v >> 12) & 0x3FF, v & 0xFFF))
            } else {
                None
            }
        } else {
            None
        }
    };

    let layers = {
        let fn_ptr = gpa(std::ptr::null_mut(), b"vkEnumerateInstanceLayerProperties\0".as_ptr());
        if !fn_ptr.is_null() {
            let enum_layers: EnumLayers = std::mem::transmute(fn_ptr);
            let mut count = 0u32;
            if enum_layers(&mut count, std::ptr::null_mut()) == 0 && count > 0 {
                let capped = (count as usize).min(MAX_LAYERS);
                let mut words = vec![0u32; capped * (LAYER_PROPS_BYTES / 4)];
                let mut got = capped as u32;
                let rc = enum_layers(&mut got, words.as_mut_ptr() as *mut u8);
                if rc >= 0 {
                    let bytes: &[u8] = std::slice::from_raw_parts(words.as_ptr() as *const u8, words.len() * 4);
                    parse_layer_names(bytes, got as usize)
                } else {
                    Vec::new()
                }
            } else {
                Vec::new()
            }
        } else {
            Vec::new()
        }
    };

    let create = gpa(std::ptr::null_mut(), b"vkCreateInstance\0".as_ptr());
    if create.is_null() {
        return (Vulkan::Failed("the Vulkan loader has no vkCreateInstance".into()), loader_version, layers);
    }
    let create: Create = std::mem::transmute(create);
    let app = AppInfo {
        s_type: 0, // VK_STRUCTURE_TYPE_APPLICATION_INFO
        next: std::ptr::null(),
        app_name: b"Dittobyte\0".as_ptr(),
        app_version: 1,
        engine_name: b"Dittobyte\0".as_ptr(),
        engine_version: 1,
        api_version: requested_api_version(loader_version),
    };
    let info = InstanceInfo {
        s_type: 1, // VK_STRUCTURE_TYPE_INSTANCE_CREATE_INFO
        next: std::ptr::null(),
        flags: 0,
        app: &app,
        layers: 0,
        layer_names: std::ptr::null(),
        exts: 0,
        ext_names: std::ptr::null(),
    };
    let mut inst: *mut c_void = std::ptr::null_mut();
    let rc = create(&info, std::ptr::null(), &mut inst);
    if rc != 0 || inst.is_null() {
        return (Vulkan::Failed(format!("vkCreateInstance failed (VkResult {}): no working Vulkan driver", rc)), loader_version, layers);
    }
    let enumerate = gpa(inst, b"vkEnumeratePhysicalDevices\0".as_ptr());
    let props = gpa(inst, b"vkGetPhysicalDeviceProperties\0".as_ptr());
    let destroy = gpa(inst, b"vkDestroyInstance\0".as_ptr());
    let mut gpus = Vec::new();
    if !enumerate.is_null() && !props.is_null() {
        let enumerate: Enum = std::mem::transmute(enumerate);
        let props: Props = std::mem::transmute(props);
        let mut n = 0u32;
        if enumerate(inst, &mut n, std::ptr::null_mut()) == 0 && n > 0 {
            let mut devs = vec![std::ptr::null_mut::<c_void>(); n as usize];
            if enumerate(inst, &mut n, devs.as_mut_ptr()) >= 0 {
                for d in devs.iter().take(n as usize) {
                    // VkPhysicalDeviceProperties is 824 bytes
                    let mut buf = [0u64; 128];
                    props(*d, buf.as_mut_ptr());
                    let bytes: Vec<u8> = buf.iter().flat_map(|x| x.to_le_bytes()).collect();
                    if let Some(g) = parse_gpu(&bytes) {
                        gpus.push(g);
                    }
                }
            }
        }
    }
    if !destroy.is_null() {
        let destroy: Destroy = std::mem::transmute(destroy);
        destroy(inst, std::ptr::null());
    }
    let vk = if gpus.is_empty() {
        Vulkan::Failed("The Vulkan loader found no graphics device".into())
    } else {
        Vulkan::Gpus(gpus)
    };
    (vk, loader_version, layers)
}

#[cfg(windows)]
mod sys {
    use super::{DirectResult, GetProc};
    use crate::preflight::Vulkan;
    use std::ffi::c_void;

    pub const LOADER_NAME: &str = "vulkan-1.dll";

    extern "system" {
        fn LoadLibraryExW(name: *const u16, file: *mut c_void, flags: u32) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
        fn GetModuleFileNameW(module: *mut c_void, buf: *mut u16, size: u32) -> u32;
    }
    #[link(name = "advapi32")]
    extern "system" {
        fn RegOpenKeyExW(key: isize, sub: *const u16, opts: u32, sam: u32, out: *mut isize) -> i32;
        fn RegEnumValueW(key: isize, index: u32, name: *mut u16, name_len: *mut u32, res: *mut u32, ty: *mut u32, data: *mut u8, data_len: *mut u32) -> i32;
        fn RegCloseKey(key: isize) -> i32;
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn module_path(dll: *mut c_void) -> Option<String> {
        let mut buf = vec![0u16; 512];
        let len = unsafe { GetModuleFileNameW(dll, buf.as_mut_ptr(), buf.len() as u32) };
        if len == 0 || len as usize >= buf.len() {
            return None;
        }
        Some(String::from_utf16_lossy(&buf[..len as usize]))
    }

    /// Loads vulkan-1.dll from System32 and lists its devices (super::list_gpus).
    /// The loader stays loaded: unloading it can tear down active graphics driver threads.
    pub fn probe_direct() -> DirectResult {
        const LOAD_LIBRARY_SEARCH_SYSTEM32: u32 = 0x800;
        unsafe {
            let dll = LoadLibraryExW(wide(LOADER_NAME).as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
            if dll.is_null() {
                return DirectResult {
                    vulkan: Vulkan::NoLoader(std::io::Error::last_os_error().to_string()),
                    loader_version: None,
                    layers: Vec::new(),
                    loader_path: None,
                };
            }
            let loader_path = module_path(dll);
            let gpa = GetProcAddress(dll, b"vkGetInstanceProcAddr\0".as_ptr());
            if gpa.is_null() {
                return DirectResult {
                    vulkan: Vulkan::Failed("vulkan-1.dll has no vkGetInstanceProcAddr".into()),
                    loader_version: None,
                    layers: Vec::new(),
                    loader_path,
                };
            }
            let (vulkan, loader_version, layers) = super::list_gpus(std::mem::transmute::<*mut c_void, GetProc>(gpa));
            DirectResult { vulkan, loader_version, layers, loader_path }
        }
    }

    /// Read-only dump of Khronos Vulkan implicit layer and ICD driver registry entries for setup.log diagnostics.
    pub fn registry_notes() -> Vec<String> {
        const HKLM: isize = 0x8000_0002u32 as i32 as isize;
        const HKCU: isize = 0x8000_0001u32 as i32 as isize;
        const KEY_READ: u32 = 0x20019;
        const REG_DWORD: u32 = 4;
        const MAX_VALUES: u32 = 32;

        let keys = [
            (HKLM, "HKLM", r"SOFTWARE\Khronos\Vulkan\ImplicitLayers"),
            (HKCU, "HKCU", r"SOFTWARE\Khronos\Vulkan\ImplicitLayers"),
            (HKLM, "HKLM", r"SOFTWARE\Khronos\Vulkan\Drivers"),
            (HKCU, "HKCU", r"SOFTWARE\Khronos\Vulkan\Drivers"),
        ];
        let mut out = Vec::new();
        for (hive, hive_name, sub) in keys {
            let mut key = 0isize;
            if unsafe { RegOpenKeyExW(hive, wide(sub).as_ptr(), 0, KEY_READ, &mut key) } != 0 {
                continue;
            }
            let mut entries = Vec::new();
            for index in 0..MAX_VALUES {
                let mut name_buf = vec![0u16; 512];
                let mut name_len = name_buf.len() as u32;
                let mut ty = 0u32;
                let mut data = [0u8; 8];
                let mut data_len = data.len() as u32;
                let rc = unsafe { RegEnumValueW(key, index, name_buf.as_mut_ptr(), &mut name_len, std::ptr::null_mut(), &mut ty, data.as_mut_ptr(), &mut data_len) };
                if rc != 0 {
                    break;
                }
                let name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
                if ty == REG_DWORD && data_len >= 4 {
                    let val = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
                    entries.push(format!("{name}={val}"));
                } else {
                    entries.push(name);
                }
            }
            unsafe { RegCloseKey(key) };
            if !entries.is_empty() {
                out.push(format!("reg {hive_name}\\{sub}: {}", entries.join("; ")));
            }
        }
        out
    }
}

#[cfg(not(windows))]
mod sys {
    use super::{DirectResult, GetProc};
    use crate::preflight::Vulkan;

    pub const LOADER_NAME: &str = "libvulkan.so.1";

    /// Loads libvulkan.so.1 and lists its devices (super::list_gpus). The loader stays loaded: unloading it can unload a
    /// driver (NVIDIA's) that still has threads running.
    pub fn probe_direct() -> DirectResult {
        unsafe {
            let lib = libc::dlopen(c"libvulkan.so.1".as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL);
            if lib.is_null() {
                let err = libc::dlerror();
                let msg = if err.is_null() { "not found".into() } else { std::ffi::CStr::from_ptr(err).to_string_lossy().into_owned() };
                return DirectResult { vulkan: Vulkan::NoLoader(msg), loader_version: None, layers: Vec::new(), loader_path: None };
            }
            let gpa = libc::dlsym(lib, c"vkGetInstanceProcAddr".as_ptr());
            if gpa.is_null() {
                return DirectResult {
                    vulkan: Vulkan::Failed("libvulkan.so.1 has no vkGetInstanceProcAddr".into()),
                    loader_version: None,
                    layers: Vec::new(),
                    loader_path: None,
                };
            }
            let (vulkan, loader_version, layers) = super::list_gpus(std::mem::transmute::<*mut libc::c_void, GetProc>(gpa));
            DirectResult { vulkan, loader_version, layers, loader_path: None }
        }
    }

    pub fn registry_notes() -> Vec<String> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requested_api_version_clamps_to_1_3() {
        assert_eq!(requested_api_version(None), 1 << 22);
        assert_eq!(requested_api_version(Some((1, 0, 0))), 1 << 22);
        assert_eq!(requested_api_version(Some((1, 2, 180))), (1 << 22) | (2 << 12));
        assert_eq!(requested_api_version(Some((1, 3, 250))), (1 << 22) | (3 << 12));
        assert_eq!(requested_api_version(Some((1, 4, 341))), (1 << 22) | (3 << 12));
    }

    #[test]
    fn parse_probe_stdout_extracts_sentinel_line() {
        let sample = DirectResult {
            vulkan: Vulkan::Gpus(vec![Gpu { name: "Test GPU".into(), api: (1, 4), software: false }]),
            loader_version: Some((1, 4, 300)),
            layers: vec!["VK_LAYER_test".into()],
            loader_path: Some(r"C:\Windows\System32\vulkan-1.dll".into()),
        };
        let json = serde_json::to_string(&sample).unwrap();
        assert_eq!(parse_probe_stdout(&format!("{SENTINEL}{json}\n")), Some(sample.clone()));
        assert_eq!(parse_probe_stdout(&format!("noise line\n{SENTINEL}{json}\r\ntrailing\n")), Some(sample));
        assert_eq!(parse_probe_stdout("no sentinel here\n"), None);
        assert_eq!(parse_probe_stdout(&format!("{SENTINEL}{{bad json\n")), None);
    }

    #[test]
    fn parse_layer_names_reads_records_and_skips_empty() {
        let mut buf = vec![0u8; LAYER_PROPS_BYTES * 3];
        buf[0..14].copy_from_slice(b"VK_LAYER_alpha");
        // record 1 left empty
        buf[LAYER_PROPS_BYTES * 2..LAYER_PROPS_BYTES * 2 + 13].copy_from_slice(b"VK_LAYER_beta");
        assert_eq!(parse_layer_names(&buf, 3), vec!["VK_LAYER_alpha", "VK_LAYER_beta"]);
        assert_eq!(parse_layer_names(&buf[..100], 1), Vec::<String>::new());
    }

    #[test]
    fn should_retry_without_layers_decision() {
        assert!(!should_retry_without_layers(&Vulkan::NoLoader("missing".into())));
        assert!(should_retry_without_layers(&Vulkan::Failed("VkResult -3".into())));
        assert!(should_retry_without_layers(&Vulkan::Gpus(vec![Gpu { name: "llvmpipe".into(), api: (1, 3), software: true }])));
        assert!(should_retry_without_layers(&Vulkan::Gpus(Vec::new())));
        assert!(!should_retry_without_layers(&Vulkan::Gpus(vec![
            Gpu { name: "llvmpipe".into(), api: (1, 3), software: true },
            Gpu { name: "Real GPU".into(), api: (1, 3), software: false },
        ])));
    }

    #[test]
    fn cap_stderr_lines_trims_and_bounds() {
        let lines = cap_stderr_lines("\n  first line  \n\nsecond line\nthird line\n", 2, 100);
        assert_eq!(lines, vec!["first line", "second line"]);
        let bytes = cap_stderr_lines("abcdef\nghijkl\n", 10, 8);
        assert_eq!(bytes, vec!["abcdef", "gh"]);
    }
}
