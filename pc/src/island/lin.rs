// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// Linux's notifications, the screen kept on, and its SIGTERM (toast.rs and desktop.rs on Windows).
// Notifications: org.freedesktop.Notifications over the session's D-Bus — GNOME's, KDE's, any desktop's — through the
// system's own libdbus, opened at the first one (as the sound engine opens it for the media controls), not linked: a
// system without it shows none. Under the app's name and icon (its netherflow.desktop, or the AppImage's own picture).
// With no action of its own, a click is the desktop's: GNOME brings NetherFlow's window up itself — on Wayland an app
// can't (winit's focus request does nothing there). ponytail: so which one was clicked isn't heard (its tag); a
// "default" action and the ActivationToken that comes with it, when one has to lead somewhere (an update's: Settings).
// SIGTERM (logging out, shutting down, systemd, kill): the app closes as its window's close button closes it, what it
// keeps saved first (close_on_term), instead of dying where it stands.
use std::ffi::{c_char, c_int, c_void, CString};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

unsafe extern "C" {
    fn dlopen(file: *const c_char, mode: c_int) -> *mut c_void;
    fn dlsym(lib: *mut c_void, name: *const c_char) -> *mut c_void;
}

#[repr(C, align(8))]
struct It([u8; 128]); // (libdbus's DBusMessageIter: 72 bytes on 64-bit — room to spare)

// libdbus's functions, opened once (None: there's no libdbus here)
macro_rules! api {
    ($($f:ident: fn($($a:ty),*) $(-> $r:ty)?;)*) => {
        struct Dbus { $($f: unsafe extern "C" fn($($a),*) $(-> $r)?,)* }
        fn dbus() -> Option<&'static Dbus> {
            static L: OnceLock<Option<Dbus>> = OnceLock::new();
            L.get_or_init(|| unsafe {
                let lib = dlopen(c"libdbus-1.so.3".as_ptr(), 2); // (RTLD_NOW)
                if lib.is_null() {
                    return None;
                }
                Some(Dbus { $($f: {
                    let p = dlsym(lib, concat!(stringify!($f), "\0").as_ptr().cast());
                    if p.is_null() {
                        return None;
                    }
                    std::mem::transmute::<*mut c_void, unsafe extern "C" fn($($a),*) $(-> $r)?>(p)
                },)* })
            })
            .as_ref()
        }
    };
}

api! {
    dbus_error_init: fn(*mut c_void);
    dbus_error_free: fn(*mut c_void);
    dbus_bus_get_private: fn(c_int, *mut c_void) -> *mut c_void;
    dbus_connection_set_exit_on_disconnect: fn(*mut c_void, u32);
    dbus_connection_send: fn(*mut c_void, *mut c_void, *mut u32) -> u32;
    dbus_connection_flush: fn(*mut c_void);
    dbus_message_new_method_call: fn(*const c_char, *const c_char, *const c_char, *const c_char) -> *mut c_void;
    dbus_message_set_no_reply: fn(*mut c_void, u32);
    dbus_message_unref: fn(*mut c_void);
    dbus_message_iter_init_append: fn(*mut c_void, *mut It);
    dbus_message_iter_append_basic: fn(*mut It, c_int, *const c_void) -> u32;
    dbus_message_iter_open_container: fn(*mut It, c_int, *const c_char, *mut It) -> u32;
    dbus_message_iter_close_container: fn(*mut It, *mut It) -> u32;
    dbus_connection_send_with_reply_and_block: fn(*mut c_void, *mut c_void, c_int, *mut c_void) -> *mut c_void;
    dbus_message_iter_init: fn(*mut c_void, *mut It) -> u32;
    dbus_message_iter_get_arg_type: fn(*mut It) -> c_int;
    dbus_message_iter_get_basic: fn(*mut It, *mut c_void);
    dbus_message_iter_next: fn(*mut It) -> u32;
    dbus_bus_add_match: fn(*mut c_void, *const c_char, *mut c_void);
    dbus_connection_read_write: fn(*mut c_void, c_int) -> u32;
    dbus_connection_pop_message: fn(*mut c_void) -> *mut c_void;
    dbus_message_is_signal: fn(*mut c_void, *const c_char, *const c_char) -> u32;
    dbus_connection_close: fn(*mut c_void);
    dbus_connection_unref: fn(*mut c_void);
    dbus_bus_get_unique_name: fn(*mut c_void) -> *const c_char;
    dbus_message_iter_recurse: fn(*mut It, *mut It);
    dbus_message_get_path: fn(*mut c_void) -> *const c_char;
}

