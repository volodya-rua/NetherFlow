// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The frost behind the lyrics overlay (Customize › Overlay frost: Frost, with Overlay backing on): Windows' own blur of
// what's behind it, inside the backing's box — the way the user picked from the 5C probe (way 1b, 23 Dec;
// examples/ovl_frost.rs): the host backdrop of Windows' composition, kept to the box's shape and corners by
// composition's clip, on a window of the overlay's own kind (layered, click-through, never activated, a tool window)
// right under the words' window, at its place and size, shown and hidden with it (follow()). Windows does the blur:
// nothing is drawn here. Each frame the backings drawn mark their boxes (mark()), and composition is told them — where,
// how big, how round, how much they show — only when that changed (end()): nothing at all while the overlay is still.
// Off: no window, no composition. A step that fails: no frost, one line in the log. Windows leaves the blur out with its
// transparency effects off and in battery saver.

use std::cell::RefCell;
use windows::core::{Interface, BOOL, HSTRING, PCWSTR};
use windows::System::DispatcherQueueController;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{CompositionBackdropBrush, CompositionRoundedRectangleGeometry, Compositor, ContainerVisual, SpriteVisual};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::ID2D1RenderTarget;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_HOSTBACKDROPBRUSH};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::{CreateDispatcherQueueController, DispatcherQueueOptions, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_numerics::{Matrix3x2, Vector2, Vector3};

/// A box of frost on its window, in pixels: its left, top, width and height, its corners, how much of it shows (0 … 1:
/// as much as its backing does of its own at rest).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pane {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub r: f32,
    pub o: f32,
}

// the frost's window and what composition draws on it
struct Live {
    hwnd: HWND,
    words: HWND,
    comp: Compositor,
    target: DesktopWindowTarget,
    root: ContainerVisual,
    brush: CompositionBackdropBrush,
    panes: Vec<(SpriteVisual, CompositionRoundedRectangleGeometry, Option<Pane>)>, // (each with what it shows; none: hidden)
}

#[derive(Default)]
struct St {
    live: Option<Live>,
    failed: bool,             // (a step failed: none again till it's turned off and on)
    frame: Option<Vec<Pane>>, // (the panes the frame being drawn has marked)
    dry: bool,                // (a box marked, not drawn: the picture of the line's still parts has it)
    now: Vec<Pane>,           // (what composition has)
    steps: u32,               // (changes told since the log last said how it is)
}

thread_local! {
    // (all on the overlay's own thread: its window, its messages, composition's dispatcher)
    static ST: RefCell<St> = RefCell::new(St::default());
    static QUEUE: RefCell<Option<DispatcherQueueController>> = const { RefCell::new(None) }; // (composition's on this thread: made once, kept while it runs)
}

// the frost's window: the pointer goes on through it, a press never activates it
extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_NCHITTEST => LRESULT(-1), // (HTTRANSPARENT)
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        _ => unsafe { DefWindowProcW(h, m, w, l) },
    }
}

