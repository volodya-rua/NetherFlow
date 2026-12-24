// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Sing's AI nets run on Linux and Android (ai.rs's ml): ONNX Runtime's own C library (Microsoft, MIT) — on Linux the
// one beside the engine (the app's: from Microsoft's package, see .github/workflows/linux.yml), else the system's; on
// Android the app's — opened the first time it's wanted. On the processor; each run's working memory given back after
// it (no arena, no plan kept: what SCNet needs while it works not held between its runs). Its functions by their places in its table
// (OrtApi, onnxruntime_c_api.h: the same from API 16 on — the table only grows).
use std::ffi::{c_char, c_void, CStr, CString};
use std::ptr::null_mut;
use std::sync::OnceLock;

pub type Result<T> = std::result::Result<T, String>;
pub const GPU: bool = false;
type P = *mut c_void;

const ERROR_MESSAGE: usize = 2;
const CREATE_ENV: usize = 3;
const CREATE_SESSION: usize = 7;
const RUN: usize = 9;
const CREATE_SESSION_OPTIONS: usize = 10;
const DISABLE_MEM_PATTERN: usize = 17;
const DISABLE_CPU_MEM_ARENA: usize = 19;
const OPTIMIZATION_LEVEL: usize = 23;
const INPUT_NAME: usize = 36;
const OUTPUT_NAME: usize = 37;
const CREATE_TENSOR: usize = 49;
const TENSOR_DATA: usize = 51;
const ELEMENT_COUNT: usize = 64;
const TYPE_AND_SHAPE: usize = 65;
const CPU_MEMORY_INFO: usize = 69;
const ALLOCATOR_FREE: usize = 76;
const DEFAULT_ALLOCATOR: usize = 78;
const RELEASE_STATUS: usize = 93;
const RELEASE_SESSION: usize = 95;
const RELEASE_VALUE: usize = 96;
const RELEASE_TYPE_AND_SHAPE: usize = 99;
const RELEASE_SESSION_OPTIONS: usize = 100;

struct Ort {
    t: *const P,
    env: P,
    mem: P,
    _lib: libloading::Library,
}
unsafe impl Send for Ort {}
unsafe impl Sync for Ort {}

// a function of the table, as the type it is
unsafe fn f<F: Copy>(o: &Ort, i: usize) -> F {
    std::mem::transmute_copy(&*o.t.add(i))
}

// a call's status: nothing (done), or its message
unsafe fn ok(o: &Ort, s: P) -> Result<()> {
    if s.is_null() {
        return Ok(());
    }
    let m = CStr::from_ptr(f::<unsafe extern "C" fn(P) -> *const c_char>(o, ERROR_MESSAGE)(s)).to_string_lossy().into_owned();
    f::<unsafe extern "C" fn(P)>(o, RELEASE_STATUS)(s);
    Err(m)
}

fn ort() -> Result<&'static Ort> {
    static O: OnceLock<Result<Ort>> = OnceLock::new();
    O.get_or_init(|| unsafe { open() }).as_ref().map_err(|e| e.clone())
}

unsafe fn open() -> Result<Ort> {
    let beside = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("libonnxruntime.so").into_os_string()));
    let lib = beside.into_iter().chain([std::ffi::OsString::from("libonnxruntime.so")]).find_map(|p| libloading::Library::new(p).ok()).ok_or("no ONNX Runtime here")?;
    let base = *lib.get::<unsafe extern "C" fn() -> *const P>(b"OrtGetApiBase\0").map_err(|e| e.to_string())?;
    let b = base();
    if b.is_null() {
        return Err("ONNX Runtime didn't start".into());
    }
    let t = std::mem::transmute::<P, unsafe extern "C" fn(u32) -> *const P>(*b)(16);
    if t.is_null() {
        return Err("ONNX Runtime too old (before 1.16)".into());
    }
    let mut o = Ort { t, env: null_mut(), mem: null_mut(), _lib: lib };
    let (mut env, mut mem) = (null_mut(), null_mut());
    ok(&o, f::<unsafe extern "C" fn(i32, *const c_char, *mut P) -> P>(&o, CREATE_ENV)(3, c"netherflow".as_ptr(), &mut env))?; // (errors only)
    ok(&o, f::<unsafe extern "C" fn(i32, i32, *mut P) -> P>(&o, CPU_MEMORY_INFO)(0, 0, &mut mem))?; // (the processor's own memory)
    (o.env, o.mem) = (env, mem);
    Ok(o)
}

// (asked by the app's probe: Sing's AI can be made here — a phone's app asks its own loader instead, SoundPlugin.ai:
// the library's not opened there till Sing's AI is used)
#[cfg(target_os = "linux")]
pub fn available() -> bool {
    ort().is_ok()
}

pub struct Net {
    s: P,
    i: CString,
    o: CString,
    shape: Vec<i64>,
}
unsafe impl Send for Net {}
impl Drop for Net {
    fn drop(&mut self) {
        if let Ok(o) = ort() {
            unsafe { f::<unsafe extern "C" fn(P)>(o, RELEASE_SESSION)(self.s) }
        }
    }
}