// (the session's bus, opened at the first notification and kept while the app runs: GNOME takes an app's notifications
// away when the connection they came on goes)
static BUS: Mutex<usize> = Mutex::new(0);

// words in a notification's body: the desktop may read them as markup (GNOME does)
fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

// (the bus, opened the first time it's needed)
unsafe fn bus(d: &Dbus, c: &mut usize) -> Result<*mut c_void, &'static str> {
    if *c == 0 {
        let mut e = [0usize; 8]; // (a DBusError: 32 bytes)
        (d.dbus_error_init)(e.as_mut_ptr().cast());
        let bus = (d.dbus_bus_get_private)(0, e.as_mut_ptr().cast()); // (DBUS_BUS_SESSION)
        (d.dbus_error_free)(e.as_mut_ptr().cast());
        if bus.is_null() {
            return Err("no session bus");
        }
        (d.dbus_connection_set_exit_on_disconnect)(bus, 0);
        *c = bus as usize;
    }
    Ok(*c as *mut c_void)
}

/// The screen kept on (desktop.rs, while a song plays): org.freedesktop.ScreenSaver's Inhibit — GNOME's, KDE's, any
/// desktop's — and its UnInhibit with the number it gave. Held on the app's own connection: the desktop lets it go by
/// itself should the app fall over.
pub fn inhibit(on: bool) -> Result<(), &'static str> {
    static COOKIE: Mutex<Option<u32>> = Mutex::new(None);
    let d = dbus().ok_or("no libdbus here")?;
    let mut c = BUS.lock().unwrap_or_else(|e| e.into_inner());
    let mut cookie = COOKIE.lock().unwrap_or_else(|e| e.into_inner());
    if on == cookie.is_some() {
        return Ok(());
    }
    unsafe {
        let b = bus(d, &mut c)?;
        let m = (d.dbus_message_new_method_call)(c"org.freedesktop.ScreenSaver".as_ptr(), c"/org/freedesktop/ScreenSaver".as_ptr(), c"org.freedesktop.ScreenSaver".as_ptr(), if on { c"Inhibit".as_ptr() } else { c"UnInhibit".as_ptr() });
        if m.is_null() {
            return Err("no memory");
        }
        let mut w = It([0; 128]);
        (d.dbus_message_iter_init_append)(m, &mut w);
        if let Some(k) = cookie.take() {
            (d.dbus_message_iter_append_basic)(&mut w, b'u' as c_int, (&k as *const u32).cast());
        } else {
            for v in [c"NetherFlow", c"Playing music"] {
                (d.dbus_message_iter_append_basic)(&mut w, b's' as c_int, (&v.as_ptr() as *const *const c_char).cast());
            }
        }
        let mut e = [0usize; 8];
        (d.dbus_error_init)(e.as_mut_ptr().cast());
        let r = (d.dbus_connection_send_with_reply_and_block)(b, m, 3000, e.as_mut_ptr().cast());
        (d.dbus_error_free)(e.as_mut_ptr().cast());
        (d.dbus_message_unref)(m);
        if r.is_null() {
            return Err("the desktop didn't answer");
        }
        let mut it = It([0; 128]);
        if on && (d.dbus_message_iter_init)(r, &mut it) != 0 && (d.dbus_message_iter_get_arg_type)(&mut it) == b'u' as c_int {
            let mut k = 0u32;
            (d.dbus_message_iter_get_basic)(&mut it, (&mut k as *mut u32).cast());
            *cookie = Some(k);
        }
        (d.dbus_message_unref)(r);
    }
    Ok(())
}

/// A notification: its title and its line.
pub fn show(title: &str, body: &str) -> Result<(), &'static str> {
    notify(title, body, &[], -1).map(|_| ())
}