impl Live {
    // its window (off the screen till it follows the words' window) and composition on it, the probe's way: each step's
    // failure named, the window taken away with it
    unsafe fn new(words: HWND, offscreen: bool) -> Result<Live, String> {
        let step = |what: &str, e: windows::core::Error| format!("{what} ({:#010x})", e.code().0);
        let inst = GetModuleHandleW(None).map_err(|e| step("module", e))?;
        let class = HSTRING::from("NetherFlowNativeOverlayFrost");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: PCWSTR(class.as_ptr()), ..Default::default() }); // (a second time: there already)
        let ex = WS_EX_NOREDIRECTIONBITMAP | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | if offscreen { WINDOW_EX_STYLE(0) } else { WS_EX_TOPMOST };
        let hwnd = CreateWindowExW(ex, &class, &HSTRING::from("NetherFlow lyrics frost"), WS_POPUP, -4000, -4000, 16, 16, None, None, Some(inst.into()), None).map_err(|e| step("its window", e))?;
        let made = (|| {
            SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA).map_err(|e| step("layered", e))?;
            let on = BOOL(1);
            DwmSetWindowAttribute(hwnd, DWMWA_USE_HOSTBACKDROPBRUSH, &on as *const BOOL as _, 4).map_err(|e| step("host backdrop on its window", e))?;
            QUEUE.with(|q| {
                let mut q = q.borrow_mut();
                if q.is_none() {
                    let opts = DispatcherQueueOptions { dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_NONE };
                    *q = Some(CreateDispatcherQueueController(opts).map_err(|e| step("dispatcher", e))?);
                }
                Ok::<(), String>(())
            })?;
            let comp = Compositor::new().map_err(|e| step("compositor", e))?;
            let target = comp.cast::<ICompositorDesktopInterop>().and_then(|i| i.CreateDesktopWindowTarget(hwnd, true)).map_err(|e| step("composition on its window", e))?;
            let brush = comp.CreateHostBackdropBrush().map_err(|e| step("host backdrop brush", e))?;
            let root = comp.CreateContainerVisual().map_err(|e| step("its visual", e))?;
            target.SetRoot(&root).map_err(|e| step("its visual", e))?;
            Ok(Live { hwnd, words, comp, target, root, brush, panes: vec![] })
        })();
        if made.is_err() {
            let _ = DestroyWindow(hwnd);
        }
        made
    }

    // composition told these panes — each one's place, size, corners and how much it shows, a visual each (made as
    // they're first needed), each set only where it changed —; those past them hidden
    fn show(&mut self, panes: &[Pane]) -> windows::core::Result<()> {
        for (i, p) in panes.iter().enumerate() {
            if i == self.panes.len() {
                let v = self.comp.CreateSpriteVisual()?;
                v.SetBrush(&self.brush)?;
                let g = self.comp.CreateRoundedRectangleGeometry()?;
                v.SetClip(&self.comp.CreateGeometricClipWithGeometry(&g)?)?;
                self.root.Children()?.InsertAtTop(&v)?;
                self.panes.push((v, g, None));
            }
            let (v, g, was) = &mut self.panes[i];
            if *was == Some(*p) {
                continue;
            }
            if was.is_none_or(|w| (w.x, w.y) != (p.x, p.y)) {
                v.SetOffset(Vector3 { X: p.x, Y: p.y, Z: 0. })?;
            }
            if was.is_none_or(|w| (w.w, w.h) != (p.w, p.h)) {
                v.SetSize(Vector2 { X: p.w, Y: p.h })?;
                g.SetSize(Vector2 { X: p.w, Y: p.h })?;
            }
            if was.is_none_or(|w| w.r != p.r) {
                g.SetCornerRadius(Vector2 { X: p.r, Y: p.r })?;
            }
            if was.is_none_or(|w| w.o != p.o) {
                v.SetOpacity(p.o)?;
            }
            if was.is_none() {
                v.SetIsVisible(true)?;
            }
            *was = Some(*p);
        }
        for (v, _, was) in self.panes.iter_mut().skip(panes.len()) {
            if was.take().is_some() {
                v.SetIsVisible(false)?;
            }
        }
        Ok(())
    }

    // its window as the log says it: its kind, its place and size — the words' window's, shown or hidden as it is —, and
    // whether it's right under the words' window
    unsafe fn window(&self) -> String {
        let ex = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE) as u32;
        let kind: Vec<&str> = [(WS_EX_LAYERED.0, "layered"), (WS_EX_TRANSPARENT.0, "click-through")].iter().filter(|k| ex & k.0 != 0).map(|k| k.1).collect();
        let (mut r, mut w) = (RECT::default(), RECT::default());
        let _ = (GetWindowRect(self.hwnd, &mut r), GetWindowRect(self.words, &mut w));
        let same = (r.left, r.top, r.right, r.bottom) == (w.left, w.top, w.right, w.bottom) && IsWindowVisible(self.hwnd) == IsWindowVisible(self.words);
        let under = GetWindow(self.words, GW_HWNDNEXT).is_ok_and(|n| n == self.hwnd);
        format!("{} | window {}x{} at {},{} {} | {}", kind.join(" "), r.right - r.left, r.bottom - r.top, r.left, r.top, if same { "as the words'" } else { "NOT as the words'" }, if under { "right under the words" } else { "NOT under the words" })
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        let _ = self.target.Close();
        let _ = self.comp.Close();
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

