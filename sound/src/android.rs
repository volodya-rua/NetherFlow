// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The sound engine inside the Android app (SoundPlugin.java loads it, from the app's own libraries): the page's lines
// in (nativeSend), the engine's out to the plugin (its onLines, a tick's worth in one call) — as the desktop's program
// over stdin and stdout. Inside the app's own process, not a program of its own: Android stops other programs an app
// starts once it's in the background. Started once in the app's life; a page built again finds it running.
use jni::objects::{GlobalRef, JClass, JObject, JString, JValue};
use jni::sys::{jboolean, jstring};
use jni::{JNIEnv, JavaVM};
use std::io::Write;
use std::sync::{mpsc, Mutex, OnceLock};

static VM: OnceLock<JavaVM> = OnceLock::new();
static TX: OnceLock<Mutex<mpsc::Sender<String>>> = OnceLock::new();
static TO: Mutex<Option<GlobalRef>> = Mutex::new(None); // (the plugin to tell: the latest)

// what the engine says, to the plugin: a tick's lines at once
struct ToJava(Vec<u8>);

impl Write for ToJava {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        if self.0.is_empty() {
            return Ok(());
        }
        let text = String::from_utf8_lossy(&self.0).trim_end().to_string();
        self.0.clear();
        let (Some(vm), Some(to)) = (VM.get(), TO.lock().unwrap().clone()) else { return Ok(()) };
        if let Ok(mut env) = vm.attach_current_thread_permanently() {
            if let Ok(s) = env.new_string(&text) {
                let _ = env.call_method(to.as_obj(), "onLines", "(Ljava/lang/String;)V", &[JValue::Object(&s)]);
                let _ = env.delete_local_ref(s); // (this thread never goes back to Java: its references let go by hand)
            }
            if env.exception_check().unwrap_or(false) {
                let _ = env.exception_clear();
            }
        }
        Ok(())
    }
}

fn send(line: String) {
    if let Some(t) = TX.get() {
        let _ = t.lock().unwrap().send(line);
    }
}

#[no_mangle]
pub extern "system" fn Java_io_github_volodya_1rua_netherflow_SoundPlugin_nativeStart(env: JNIEnv, _: JClass, plugin: JObject, muted: jboolean) {
    if let Ok(g) = env.new_global_ref(&plugin) {
        *TO.lock().unwrap() = Some(g);
    }
    if TX.get().is_some() {
        // (a page built again: what played for the one before stopped — it plays its song again itself)
        for id in 0..2 {
            send(format!("{{\"op\":\"stop\",\"id\":{id}}}"));
        }
        return;
    }
    if muted != 0 {
        std::env::set_var("NETHERFLOW_SOUND_MUTE", "1"); // (a test build's checks: everything done, nothing heard)
    }
    let Ok(vm) = env.get_java_vm() else { return };
    let _ = VM.set(vm);
    let (tx, rx) = mpsc::channel();
    let _ = TX.set(Mutex::new(tx));
    std::thread::spawn(move || crate::run(rx, &mut ToJava(Vec::new())));
}

#[no_mangle]
pub extern "system" fn Java_io_github_volodya_1rua_netherflow_SoundPlugin_nativeSend(mut env: JNIEnv, _: JClass, line: JString) {
    if let Ok(s) = env.get_string(&line) {
        send(s.into());
    }
}

#[no_mangle]
pub extern "system" fn Java_io_github_volodya_1rua_netherflow_SoundPlugin_nativeProbe(env: JNIEnv, _: JClass) -> jstring {
    env.new_string(crate::probe()).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}