// a notification, with buttons (each its key and its word) and how long it stays (ms; -1 the desktop's own time): the
// number the desktop gave it, when it has buttons (asked for and waited on; none without: not waited for)
fn notify(title: &str, body: &str, acts: &[(&str, &str)], expire: i32) -> Result<Option<u32>, &'static str> {
    let d = dbus().ok_or("no libdbus here")?;
    let mut c = BUS.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let b = bus(d, &mut c)?;
        let m = (d.dbus_message_new_method_call)(c"org.freedesktop.Notifications".as_ptr(), c"/org/freedesktop/Notifications".as_ptr(), c"org.freedesktop.Notifications".as_ptr(), c"Notify".as_ptr());
        if m.is_null() {
            return Err("no memory");
        }
        let s = |w: &mut It, v: &str| {
            let v = CString::new(v.replace('\0', "")).unwrap_or_default();
            (d.dbus_message_iter_append_basic)(w, b's' as c_int, (&v.as_ptr() as *const *const c_char).cast());
        };
        let open = |w: &mut It, kind: u8, sig: *const c_char| {
            let mut sub = It([0; 128]);
            (d.dbus_message_iter_open_container)(w, kind as c_int, sig, &mut sub);
            sub
        };
        // Notify(app_name, replaces_id, app_icon, summary, body, actions, hints, expire_timeout)
        let mut w = It([0; 128]);
        (d.dbus_message_iter_init_append)(m, &mut w);
        s(&mut w, "NetherFlow");
        (d.dbus_message_iter_append_basic)(&mut w, b'u' as c_int, (&0u32 as *const u32).cast());
        s(&mut w, &icon());
        s(&mut w, title);
        s(&mut w, &esc(body));
        let mut a = open(&mut w, b'a', c"s".as_ptr()); // (none: a click is the desktop's — see above)
        for &(k, l) in acts {
            s(&mut a, k);
            s(&mut a, l);
        }
        (d.dbus_message_iter_close_container)(&mut w, &mut a);
        // (its hints: the app it's from — the desktop's list of notifications, and its settings, under NetherFlow)
        let mut hints = open(&mut w, b'a', c"{sv}".as_ptr());
        let mut e = open(&mut hints, b'e', std::ptr::null());
        s(&mut e, "desktop-entry");
        let mut v = open(&mut e, b'v', c"s".as_ptr());
        s(&mut v, "netherflow");
        (d.dbus_message_iter_close_container)(&mut e, &mut v);
        (d.dbus_message_iter_close_container)(&mut hints, &mut e);
        (d.dbus_message_iter_close_container)(&mut w, &mut hints);
        (d.dbus_message_iter_append_basic)(&mut w, b'i' as c_int, (&expire as *const i32).cast());
        if !acts.is_empty() {
            let id = call_u32(d, b, m);
            (d.dbus_message_unref)(m);
            return id.map(Some).ok_or("the desktop didn't answer");
        }
        (d.dbus_message_set_no_reply)(m, 1);
        let sent = (d.dbus_connection_send)(b, m, std::ptr::null_mut()) != 0;
        (d.dbus_connection_flush)(b);
        (d.dbus_message_unref)(m);
        if sent { Ok(None) } else { Err("not sent") }
    }
}

// a call sent and its answer's first number (u32) read; None: no answer in 3 s, or no number in it
unsafe fn call_u32(d: &Dbus, b: *mut c_void, m: *mut c_void) -> Option<u32> {
    let mut e = [0usize; 8];
    (d.dbus_error_init)(e.as_mut_ptr().cast());
    let r = (d.dbus_connection_send_with_reply_and_block)(b, m, 3000, e.as_mut_ptr().cast());
    (d.dbus_error_free)(e.as_mut_ptr().cast());
    if r.is_null() {
        return None;
    }
    let mut it = It([0; 128]);
    let mut k = None;
    if (d.dbus_message_iter_init)(r, &mut it) != 0 && (d.dbus_message_iter_get_arg_type)(&mut it) == b'u' as c_int {
        let mut v = 0u32;
        (d.dbus_message_iter_get_basic)(&mut it, (&mut v as *mut u32).cast());
        k = Some(v);
    }
    (d.dbus_message_unref)(r);
    k
}

// (the notifications with buttons still up: their tag, the desktop's number for them)
static ASKED: Mutex<Vec<(String, u32)>> = Mutex::new(Vec::new());