impl St {
    // composition told these panes, if they aren't what it has; a step that fails takes the frost away (said once)
    fn put(&mut self, panes: Vec<Pane>) -> Option<String> {
        if panes == self.now {
            return None;
        }
        match self.live.as_mut()?.show(&panes) {
            Ok(()) => {
                (self.now, self.steps) = (panes, self.steps + 1);
                None
            }
            Err(e) => {
                (self.live, self.failed) = (None, true);
                self.now.clear();
                Some(format!("overlay frost: not available | composition ({:#010x})", e.code().0))
            }
        }
    }

    // how it is now, for the log, if it changed since it was last said: with how many changes that took
    fn said_now(&mut self, shown: bool) -> Option<String> {
        if self.steps == 0 {
            return None;
        }
        let out = format!("{} | {} steps", self.line(shown), self.steps);
        self.steps = 0;
        Some(out)
    }

    // how it is, as the log says it: its boxes on its window (or hidden), their corners, how much they show, its window
    fn line(&self, shown: bool) -> String {
        let Some(l) = &self.live else { return String::new() };
        let win = unsafe { l.window() };
        if !shown || self.now.is_empty() {
            return format!("overlay frost: hidden | opacity 0.00 | {win}");
        }
        let boxes: Vec<String> = self.now.iter().map(|p| format!("{:.0}x{:.0} at {:.0},{:.0}", p.w, p.h, p.x, p.y)).collect();
        let o = self.now.iter().fold(0f32, |m, p| m.max(p.o));
        format!("overlay frost: on | {} | corner {:.0} | opacity {o:.2} | {win}", boxes.join(" + "), self.now[0].r)
    }
}

/// Frost wanted or not (Overlay frost Frost, with the backing on): its window and composition made right under the words'
/// window `words`, or taken away. What the log says of it, if anything.
pub fn want(on: bool, words: HWND, offscreen: bool) -> Option<String> {
    let (said, made) = ST.with(|s| {
        let mut s = s.borrow_mut();
        if !on {
            (s.failed, s.now, s.steps) = (false, vec![], 0);
            return (s.live.take().map(|_| "overlay frost: gone".to_string()), false);
        }
        if s.live.is_some() || s.failed {
            return (None, false);
        }
        match unsafe { Live::new(words, offscreen) } {
            Ok(l) => {
                s.live = Some(l);
                (Some("overlay frost: made | layered click-through".to_string()), true)
            }
            Err(why) => {
                s.failed = true;
                (Some(format!("overlay frost: not available | {why}")), false)
            }
        }
    });
    if made {
        follow(words);
    }
    said
}

/// The words' window moved, sized, shown, hidden or brought up (its WM_WINDOWPOSCHANGED, whatever did it: placed, dragged,
/// put back on top): the frost's window put right under it, at its place and size, shown or hidden as it is.
pub fn follow(words: HWND) {
    let Some(f) = ST.with(|s| s.try_borrow().ok().and_then(|s| s.live.as_ref().map(|l| l.hwnd))) else { return };
    unsafe {
        let mut r = RECT::default();
        if GetWindowRect(words, &mut r).is_ok() {
            let shown = if IsWindowVisible(words).as_bool() { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW };
            let _ = SetWindowPos(f, Some(words), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOACTIVATE | SWP_NOOWNERZORDER | shown);
        }
    }
}

/// Whether the frame being drawn marks the frost's boxes (it's on).
pub fn marking() -> bool {
    ST.with(|s| s.borrow().frame.is_some())
}

/// A frame of the overlay begins: the boxes its backings mark (mark()) are the frost's once it ends.
pub fn begin() {
    ST.with(|s| {
        let mut s = s.borrow_mut();
        s.frame = s.live.as_ref().map(|_| vec![]);
    });
}