pub fn init() {}
pub fn rest(_: &Net) {}
pub fn wake(_: &mut Net) {}
pub fn on_gpu(_: &Net) -> Result<Net> {
    Err("no graphics card's ML here".into())
}

pub fn net(path: &str, shape: &[i64]) -> Result<Net> {
    unsafe { load(path, shape) }
}

unsafe fn load(path: &str, shape: &[i64]) -> Result<Net> {
    let o = ort()?;
    let p = CString::new(path).map_err(|e| e.to_string())?;
    let mut opt = null_mut();
    ok(o, f::<unsafe extern "C" fn(*mut P) -> P>(o, CREATE_SESSION_OPTIONS)(&mut opt))?;
    let mut s = null_mut();
    // (its basic rewrites only: the rest — layouts for x86's wide registers — made SCNet a little slower and bigger here)
    let made = ok(o, f::<unsafe extern "C" fn(P) -> P>(o, DISABLE_MEM_PATTERN)(opt))
        .and_then(|_| ok(o, f::<unsafe extern "C" fn(P) -> P>(o, DISABLE_CPU_MEM_ARENA)(opt)))
        .and_then(|_| ok(o, f::<unsafe extern "C" fn(P, i32) -> P>(o, OPTIMIZATION_LEVEL)(opt, 1)))
        .and_then(|_| ok(o, f::<unsafe extern "C" fn(P, *const c_char, P, *mut P) -> P>(o, CREATE_SESSION)(o.env, p.as_ptr(), opt, &mut s)));
    f::<unsafe extern "C" fn(P)>(o, RELEASE_SESSION_OPTIONS)(opt);
    made?;
    let mut n = Net { s, i: CString::default(), o: CString::default(), shape: shape.to_vec() }; // (its session let go if what follows fails)
    let name = |which: usize| -> Result<CString> {
        let (mut al, mut c): (P, *mut c_char) = (null_mut(), null_mut());
        ok(o, f::<unsafe extern "C" fn(*mut P) -> P>(o, DEFAULT_ALLOCATOR)(&mut al))?;
        ok(o, f::<unsafe extern "C" fn(P, usize, P, *mut *mut c_char) -> P>(o, which)(s, 0, al, &mut c))?;
        let v = CStr::from_ptr(c).to_owned();
        ok(o, f::<unsafe extern "C" fn(P, P) -> P>(o, ALLOCATOR_FREE)(al, c as P))?;
        Ok(v)
    };
    n.i = name(INPUT_NAME)?;
    n.o = name(OUTPUT_NAME)?;
    Ok(n)
}

pub fn infer(n: &Net, x: &[f32]) -> Result<Vec<f32>> {
    unsafe {
        let o = ort()?;
        let mut v = null_mut();
        ok(o, f::<unsafe extern "C" fn(P, P, usize, *const i64, usize, i32, *mut P) -> P>(o, CREATE_TENSOR)(o.mem, x.as_ptr() as P, x.len() * 4, n.shape.as_ptr(), n.shape.len(), 1, &mut v))?;
        let (ins, names_in, names_out, mut outs) = ([v], [n.i.as_ptr()], [n.o.as_ptr()], [null_mut()]);
        let ran = ok(o, f::<unsafe extern "C" fn(P, P, *const *const c_char, *const P, usize, *const *const c_char, usize, *mut P) -> P>(o, RUN)(n.s, null_mut(), names_in.as_ptr(), ins.as_ptr(), 1, names_out.as_ptr(), 1, outs.as_mut_ptr()));
        f::<unsafe extern "C" fn(P)>(o, RELEASE_VALUE)(v);
        ran?;
        let out = outs[0];
        let (mut info, mut count, mut d) = (null_mut(), 0usize, null_mut());
        let got = ok(o, f::<unsafe extern "C" fn(P, *mut P) -> P>(o, TYPE_AND_SHAPE)(out, &mut info))
            .and_then(|_| {
                let r = ok(o, f::<unsafe extern "C" fn(P, *mut usize) -> P>(o, ELEMENT_COUNT)(info, &mut count));
                f::<unsafe extern "C" fn(P)>(o, RELEASE_TYPE_AND_SHAPE)(info);
                r
            })
            .and_then(|_| ok(o, f::<unsafe extern "C" fn(P, *mut P) -> P>(o, TENSOR_DATA)(out, &mut d)))
            .map(|_| std::slice::from_raw_parts(d as *const f32, count).to_vec());
        f::<unsafe extern "C" fn(P)>(o, RELEASE_VALUE)(out);
        trim();
        got
    }
}

// what a run took, given back to the system at once: the C library keeps big freed blocks for later otherwise (on
// Linux ~0.45 GB still held once SCNet's done)
fn trim() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    unsafe {
        extern "C" {
            fn malloc_trim(pad: usize) -> i32;
        }
        malloc_trim(0);
    }
    #[cfg(target_os = "android")]
    unsafe {
        extern "C" {
            fn mallopt(param: i32, value: i32) -> i32;
        }
        mallopt(-101, 0); // (M_PURGE)
    }
}