/// A notification with buttons (Listen together's request, as Windows' toast::ask): each button's word and the
/// netherflow:// link it stands for, handed to `on` as it's pressed. Up for `secs` at most, or until take_back(tag).
/// The desktop tells which was pressed on a connection of the notification's own, heard on a thread of its own.
pub fn ask(title: &str, body: &str, acts: &[(&str, String)], tag: &str, secs: f64, on: impl Fn(String) + Send + 'static) -> Result<(), &'static str> {
    let d = dbus().ok_or("no libdbus here")?;
    // (listening before it's up: a press can't come before the thread hears)
    let l = unsafe {
        let mut e = [0usize; 8];
        (d.dbus_error_init)(e.as_mut_ptr().cast());
        let l = (d.dbus_bus_get_private)(0, e.as_mut_ptr().cast());
        if !l.is_null() {
            (d.dbus_connection_set_exit_on_disconnect)(l, 0);
            (d.dbus_bus_add_match)(l, c"type='signal',interface='org.freedesktop.Notifications'".as_ptr(), e.as_mut_ptr().cast());
        }
        (d.dbus_error_free)(e.as_mut_ptr().cast());
        l
    };
    if l.is_null() {
        return Err("no session bus");
    }
    let keys: Vec<(&str, &str)> = acts.iter().map(|(w, k)| (k.as_str(), *w)).collect();
    let id = match notify(title, body, &keys, (secs * 1000.) as i32) {
        Ok(Some(id)) => id,
        r => {
            unsafe { (d.dbus_connection_close)(l); (d.dbus_connection_unref)(l) };
            return r.and(Err("no number"));
        }
    };
    ASKED.lock().unwrap_or_else(|e| e.into_inner()).push((tag.to_string(), id));
    let (l, tag) = (l as usize, tag.to_string());
    std::thread::spawn(move || unsafe {
        let l = l as *mut c_void;
        let end = std::time::Instant::now() + std::time::Duration::from_secs_f64(secs + 5.);
        'hear: while std::time::Instant::now() < end && (d.dbus_connection_read_write)(l, 500) != 0 {
            loop {
                let m = (d.dbus_connection_pop_message)(l);
                if m.is_null() {
                    break;
                }
                let pressed = (d.dbus_message_is_signal)(m, c"org.freedesktop.Notifications".as_ptr(), c"ActionInvoked".as_ptr()) != 0;
                let closed = (d.dbus_message_is_signal)(m, c"org.freedesktop.Notifications".as_ptr(), c"NotificationClosed".as_ptr()) != 0;
                let mut it = It([0; 128]);
                let mut got = (0u32, String::new());
                if (pressed || closed) && (d.dbus_message_iter_init)(m, &mut it) != 0 && (d.dbus_message_iter_get_arg_type)(&mut it) == b'u' as c_int {
                    (d.dbus_message_iter_get_basic)(&mut it, (&mut got.0 as *mut u32).cast());
                    if pressed && (d.dbus_message_iter_next)(&mut it) != 0 && (d.dbus_message_iter_get_arg_type)(&mut it) == b's' as c_int {
                        let mut p: *const c_char = std::ptr::null();
                        (d.dbus_message_iter_get_basic)(&mut it, (&mut p as *mut *const c_char).cast());
                        if !p.is_null() {
                            got.1 = std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned();
                        }
                    }
                }
                (d.dbus_message_unref)(m);
                if got.0 == id && (pressed || closed) {
                    if pressed && !got.1.is_empty() && got.1 != "default" {
                        on(got.1);
                    }
                    break 'hear;
                }
            }
        }
        (d.dbus_connection_close)(l);
        (d.dbus_connection_unref)(l);
        ASKED.lock().unwrap_or_else(|e| e.into_inner()).retain(|(t, _)| *t != tag);
    });
    Ok(())
}