/// … and ends: its boxes told to composition, if they changed. What the log says: once they've stopped changing, how it
/// is now (`shown`: the words' window), with how many changes that took — a fade's many —; or what failed.
pub fn end(shown: bool) -> Option<String> {
    ST.with(|s| {
        let mut s = s.borrow_mut();
        let panes = s.frame.take()?;
        let before = s.steps;
        if let Some(failed) = s.put(panes) {
            return Some(failed);
        }
        (s.steps == before).then(|| s.said_now(shown)).flatten()
    })
}

/// The words' window hidden (no frames now): the frost's boxes taken away, and that said once.
pub fn hidden() -> Option<String> {
    ST.with(|s| {
        let mut s = s.borrow_mut();
        s.live.as_ref()?;
        if let Some(failed) = s.put(vec![]) {
            return Some(failed);
        }
        s.said_now(false)
    })
}

/// `f` with the boxes only marked, nothing drawn (`on`: over the picture of the line's still parts, which has the
/// backing already).
pub fn dry<R>(on: bool, f: impl FnOnce() -> R) -> R {
    ST.with(|s| s.borrow_mut().dry = on);
    let r = f();
    ST.with(|s| s.borrow_mut().dry = false);
    r
}

/// A backing's box — `boxes`: its rectangles (ring 0, its shape's) and their corners, in the window's units as drawn now
/// through `rt`'s transform — showing `o` of its own at rest, on a window `win` big, `scale` pixels to a unit: the
/// frost's, kept inside the window. True: only to be marked (dry()), not drawn.
pub unsafe fn mark(rt: &ID2D1RenderTarget, boxes: &[(D2D_RECT_F, f32)], o: f32, scale: f32, win: (f32, f32)) -> bool {
    ST.with(|s| {
        let mut s = s.borrow_mut();
        let dry = s.dry;
        if let Some(f) = s.frame.as_mut() {
            let mut m = Matrix3x2::identity();
            rt.GetTransform(&mut m);
            let k = m.M11.hypot(m.M12);
            let at = |x: f32, y: f32| (x * m.M11 + y * m.M21 + m.M31, x * m.M12 + y * m.M22 + m.M32);
            let o = o.clamp(0., 1.);
            for (b, r) in boxes {
                let (p, q) = (at(b.left, b.top), at(b.right, b.bottom));
                let (l, t) = (p.0.min(q.0).clamp(0., win.0), p.1.min(q.1).clamp(0., win.1));
                let (rr, bb) = (p.0.max(q.0).clamp(0., win.0), p.1.max(q.1).clamp(0., win.1));
                if rr > l && bb > t && o > 0.002 {
                    f.push(Pane { x: l * scale, y: t * scale, w: (rr - l) * scale, h: (bb - t) * scale, r: r * k * scale, o });
                }
            }
        }
        dry
    })
}