/// The desktop's own box for opening files (Windows' file box there: edges::file_box): of one kind (its name, its
/// patterns: "*.png;*.jpg"), as many as you like — the XDG desktop portal's FileChooser, GNOME's, KDE's, any desktop's
/// (and from inside a Flatpak), over D-Bus. Waits for it, on the asker's thread. The ones picked; none: closed, or no
/// portal here.
pub fn open_files(name: &str, spec: &str) -> Vec<PathBuf> {
    let Some(d) = dbus() else { return Vec::new() };
    let mut out = Vec::new();
    unsafe {
        let mut e = [0usize; 8];
        (d.dbus_error_init)(e.as_mut_ptr().cast());
        let c = (d.dbus_bus_get_private)(0, e.as_mut_ptr().cast());
        (d.dbus_error_free)(e.as_mut_ptr().cast());
        if c.is_null() {
            return out;
        }
        (d.dbus_connection_set_exit_on_disconnect)(c, 0);
        // (its answer comes as a Response on a path made of this connection's name and a word of ours: listened for
        // before it's asked, so it can't come first)
        let me = (d.dbus_bus_get_unique_name)(c);
        let token = format!("nf{}", std::process::id());
        let path = format!("/org/freedesktop/portal/desktop/request/{}/{token}", if me.is_null() { String::new() } else { std::ffi::CStr::from_ptr(me).to_string_lossy().trim_start_matches(':').replace('.', "_") });
        let rule = CString::new(format!("type='signal',interface='org.freedesktop.portal.Request',member='Response',path='{path}'")).unwrap_or_default();
        (d.dbus_error_init)(e.as_mut_ptr().cast());
        (d.dbus_bus_add_match)(c, rule.as_ptr(), e.as_mut_ptr().cast());
        (d.dbus_error_free)(e.as_mut_ptr().cast());
        let m = (d.dbus_message_new_method_call)(c"org.freedesktop.portal.Desktop".as_ptr(), c"/org/freedesktop/portal/desktop".as_ptr(), c"org.freedesktop.portal.FileChooser".as_ptr(), c"OpenFile".as_ptr());
        if !m.is_null() {
            let s = |w: &mut It, v: &str| {
                let v = CString::new(v.replace('\0', "")).unwrap_or_default();
                (d.dbus_message_iter_append_basic)(w, b's' as c_int, (&v.as_ptr() as *const *const c_char).cast());
            };
            let open = |w: &mut It, kind: u8, sig: *const c_char| {
                let mut sub = It([0; 128]);
                (d.dbus_message_iter_open_container)(w, kind as c_int, sig, &mut sub);
                sub
            };
            let close = |w: &mut It, sub: &mut It| (d.dbus_message_iter_close_container)(w, sub);
            // OpenFile(parent_window, title, options: handle_token, multiple, filters [(name, [(0, glob)…])])
            let mut w = It([0; 128]);
            (d.dbus_message_iter_init_append)(m, &mut w);
            s(&mut w, "");
            s(&mut w, name);
            let mut o = open(&mut w, b'a', c"{sv}".as_ptr());
            let mut en = open(&mut o, b'e', std::ptr::null());
            s(&mut en, "handle_token");
            let mut v = open(&mut en, b'v', c"s".as_ptr());
            s(&mut v, &token);
            close(&mut en, &mut v);
            close(&mut o, &mut en);
            let mut en = open(&mut o, b'e', std::ptr::null());
            s(&mut en, "multiple");
            let mut v = open(&mut en, b'v', c"b".as_ptr());
            (d.dbus_message_iter_append_basic)(&mut v, b'b' as c_int, (&1u32 as *const u32).cast());
            close(&mut en, &mut v);
            close(&mut o, &mut en);
            let mut en = open(&mut o, b'e', std::ptr::null());
            s(&mut en, "filters");
            let mut v = open(&mut en, b'v', c"a(sa(us))".as_ptr());
            let mut fs = open(&mut v, b'a', c"(sa(us))".as_ptr());
            let mut f = open(&mut fs, b'r', std::ptr::null());
            s(&mut f, name);
            let mut globs = open(&mut f, b'a', c"(us)".as_ptr());
            // (its patterns as written, and in capitals too: a desktop's may tell "PNG" from "png")
            for g in spec.split(';').filter(|g| !g.is_empty()).flat_map(|g| [g.to_string(), g.to_uppercase()]) {
                let mut one = open(&mut globs, b'r', std::ptr::null());
                (d.dbus_message_iter_append_basic)(&mut one, b'u' as c_int, (&0u32 as *const u32).cast());
                s(&mut one, &g);
                close(&mut globs, &mut one);
            }
            close(&mut f, &mut globs);
            close(&mut fs, &mut f);
            close(&mut v, &mut fs);
            close(&mut en, &mut v);
            close(&mut o, &mut en);
            close(&mut w, &mut o);
            (d.dbus_message_set_no_reply)(m, 1);
            (d.dbus_connection_send)(c, m, std::ptr::null_mut());
            (d.dbus_connection_flush)(c);
            (d.dbus_message_unref)(m);
            // (its answer: Response(u code, a{sv} results), results' "uris" the files picked — 0 picked, else closed)
            'wait: while (d.dbus_connection_read_write)(c, 1000) != 0 {
                loop {
                    let r = (d.dbus_connection_pop_message)(c);
                    if r.is_null() {
                        break;
                    }
                    let at = (d.dbus_message_get_path)(r);
                    let ours = (d.dbus_message_is_signal)(r, c"org.freedesktop.portal.Request".as_ptr(), c"Response".as_ptr()) != 0 && !at.is_null() && std::ffi::CStr::from_ptr(at).to_string_lossy() == path;
                    if ours {
                        let mut it = It([0; 128]);
                        let mut code = 2u32;
                        if (d.dbus_message_iter_init)(r, &mut it) != 0 && (d.dbus_message_iter_get_arg_type)(&mut it) == b'u' as c_int {
                            (d.dbus_message_iter_get_basic)(&mut it, (&mut code as *mut u32).cast());
                        }
                        if code == 0 && (d.dbus_message_iter_next)(&mut it) != 0 && (d.dbus_message_iter_get_arg_type)(&mut it) == b'a' as c_int {
                            let mut dict = It([0; 128]);
                            (d.dbus_message_iter_recurse)(&mut it, &mut dict);
                            while (d.dbus_message_iter_get_arg_type)(&mut dict) == b'e' as c_int {
                                let (mut en, mut key) = (It([0; 128]), std::ptr::null::<c_char>());
                                (d.dbus_message_iter_recurse)(&mut dict, &mut en);
                                (d.dbus_message_iter_get_basic)(&mut en, (&mut key as *mut *const c_char).cast());
                                if !key.is_null() && std::ffi::CStr::from_ptr(key).to_bytes() == b"uris" && (d.dbus_message_iter_next)(&mut en) != 0 {
                                    let (mut v, mut arr) = (It([0; 128]), It([0; 128]));
                                    (d.dbus_message_iter_recurse)(&mut en, &mut v);
                                    (d.dbus_message_iter_recurse)(&mut v, &mut arr);
                                    while (d.dbus_message_iter_get_arg_type)(&mut arr) == b's' as c_int {
                                        let mut u = std::ptr::null::<c_char>();
                                        (d.dbus_message_iter_get_basic)(&mut arr, (&mut u as *mut *const c_char).cast());
                                        let u = if u.is_null() { String::new() } else { std::ffi::CStr::from_ptr(u).to_string_lossy().into_owned() };
                                        if u.starts_with("file://") {
                                            out.push(PathBuf::from(crate::file_path(&u)));
                                        }
                                        (d.dbus_message_iter_next)(&mut arr);
                                    }
                                }
                                (d.dbus_message_iter_next)(&mut dict);
                            }
                        }
                    }
                    (d.dbus_message_unref)(r);
                    if ours {
                        break 'wait;
                    }
                }
            }
        }
        (d.dbus_connection_close)(c);
        (d.dbus_connection_unref)(c);
    }
    out
}