/// How the frost is now, for the log (the tests' pictures: beside each); none while it's off.
pub fn said(shown: bool) -> Option<String> {
    ST.with(|s| {
        let s = s.borrow();
        s.live.as_ref().map(|_| s.line(shown))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // a window of the overlay's kind as the words' (off every screen, never shown)
    unsafe fn words() -> HWND {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); // (as the overlay's thread)
        let inst = GetModuleHandleW(None).unwrap();
        let class = HSTRING::from("NetherFlowFrostTestWords");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: PCWSTR(class.as_ptr()), ..Default::default() });
        CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, &class, &HSTRING::from("words"), WS_POPUP, -9000, -9000, 800, 120, None, None, Some(inst.into()), None).unwrap()
    }

    // made on its own window of the overlay's kind, right under the words' at their place and size wherever they go, its
    // boxes told only when they change and taken away as the words hide; turned off, its window gone
    #[test]
    fn frost_follows_the_words_and_goes() {
        unsafe {
            let w = words();
            let made = want(true, w, true);
            if made.as_deref().is_some_and(|m| m.contains("not available")) {
                println!("{made:?}: composition isn't to be had here");
                let _ = DestroyWindow(w);
                return;
            }
            assert_eq!(made.as_deref(), Some("overlay frost: made | layered click-through"));
            assert_eq!(want(true, w, true), None, "made once");
            let f = ST.with(|s| s.borrow().live.as_ref().unwrap().hwnd);
            let ex = GetWindowLongPtrW(f, GWL_EXSTYLE) as u32;
            for k in [WS_EX_LAYERED, WS_EX_TRANSPARENT, WS_EX_TOOLWINDOW, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP] {
                assert!(ex & k.0 != 0, "{:#x}", k.0);
            }
            for (x, y, cx, cy) in [(-9000, -9000, 800, 120), (-8000, -8500, 1700, 300)] {
                let _ = SetWindowPos(w, None, x, y, cx, cy, SWP_NOACTIVATE | SWP_NOZORDER);
                follow(w); // (the words' WM_WINDOWPOSCHANGED, as their window's own handler sends it)
                let mut r = RECT::default();
                let _ = GetWindowRect(f, &mut r);
                assert_eq!((r.left, r.top, r.right - r.left, r.bottom - r.top), (x, y, cx, cy));
                assert_eq!(GetWindow(w, GW_HWNDNEXT).ok(), Some(f), "right under the words");
            }
            // (a frame's boxes: told once, the same again nothing)
            let rt = {
                use windows::Win32::Graphics::Direct2D::*;
                let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None).unwrap();
                let pf = Common::D2D1_PIXEL_FORMAT { format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: Common::D2D1_ALPHA_MODE_PREMULTIPLIED };
                let props = D2D1_RENDER_TARGET_PROPERTIES { r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE, pixelFormat: pf, dpiX: 96., dpiY: 96., usage: D2D1_RENDER_TARGET_USAGE_NONE, minLevel: D2D1_FEATURE_LEVEL_DEFAULT };
                d2d.CreateDCRenderTarget(&props).unwrap()
            };
            let frame = |o: f32| {
                begin();
                assert!(marking());
                let dry = mark(&rt, &[(D2D_RECT_F { left: 100., top: 10., right: 500., bottom: 90. }, 16.), (D2D_RECT_F { left: -1e5, top: 96., right: 1e5, bottom: 110. }, 0.)], o, 1.5, (800., 120.));
                assert!(!dry);
                end(true)
            };
            assert_eq!(frame(1.), None, "changing: nothing said");
            assert_eq!(ST.with(|s| s.borrow().now.clone()), vec![Pane { x: 150., y: 15., w: 600., h: 120., r: 24., o: 1. }, Pane { x: 0., y: 144., w: 1200., h: 21., r: 0., o: 1. }], "in pixels, the strip across the window");
            let s = frame(1.).unwrap();
            assert!(s.starts_with("overlay frost: on | 600x120 at 150,15 + 1200x21 at 0,144 | corner 24 | opacity 1.00 | layered click-through | window 1700x300 at -8000,-8500 as the words' | right under the words | 1 steps"), "{s}");
            assert_eq!(frame(1.), None, "the same: nothing told, nothing said");
            assert_eq!((frame(0.6), frame(0.5)), (None, None), "fading");
            assert!(frame(0.5).unwrap().contains("| opacity 0.50 |") && ST.with(|s| s.borrow().now[0].o) == 0.5);
            assert!(dry(true, || mark(&rt, &[], 1., 1., (1., 1.))) && !dry(false, || mark(&rt, &[], 1., 1., (1., 1.))));
            assert!(hidden().unwrap().starts_with("overlay frost: hidden | opacity 0.00"));
            assert!(ST.with(|s| s.borrow().now.is_empty()));
            assert_eq!(hidden(), None, "said once");
            assert_eq!(want(false, w, true).as_deref(), Some("overlay frost: gone"));
            assert!(!IsWindow(Some(f)).as_bool(), "its window gone");
            assert!(!marking() && said(true).is_none());
            begin();
            assert!(!marking(), "off: nothing marked");
            let _ = DestroyWindow(w);
        }
    }
}