/// A request's notification taken down (answered in the app, taken back, run out): CloseNotification.
pub fn take_back(tag: &str) {
    let Some(id) = ASKED.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(t, _)| t == tag).map(|x| x.1) else { return };
    let Some(d) = dbus() else { return };
    let mut c = BUS.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let Ok(b) = bus(d, &mut c) else { return };
        let m = (d.dbus_message_new_method_call)(c"org.freedesktop.Notifications".as_ptr(), c"/org/freedesktop/Notifications".as_ptr(), c"org.freedesktop.Notifications".as_ptr(), c"CloseNotification".as_ptr());
        if m.is_null() {
            return;
        }
        let mut w = It([0; 128]);
        (d.dbus_message_iter_init_append)(m, &mut w);
        (d.dbus_message_iter_append_basic)(&mut w, b'u' as c_int, (&id as *const u32).cast());
        (d.dbus_message_set_no_reply)(m, 1);
        (d.dbus_connection_send)(b, m, std::ptr::null_mut());
        (d.dbus_connection_flush)(b);
        (d.dbus_message_unref)(m);
    }
}

// the notification's icon: the app's own, by its name in the icon theme (the .deb's); an AppImage's, its own picture
// inside it (nothing of an AppImage's is in the theme)
fn icon() -> String {
    std::env::var_os("APPDIR").map(|d| PathBuf::from(d).join("netherflow.png")).filter(|f| f.is_file()).map_or("netherflow".into(), |f| f.to_string_lossy().into_owned())
}

unsafe extern "C" {
    fn signal(sig: c_int, handler: extern "C" fn(c_int)) -> usize;
    fn write(fd: c_int, buf: *const c_void, n: usize) -> isize;
    fn _exit(code: c_int) -> !;
}
static TERM_FD: AtomicI32 = AtomicI32::new(-1);
static TERMED: AtomicBool = AtomicBool::new(false);

// (only what a signal handler may do: atomics, write, _exit)
extern "C" fn term(_: c_int) {
    if TERMED.swap(true, Relaxed) {
        unsafe { _exit(143) } // (a second one: at once — 128 + SIGTERM)
    }
    unsafe { write(TERM_FD.load(Relaxed), b"t".as_ptr().cast(), 1) };
}

/// SIGTERM closes the app as its window's close button does (main.rs on_exit). Once, as it starts.
pub fn close_on_term(ctx: eframe::egui::Context) {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let Ok((mut r, w)) = std::os::unix::net::UnixStream::pair() else { return };
        TERM_FD.store(std::os::fd::IntoRawFd::into_raw_fd(w), Relaxed);
        std::thread::spawn(move || {
            // (eframe runs a hidden window's logic too, so the close is heard minimized as well)
            if std::io::Read::read_exact(&mut r, &mut [0u8; 1]).is_ok() {
                ctx.send_viewport_cmd_to(eframe::egui::ViewportId::ROOT, eframe::egui::ViewportCommand::Close);
            }
        });
        unsafe { signal(15, term) }; // (SIGTERM)
    });
}

// (the cover's file the media controls were last given)
static COVER: Mutex<Option<PathBuf>> = Mutex::new(None);

/// The cover for the desktop's media controls (the engine's MPRIS, its mpris:artUrl): written as a file into the
/// session's own folder (XDG_RUNTIME_DIR: this user's alone, in memory, emptied at logout), the song before's taken
/// away; its address. None: no such folder (never a shared one, as /tmp is), or it couldn't be written.
pub fn cover(bytes: &[u8]) -> Option<String> {
    static N: AtomicU32 = AtomicU32::new(0);
    let dir = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").filter(|d| !d.is_empty())?).join("netherflow");
    std::fs::create_dir_all(&dir).ok()?;
    let ext = if bytes.starts_with(b"\x89PNG") { "png" } else { "jpg" };
    // (a name of its own each time: the desktop keeps what it's shown by its address)
    let f = dir.join(format!("cover-{}-{}.{ext}", std::process::id(), N.fetch_add(1, Relaxed)));
    std::fs::write(&f, bytes).ok()?;
    if let Some(old) = COVER.lock().unwrap_or_else(|e| e.into_inner()).replace(f.clone()) {
        let _ = std::fs::remove_file(old);
    }
    Some(file_url(&f.to_string_lossy()))
}

/// The cover's file taken away (the app closing).
pub fn cover_gone() {
    if let Some(f) = COVER.lock().unwrap_or_else(|e| e.into_inner()).take() {
        let _ = std::fs::remove_file(f);
    }
}

// a path as a file:// address (what isn't a letter, digit or -._~/ written as %XX)
fn file_url(path: &str) -> String {
    let enc: String = path.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~/".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    format!("file://{enc}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cover_as_an_address() {
        assert_eq!(file_url("/run/user/1000/netherflow/cover-7-0.png"), "file:///run/user/1000/netherflow/cover-7-0.png");
        assert_eq!(file_url("/home/a b/\u{fc}.jpg"), "file:///home/a%20b/%C3%BC.jpg");
    }

    #[test]
    fn words_kept_as_words() {
        assert_eq!(esc("Tom & Jerry <3"), "Tom &amp; Jerry &lt;3");
    }
}
