// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The overlay frost probe (the plan's 5C): three ways to lay a smooth blur under the lyrics overlay's rounded backing,
// tried on the overlay's own kind of window (layered, click-through, topmost, a tool window), so the user can pick one
// before it's built (7A):
//   1  Windows' own blur behind the window: (a) the accent blur, kept to the box by the window's region; (b) the host
//      backdrop of Windows' composition, kept to the rounded box by its clip
//   2  a capture of what's under it (desktop duplication), blurred at full size — the window kept out of captures (or it
//      would capture itself), and so out of recordings too
//   3  a copy of the screen under it (GDI's, which leaves layered windows out), blurred at full size
// For each: its frame time and the processor's share of it, how smooth it is (the frost against an exact Gaussian at full
// size), whether recordings show the overlay, and pictures.
//   ovl_frost <folder>               off the screen: nothing shown, never the pointer; the screen only read, never kept
//                                    (the pictures are of a stand-in for it); the numbers in <folder>/ovl_frost.txt
//   ovl_frost --show [secs] [Light|Medium|Strong] [--way 1a|1b|2|3] [--off]
//                                    ON the screen, for the user's own eyes: each way alone (or the one picked) at the
//                                    overlay's own place over whatever is there, click-through, for secs each (8);
//                                    --off: the same, off the screen and never shown
// cargo run --release --offline --example ovl_frost --features ovl-frost -- <folder>

#[cfg(not(windows))]
fn main() {
    eprintln!("ovl_frost: Windows only (the overlay is Windows')");
}

#[cfg(windows)]
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let r = if args.first().is_some_and(|a| a == "--show") {
        let secs = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(8.);
        let k = p::STRENGTH.iter().position(|s| args.iter().any(|a| a == s.0)).unwrap_or(1);
        let only = args.iter().position(|a| a == "--way").and_then(|i| args.get(i + 1)).and_then(|w| ["1a", "1b", "2", "3"].iter().position(|x| x == w));
        p::show(secs, k, args.iter().any(|a| a == "--off"), only)
    } else {
        p::probe(args.first().map_or(".", |s| s.as_str()))
    };
    if let Err(e) = r {
        eprintln!("ovl_frost: {e}");
        std::process::exit(1);
    }
}

#[cfg(windows)]
mod p {
    use std::mem::{size_of, ManuallyDrop};
    use std::time::{Duration, Instant};
    use windows::core::{s, w, Interface, Result, BOOL};
    use windows::System::DispatcherQueueController;
    use windows::Win32::Foundation::*;
    use windows::Win32::Graphics::Direct2D::Common::*;
    use windows::Win32::Graphics::Direct2D::*;
    use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_UNKNOWN;
    use windows::Win32::Graphics::Direct3D11::*;
    use windows::Win32::Graphics::DirectWrite::*;
    use windows::Win32::Graphics::Dwm::*;
    use windows::Win32::Graphics::Dxgi::Common::*;
    use windows::Win32::Graphics::Dxgi::*;
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::*;
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
    use windows::Win32::System::WinRT::{CreateDispatcherQueueController, DispatcherQueueOptions, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT};
    use windows::Win32::UI::HiDpi::*;
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows::UI::Composition::Compositor;
    use windows::UI::Composition::Desktop::DesktopWindowTarget;
    use windows_numerics::{Matrix3x2, Vector2};

    /// The frost's strengths, 7A's Light | Medium | Strong: the blur's σ in px at 100 % (Strong is Windows' own amount).
    pub const STRENGTH: [(&str, f32); 3] = [("Light", 8.), ("Medium", 16.), ("Strong", 30.)];
    const LINE: &str = "Every word lights up the moment it is sung";
    // (the overlay as it is today, overlay.rs Look::default(): Normal size, its gap, the line under it at 55 %, the
    // backing's room beside the words and its corners, its five rings at 0.1, the words at 70 %, their soft edge)
    const SIZE: f32 = 38.;
    const GAP: f32 = 8.;
    const SMALL: f32 = 0.55;
    const PAD: f32 = 22.;
    const CORNER: f32 = 16.;
    const INK: f32 = 0.7;
    const SOFT: [(f32, f32); 4] = [(0., 1.5), (1.2, 0.), (-1.2, 0.), (0., -0.8)];

    macro_rules! say {
        ($o:ident, $($t:tt)*) => {{
            let s = format!($($t)*);
            println!("{s}");
            $o.push(s);
        }};
    }

    fn rgba(r: f32, g: f32, b: f32, a: f32) -> D2D1_COLOR_F {
        D2D1_COLOR_F { r, g, b, a }
    }

    fn rect(left: f32, top: f32, right: f32, bottom: f32) -> D2D_RECT_F {
        D2D_RECT_F { left, top, right, bottom }
    }

    fn ms(t: Instant) -> f64 {
        t.elapsed().as_secs_f64() * 1000.
    }

    // (some times' middle and slow end: the median and the 95th)
    fn stats(v: &[f64]) -> (f64, f64) {
        if v.is_empty() {
            return (f64::NAN, f64::NAN);
        }
        let mut v = v.to_vec();
        v.sort_by(f64::total_cmp);
        (v[v.len() / 2], v[(v.len() * 95 / 100).min(v.len() - 1)])
    }

    // the processor time this program has had, every thread of it (Direct2D's own helpers too), in ms
    unsafe fn cpu() -> f64 {
        let (mut a, mut b, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
        let _ = GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut k, &mut u);
        let t = |f: FILETIME| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) as f64 / 10_000.;
        t(k) + t(u)
    }

    fn ok<T>(r: &Result<T>) -> String {
        match r {
            Ok(_) => "yes".into(),
            Err(e) => format!("no ({:#010x})", e.code().0),
        }
    }

    struct Env {
        d2d: ID2D1Factory1,
        dw: IDWriteFactory,
        wic: IWICImagingFactory,
        mon: RECT,
        s: f32,
    }

    unsafe fn env() -> Result<Env> {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); // (the screen's own pixels)
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let hm = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(hm, &mut mi);
        let (mut dx, mut dy) = (96, 96);
        let _ = GetDpiForMonitor(hm, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        Ok(Env {
            d2d: D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?,
            dw: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?,
            wic: CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?,
            mon: mi.rcMonitor,
            s: dx as f32 / 96.,
        })
    }

    // a picture drawn as the overlay draws: Direct2D in software into a DIB, as overlay/win.rs does
    struct Canvas {
        dc: HDC,
        dib: HBITMAP,
        bits: *mut u8,
        w: i32,
        h: i32,
        rt: ID2D1DCRenderTarget,
        cx: ID2D1DeviceContext, // (the same target, for Direct2D's effects)
        br: ID2D1SolidColorBrush,
    }

    impl Canvas {
        unsafe fn new(f: &ID2D1Factory1, w: i32, h: i32) -> Result<Canvas> {
            let dc = CreateCompatibleDC(None);
            let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }, ..Default::default() };
            let mut bits = std::ptr::null_mut();
            let dib = CreateDIBSection(Some(dc), &bi, DIB_RGB_COLORS, &mut bits, None, 0)?;
            SelectObject(dc, dib.into());
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.,
                dpiY: 96.,
                usage: D2D1_RENDER_TARGET_USAGE_NONE,
                minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
            };
            let rt = f.CreateDCRenderTarget(&props)?;
            rt.BindDC(dc, &RECT { left: 0, top: 0, right: w, bottom: h })?;
            rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let cx: ID2D1DeviceContext = rt.cast()?;
            let br = rt.CreateSolidColorBrush(&rgba(1., 1., 1., 1.), None)?;
            Ok(Canvas { dc, dib, bits: bits as *mut u8, w, h, rt, cx, br })
        }

        fn px(&self) -> &[u8] {
            unsafe { std::slice::from_raw_parts(self.bits, (self.w * self.h * 4) as usize) }
        }

        // the picture to a PNG (overlay/win.rs shot())
        unsafe fn png(&self, wic: &IWICImagingFactory, file: &str) -> Result<()> {
            let (w, h) = (self.w as u32, self.h as u32);
            let bm = wic.CreateBitmapFromMemory(w, h, &GUID_WICPixelFormat32bppPBGRA, w * 4, self.px())?;
            let st = wic.CreateStream()?;
            st.InitializeFromFilename(&windows::core::HSTRING::from(file), 0x4000_0000)?; // (GENERIC_WRITE)
            let enc = wic.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
            enc.Initialize(&st, WICBitmapEncoderNoCache)?;
            let mut fr = None;
            enc.CreateNewFrame(&mut fr, std::ptr::null_mut())?;
            let fr = fr.unwrap();
            fr.Initialize(None)?;
            fr.WriteSource(&bm, std::ptr::null())?;
            fr.Commit()?;
            enc.Commit()
        }
    }

    impl Drop for Canvas {
        fn drop(&mut self) {
            unsafe {
                let _ = DeleteDC(self.dc);
                let _ = DeleteObject(self.dib.into());
            }
        }
    }

    // the two lines (the sung one, the one under it) laid out, and where they and their box sit in a window
    struct Lines {
        a: IDWriteTextLayout,
        b: IDWriteTextLayout,
        aw: f32,
        ah: f32,
        bw: f32,
        bh: f32,
    }

    struct Place {
        x: f32,
        y: f32,
        nx: f32,
        ny: f32,
        bx: D2D_RECT_F, // (the backing's box: the frost's)
    }

    unsafe fn layout(dw: &IDWriteFactory, text: &str, size: f32) -> Result<(IDWriteTextLayout, f32, f32)> {
        let f = dw.CreateTextFormat(w!("Segoe UI Variable Display"), None::<&IDWriteFontCollection>, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!("en-us"))?;
        f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
        let t: Vec<u16> = text.encode_utf16().collect();
        let l = dw.CreateTextLayout(&t, &f, 10000., size * 2.)?;
        let mut m = DWRITE_TEXT_METRICS::default();
        l.GetMetrics(&mut m)?;
        Ok((l, m.widthIncludingTrailingWhitespace, m.height))
    }

    unsafe fn lines(e: &Env, next: &str) -> Result<Lines> {
        let (a, aw, ah) = layout(&e.dw, LINE, SIZE * e.s)?;
        let (b, bw, bh) = layout(&e.dw, next, SIZE * SMALL * e.s)?;
        Ok(Lines { a, aw, ah, b, bw, bh })
    }

    // in a window `cw` wide, the line's top at `y`: across its middle, the backing's box round both lines as
    // overlay/win.rs draw() makes it (its room beside them, 2 above and below)
    fn place(l: &Lines, s: f32, cw: f32, y: f32) -> Place {
        let w = l.aw.max(l.bw);
        let ny = y + l.ah + GAP * s;
        let bx = rect(((cw - w) / 2. - PAD * s).round(), (y - 2. * s).round(), ((cw + w) / 2. + PAD * s).round(), (ny + l.bh + 2. * s).round());
        Place { x: ((cw - l.aw) / 2.).round(), y, nx: ((cw - l.bw) / 2.).round(), ny, bx }
    }

    // the overlay as it draws today over whatever is under it: its soft backing (five rings at 0.1, 2 apart: rings()),
    // the line's soft edge and the line in white at 70 %, the line under it smaller and fainter
    unsafe fn overlay(c: &Canvas, l: &Lines, p: &Place, s: f32) {
        for i in 0..5 {
            let g = i as f32 * 2. * s;
            c.br.SetColor(&rgba(0., 0., 0., 0.1));
            let r = rect(p.bx.left - g, p.bx.top - g, p.bx.right + g, p.bx.bottom + g);
            c.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: CORNER * s + g, radiusY: CORNER * s + g }, &c.br);
        }
        for (t, x, y, k) in [(&l.a, p.x, p.y, 1.), (&l.b, p.nx, p.ny, 0.42)] {
            c.br.SetColor(&rgba(0., 0., 0., 0.22 * INK));
            for (dx, dy) in SOFT {
                c.rt.DrawTextLayout(Vector2 { X: x + dx * s, Y: y + dy * s }, t, &c.br, D2D1_DRAW_TEXT_OPTIONS_NO_SNAP);
            }
            c.br.SetColor(&rgba(1., 1., 1., INK * k));
            c.rt.DrawTextLayout(Vector2 { X: x, Y: y }, t, &c.br, D2D1_DRAW_TEXT_OPTIONS_NO_SNAP);
        }
    }

    // the frost: what's under the box and round it (`src`, w × h, opaque BGRA; its top left at `at` on the canvas, each
    // of its pixels `scale` canvas pixels) blurred by Direct2D's own Gaussian at σ, at the quality that never shrinks a
    // small blur, filled into the rounded box with its soft edge
    struct Frost {
        fx: ID2D1Effect,
        bmp: Option<(ID2D1Bitmap1, u32, u32)>,
    }

    impl Frost {
        unsafe fn new(c: &Canvas) -> Result<Frost> {
            let fx = c.cx.CreateEffect(&CLSID_D2D1GaussianBlur)?;
            fx.SetValue(D2D1_GAUSSIANBLUR_PROP_OPTIMIZATION.0 as u32, D2D1_PROPERTY_TYPE_ENUM, &(D2D1_GAUSSIANBLUR_OPTIMIZATION_QUALITY.0 as u32).to_le_bytes())?;
            fx.SetValue(D2D1_GAUSSIANBLUR_PROP_BORDER_MODE.0 as u32, D2D1_PROPERTY_TYPE_ENUM, &(D2D1_BORDER_MODE_HARD.0 as u32).to_le_bytes())?;
            Ok(Frost { fx, bmp: None })
        }

        #[allow(clippy::too_many_arguments)]
        unsafe fn draw(&mut self, c: &Canvas, src: &[u8], w: u32, h: u32, at: (f32, f32), scale: f32, sigma: f32, bx: D2D_RECT_F, corner: f32) -> Result<()> {
            if !matches!(&self.bmp, Some((_, bw, bh)) if (*bw, *bh) == (w, h)) {
                let props = D2D1_BITMAP_PROPERTIES1 {
                    pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE }, // (a screen copy's alpha means nothing: opaque)
                    dpiX: 96.,
                    dpiY: 96.,
                    bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
                    colorContext: ManuallyDrop::new(None),
                };
                let b = c.cx.CreateBitmap(D2D_SIZE_U { width: w, height: h }, None, 0, &props)?;
                self.fx.SetInput(0, &b, true);
                self.bmp = Some((b, w, h));
            }
            let b = &self.bmp.as_ref().unwrap().0;
            b.CopyFromMemory(None, src.as_ptr() as _, w * 4)?;
            self.fx.SetValue(D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32, D2D1_PROPERTY_TYPE_FLOAT, &sigma.to_le_bytes())?;
            let img = self.fx.GetOutput()?;
            let ib = D2D1_IMAGE_BRUSH_PROPERTIES { sourceRectangle: rect(0., 0., w as f32, h as f32), extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_INTERPOLATION_MODE_LINEAR };
            let bp = D2D1_BRUSH_PROPERTIES { opacity: 1., transform: Matrix3x2 { M11: scale, M12: 0., M21: 0., M22: scale, M31: at.0, M32: at.1 } };
            let brush = c.cx.CreateImageBrush(&img, &ib, Some(&bp as *const D2D1_BRUSH_PROPERTIES))?;
            c.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: bx, radiusX: corner, radiusY: corner }, &brush);
            Ok(())
        }
    }

    // the overlay's kind of window: layered (as `ex` adds), click-through, never activated, no taskbar button
    extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        match m {
            WM_NCHITTEST => LRESULT(-1), // (HTTRANSPARENT)
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            _ => unsafe { DefWindowProcW(h, m, w, l) },
        }
    }

    unsafe fn window(ex: WINDOW_EX_STYLE, at: (i32, i32), size: (i32, i32)) -> Result<HWND> {
        let inst = GetModuleHandleW(None)?;
        let class = w!("NetherFlowFrostProbe");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: class, ..Default::default() }); // (a second time: there already)
        CreateWindowExW(ex | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, class, w!("NetherFlow frost probe"), WS_POPUP, at.0, at.1, size.0, size.1, None, None, Some(inst.into()), None)
    }

    // far off every screen (a test's windows, never shown)
    unsafe fn far() -> (i32, i32) {
        (GetSystemMetrics(SM_XVIRTUALSCREEN) - 9000, GetSystemMetrics(SM_YVIRTUALSCREEN) - 9000)
    }

    // the picture onto the window, at `at` (overlay/win.rs present())
    unsafe fn present(h: HWND, c: &Canvas, at: (i32, i32)) -> bool {
        let size = SIZE { cx: c.w, cy: c.h };
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        let (src, dst) = (POINT { x: 0, y: 0 }, POINT { x: at.0, y: at.1 });
        let info = UPDATELAYEREDWINDOWINFO { cbSize: size_of::<UPDATELAYEREDWINDOWINFO>() as u32, hdcDst: HDC::default(), pptDst: &dst, psize: &size, hdcSrc: c.dc, pptSrc: &src, crKey: COLORREF(0), pblend: &blend, dwFlags: ULW_ALPHA, prcDirty: std::ptr::null() };
        UpdateLayeredWindowIndirect(h, &info).as_bool()
    }

    // the overlay's window on the main screen as it is today: Overlay width's whole screen (1700 at most), its height
    // for Normal size (overlay.rs box_h), near the bottom (top_of: 86 % down, less its height) — `up` rows higher
    fn win_rect(e: &Env, up: i32) -> (i32, i32, i32, i32) {
        let (mw, mh) = (e.mon.right - e.mon.left, e.mon.bottom - e.mon.top);
        let ww = ((mw as f32 / e.s).min(1700.) * e.s).round() as i32;
        let wh = ((SIZE * 1.3 + GAP + SIZE * SMALL * 1.3 + 28.) * e.s).round() as i32;
        let top = e.mon.top + (mh as f32 * 0.86).round() as i32 - wh - up * (wh + (14. * e.s) as i32);
        (e.mon.left + (mw - ww) / 2, top, ww, wh)
    }

    // way 1a: Windows' accent blur behind the window (user32's SetWindowCompositionAttribute, not in Windows' papers):
    // whether Windows took it
    unsafe fn accent(h: HWND, state: u32) -> bool {
        #[repr(C)]
        struct Accent {
            state: u32,
            flags: u32,
            color: u32,
            anim: u32,
        }
        #[repr(C)]
        struct Data {
            attr: u32,
            data: *mut core::ffi::c_void,
            size: usize,
        }
        let Ok(u) = GetModuleHandleW(w!("user32.dll")) else { return false };
        let Some(f) = GetProcAddress(u, s!("SetWindowCompositionAttribute")) else { return false };
        let f: unsafe extern "system" fn(HWND, *mut Data) -> BOOL = std::mem::transmute(f);
        let mut a = Accent { state, flags: 0, color: 0, anim: 0 };
        let mut d = Data { attr: 19, data: &mut a as *mut Accent as _, size: size_of::<Accent>() }; // (WCA_ACCENT_POLICY)
        f(h, &mut d).as_bool()
    }

    // way 1b: Windows' composition on the window — its host backdrop (the blur Windows makes of what's behind the
    // window) kept to the rounded box by a clip — each step's answer in `said`
    struct Host {
        _q: DispatcherQueueController,
        _t: DesktopWindowTarget,
        geo: windows::UI::Composition::CompositionRoundedRectangleGeometry,
    }

    unsafe fn host(h: HWND, bx: &D2D_RECT_F, corner: f32, size: (i32, i32), said: &mut Vec<String>) -> Option<Host> {
        let on = BOOL(1);
        let r = DwmSetWindowAttribute(h, DWMWA_USE_HOSTBACKDROPBRUSH, &on as *const BOOL as _, 4);
        said.push(format!("host backdrop on the window: {}", ok(&r)));
        let opts = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_NONE };
        let q = CreateDispatcherQueueController(opts);
        said.push(format!("dispatcher: {}", ok(&q)));
        let comp = Compositor::new();
        said.push(format!("compositor: {}", ok(&comp)));
        let (q, comp) = (q.ok()?, comp.ok()?);
        let t = comp.cast::<ICompositorDesktopInterop>().and_then(|i| i.CreateDesktopWindowTarget(h, true));
        said.push(format!("composition on the window: {}", ok(&t)));
        let brush = comp.CreateHostBackdropBrush();
        said.push(format!("host backdrop brush: {}", ok(&brush)));
        let (t, brush) = (t.ok()?, brush.ok()?);
        let built = (|| -> Result<windows::UI::Composition::CompositionRoundedRectangleGeometry> {
            let frost = comp.CreateSpriteVisual()?;
            frost.SetSize(Vector2 { X: size.0 as f32, Y: size.1 as f32 })?;
            frost.SetBrush(&brush)?;
            let geo = comp.CreateRoundedRectangleGeometry()?;
            geo.SetCornerRadius(Vector2 { X: corner, Y: corner })?;
            geo.SetOffset(Vector2 { X: bx.left, Y: bx.top })?;
            geo.SetSize(Vector2 { X: bx.right - bx.left, Y: bx.bottom - bx.top })?;
            frost.SetClip(&comp.CreateGeometricClipWithGeometry(&geo)?)?;
            t.SetRoot(&frost)?;
            Ok(geo)
        })();
        said.push(format!("kept to the rounded box: {}", ok(&built)));
        Some(Host { _q: q, _t: t, geo: built.ok()? })
    }

    // way 1b's window: as the overlay's, with composition's content in place of a picture — tried layered first (then
    // click-through as the overlay is), then not (click-through then only for NetherFlow's own windows)
    unsafe fn host_window(at: (i32, i32), p: &Place, s: f32, size: (i32, i32), top: WINDOW_EX_STYLE, said: &mut Vec<String>) -> Result<(HWND, Option<Host>, bool)> {
        for layered in [true, false] {
            let ex = WS_EX_NOREDIRECTIONBITMAP | top | if layered { WS_EX_LAYERED } else { WINDOW_EX_STYLE(0) };
            let h = window(ex, at, size)?;
            if layered {
                let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA);
            }
            said.push(format!("{} window:", if layered { "layered (click-through)" } else { "plain (not click-through)" }));
            if let Some(k) = host(h, &p.bx, CORNER * s, size, said) {
                return Ok((h, Some(k), layered));
            }
            let _ = DestroyWindow(h);
        }
        Ok((HWND::default(), None, false))
    }

    // what the main screen shows, as Windows composed it (desktop duplication: nothing drawn on the screen, no border)
    struct Dup {
        dev: ID3D11Device,
        cx: ID3D11DeviceContext,
        dup: IDXGIOutputDuplication,
        org: (i32, i32),
        size: (i32, i32),
        stage: Option<(ID3D11Texture2D, i32, i32)>,
        buf: Vec<u8>,
        work: f64, // (the last grab's own time, ms: from the new picture's coming to its pixels in buf — not the wait for it)
    }

    impl Dup {
        unsafe fn new() -> Result<Dup> {
            let f: IDXGIFactory1 = CreateDXGIFactory1()?;
            let prim = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
            for i in 0.. {
                let ad = f.EnumAdapters1(i)?; // (past the last: no output for the main screen)
                let mut j = 0;
                while let Ok(o) = ad.EnumOutputs(j) {
                    j += 1;
                    let d = o.GetDesc()?;
                    if d.Monitor != prim {
                        continue;
                    }
                    let (mut dev, mut cx) = (None, None);
                    D3D11CreateDevice(&ad, D3D_DRIVER_TYPE_UNKNOWN, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut dev), None, Some(&mut cx))?;
                    let dev = dev.unwrap();
                    let dup = o.cast::<IDXGIOutput1>()?.DuplicateOutput(&dev)?;
                    let r = d.DesktopCoordinates;
                    return Ok(Dup { dev, cx: cx.unwrap(), dup, org: (r.left, r.top), size: (r.right - r.left, r.bottom - r.top), stage: None, buf: vec![], work: 0. });
                }
            }
            unreachable!()
        }

        // the screen at (x, y), w × h (kept on it), into buf: true when a new picture came within `wait` ms
        unsafe fn grab(&mut self, x: i32, y: i32, w: i32, h: i32, wait: u32) -> Result<bool> {
            let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
            let mut res = None;
            match self.dup.AcquireNextFrame(wait, &mut info, &mut res) {
                Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => return Ok(false),
                Err(e) => return Err(e),
                Ok(()) => {}
            }
            let t = Instant::now();
            if info.LastPresentTime == 0 || res.is_none() {
                self.dup.ReleaseFrame()?;
                return Ok(false); // (only the pointer moved)
            }
            if !matches!(&self.stage, Some((_, sw, sh)) if (*sw, *sh) == (w, h)) {
                let d = D3D11_TEXTURE2D_DESC { Width: w as u32, Height: h as u32, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_STAGING, BindFlags: 0, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, MiscFlags: 0 };
                let mut t = None;
                self.dev.CreateTexture2D(&d, None, Some(&mut t))?;
                self.stage = Some((t.unwrap(), w, h));
            }
            let st = self.stage.as_ref().unwrap().0.clone();
            let tex: ID3D11Texture2D = res.unwrap().cast()?;
            let (lx, ly) = ((x - self.org.0).clamp(0, (self.size.0 - w).max(0)), (y - self.org.1).clamp(0, (self.size.1 - h).max(0)));
            let b = D3D11_BOX { left: lx as u32, top: ly as u32, front: 0, right: (lx + w) as u32, bottom: (ly + h) as u32, back: 1 };
            self.cx.CopySubresourceRegion(&st, 0, 0, 0, 0, &tex, 0, Some(&b));
            drop(tex);
            self.dup.ReleaseFrame()?;
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            self.cx.Map(&st, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
            let row = w as usize * 4;
            self.buf.resize(row * h as usize, 0);
            for r in 0..h as usize {
                let from = std::slice::from_raw_parts((m.pData as *const u8).add(r * m.RowPitch as usize), row);
                self.buf[r * row..(r + 1) * row].copy_from_slice(from);
            }
            self.cx.Unmap(&st, 0);
            self.work = ms(t);
            Ok(true)
        }
    }

    // the screen as GDI copies it (BitBlt from the screen, without CAPTUREBLT: layered windows left out, the
    // documented rule — and never the pointer's flicker that CAPTUREBLT brings)
    struct Gdi {
        scr: HDC,
        mem: HDC,
        dib: HBITMAP,
        bits: *mut u8,
        w: i32,
        h: i32,
    }

    impl Gdi {
        unsafe fn new(w: i32, h: i32) -> Result<Gdi> {
            let scr = GetDC(None);
            let mem = CreateCompatibleDC(Some(scr));
            let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }, ..Default::default() };
            let mut bits = std::ptr::null_mut();
            let dib = CreateDIBSection(Some(mem), &bi, DIB_RGB_COLORS, &mut bits, None, 0)?;
            SelectObject(mem, dib.into());
            Ok(Gdi { scr, mem, dib, bits: bits as *mut u8, w, h })
        }

        unsafe fn grab(&self, x: i32, y: i32) -> Result<&[u8]> {
            BitBlt(self.mem, 0, 0, self.w, self.h, Some(self.scr), x, y, SRCCOPY)?;
            Ok(std::slice::from_raw_parts(self.bits, (self.w * self.h * 4) as usize))
        }
    }

    impl Drop for Gdi {
        fn drop(&mut self) {
            unsafe {
                ReleaseDC(None, self.scr);
                let _ = DeleteDC(self.mem);
                let _ = DeleteObject(self.dib.into());
            }
        }
    }

    // the layered windows on the main screen now, the user's own NetherFlow's first (its island, its lyrics overlay), then
    // any other program's (only their places are read): GDI's copy and the screen as composed, compared where one shows
    // something, tell whether GDI leaves layered windows out on this PC
    unsafe fn layered_on_screen(mon: RECT) -> Vec<(String, RECT)> {
        struct Found {
            mon: RECT,
            hits: Vec<(String, RECT)>,
        }
        unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
            let f = &mut *(l.0 as *mut Found);
            let mut name = [0u16; 64];
            let n = GetClassNameW(h, &mut name).max(0) as usize;
            let class = String::from_utf16_lossy(&name[..n]);
            let layered = GetWindowLongPtrW(h, GWL_EXSTYLE) & WS_EX_LAYERED.0 as isize != 0;
            if layered && IsWindowVisible(h).as_bool() && class != "NetherFlowFrostProbe" {
                let (mut r, mut cloaked) = (RECT::default(), 0u32);
                let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut u32 as _, 4);
                let m = f.mon;
                if GetWindowRect(h, &mut r).is_ok() && cloaked == 0 && r.left >= m.left && r.top >= m.top && r.right <= m.right && r.bottom <= m.bottom && r.right - r.left >= 24 && r.bottom - r.top >= 16 {
                    let ours = class.starts_with("NetherFlowNative");
                    f.hits.insert(if ours { 0 } else { f.hits.len() }, (class, r));
                }
            }
            true.into()
        }
        let mut f = Found { mon, hits: vec![] };
        let _ = EnumWindows(Some(each), LPARAM(&mut f as *mut Found as isize));
        f.hits
    }

    // a stand-in for the screen under the overlay, as busy as a page or a game can be under it: bars of colour with
    // sharp edges, thin lines across, big letters
    unsafe fn standin(c: &Canvas, dw: &IDWriteFactory, s: f32) -> Result<()> {
        let cols = [[0.86, 0.13, 0.2], [0.98, 0.62, 0.1], [0.05, 0.6, 0.62], [0.96, 0.96, 0.94], [0.02, 0.02, 0.04], [0.16, 0.3, 0.9], [0.5, 0.86, 0.3], [0.55, 0.1, 0.6]];
        let (w, h) = (c.w as f32, c.h as f32);
        c.rt.BeginDraw();
        let bw = (56. * s).round();
        let mut i = 0;
        while (i as f32) * bw < w {
            let k = cols[i % cols.len()];
            c.br.SetColor(&rgba(k[0], k[1], k[2], 1.));
            c.rt.FillRectangle(&rect(i as f32 * bw, 0., (i + 1) as f32 * bw, h), &c.br);
            i += 1;
        }
        c.br.SetColor(&rgba(1., 1., 1., 1.));
        let mut y = (17. * s).round();
        while y < h {
            c.rt.FillRectangle(&rect(0., y, w, y + (2. * s).round()), &c.br);
            y += (37. * s).round();
        }
        let (t, _, th) = layout(dw, "Under the overlay: a page, a film, a game 0123456789", 64. * s)?;
        for (d, k) in [(4. * s, 0.), (0., 1.)] {
            c.br.SetColor(&rgba(k, k, k, 1.));
            c.rt.DrawTextLayout(Vector2 { X: 20. * s + d, Y: (h - th) / 2. + d }, &t, &c.br, D2D1_DRAW_TEXT_OPTIONS_NONE);
        }
        c.rt.EndDraw(None, None)
    }

    // an exact Gaussian at full size (σ, out to 4σ, the edges held), each colour 0–255: what each frost is measured against
    fn exact(src: &[u8], w: usize, h: usize, sigma: f32) -> Vec<[f32; 3]> {
        let r = (4. * sigma).ceil() as isize;
        let k: Vec<f32> = (-r..=r).map(|i| (-((i * i) as f32) / (2. * sigma * sigma)).exp()).collect();
        let sum: f32 = k.iter().sum();
        let k: Vec<f32> = k.iter().map(|v| v / sum).collect();
        let mut tmp = vec![[0f32; 3]; w * h];
        for y in 0..h {
            for x in 0..w {
                let mut c = [0f32; 3];
                for (j, kv) in k.iter().enumerate() {
                    let i = (y * w + (x as isize + j as isize - r).clamp(0, w as isize - 1) as usize) * 4;
                    for (ch, v) in c.iter_mut().enumerate() {
                        *v += src[i + ch] as f32 * kv;
                    }
                }
                tmp[y * w + x] = c;
            }
        }
        let mut out = vec![[0f32; 3]; w * h];
        for y in 0..h {
            for x in 0..w {
                let mut c = [0f32; 3];
                for (j, kv) in k.iter().enumerate() {
                    let p = tmp[(y as isize + j as isize - r).clamp(0, h as isize - 1) as usize * w + x];
                    for ch in 0..3 {
                        c[ch] += p[ch] * kv;
                    }
                }
                out[y * w + x] = c;
            }
        }
        out
    }

    // how far a frost is from the exact Gaussian inside its box (its rounded corners and soft edge left out): the most
    // and the mean, in levels of 255 — a picture kept in 8 bits is half a level off already; a blur made small and
    // stretched back up shows its seams as steps
    fn off(px: &[u8], ex: &[[f32; 3]], w: usize, r: (usize, usize, usize, usize)) -> (f32, f32) {
        let (mut most, mut sum, mut n) = (0f32, 0f64, 0usize);
        for y in r.1..r.3 {
            for x in r.0..r.2 {
                let i = (y * w + x) * 4;
                for ch in 0..3 {
                    let d = (px[i + ch] as f32 - ex[y * w + x][ch]).abs();
                    most = most.max(d);
                    sum += d as f64;
                    n += 1;
                }
            }
        }
        (most, (sum / n.max(1) as f64) as f32)
    }

    // a frame of the overlay with its frost: what's under the box (`src`, w × h, its top left `m` up and left of the
    // box) blurred at σ, the overlay over it, shown — the drawing's and the showing's times
    #[allow(clippy::too_many_arguments)]
    unsafe fn frame(c: &Canvas, fr: &mut Frost, src: &[u8], w: i32, h: i32, m: f32, sigma: f32, l: &Lines, p: &Place, s: f32, hw: HWND, at: (i32, i32)) -> Result<(f64, f64)> {
        let t = Instant::now();
        c.rt.BeginDraw();
        c.rt.Clear(Some(&rgba(0., 0., 0., 0.)));
        fr.draw(c, src, w as u32, h as u32, (p.bx.left - m, p.bx.top - m), 1., sigma, p.bx, CORNER * s)?;
        overlay(c, l, p, s);
        c.rt.EndDraw(None, None)?;
        let d = ms(t);
        let t = Instant::now();
        present(hw, c, at);
        Ok((d, ms(t)))
    }

    // one way's frames: the time to get what's under it, to draw, to show, all of it; and the processor time for all of
    // them, every thread of the program
    #[derive(Default)]
    struct Times {
        grab: Vec<f64>,
        draw: Vec<f64>,
        show: Vec<f64>,
        all: Vec<f64>,
        cpu: f64,
    }

    impl Times {
        fn push(&mut self, g: f64, (d, s): (f64, f64)) {
            self.grab.push(g);
            self.draw.push(d);
            self.show.push(s);
            self.all.push(g + d + s);
        }

        fn cpu_each(&self) -> f64 {
            self.cpu / self.all.len().max(1) as f64
        }

        fn line(&self, what: &str) -> String {
            let (a, a95) = stats(&self.all);
            format!("{what} {:.2} | blur and draw {:.2} | show {:.2} | a frame {a:.2} ms (95th {a95:.2}), processor {:.2} ms", stats(&self.grab).0, stats(&self.draw).0, stats(&self.show).0, self.cpu_each())
        }
    }

    pub fn probe(dir: &str) -> Result<()> {
        unsafe { probe_(dir) }
    }

    unsafe fn probe_(dir: &str) -> Result<()> {
        let e = env()?;
        let _ = std::fs::create_dir_all(dir);
        let mut o: Vec<String> = vec![];
        let s = e.s;
        let l = lines(&e, "and the line after it, smaller, under it")?;
        let (wx, wy, ww, wh) = win_rect(&e, 0);
        let p = place(&l, s, ww as f32, 12. * s); // (the line at 12 in the window, as overlay/win.rs paint() puts it)
        let (bw, bh) = (p.bx.right - p.bx.left, p.bx.bottom - p.bx.top);
        say!(o, "Overlay frost probe | main screen {}x{} at {:.0} % | the overlay's window {ww}x{wh} | its box {bw:.0}x{bh:.0} px (Normal size, a {}-letter line, the backing as today)", e.mon.right - e.mon.left, e.mon.bottom - e.mon.top, s * 100., LINE.len());
        say!(o, "(times are medians on this PC as it is now, other programs at work too; the 95th is the slow end; processor = every thread's time a frame)");
        say!(o, "");

        // --- pictures and smoothness: a stand-in for the screen, room round the box for Strong's whole blur
        let room = (4. * STRENGTH[2].1 * s).ceil() as i32 + 8;
        let (cw, ch) = (bw as i32 + 2 * room, bh as i32 + 2 * room);
        let c = Canvas::new(&e.d2d, cw, ch)?;
        standin(&c, &e.dw, s)?;
        let src = c.px().to_vec();
        let bp = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96., dpiY: 96. };
        let under = c.rt.CreateBitmap(D2D_SIZE_U { width: cw as u32, height: ch as u32 }, Some(src.as_ptr() as _), cw as u32 * 4, &bp)?;
        let pp = place(&l, s, cw as f32, (room as f32 + 2. * s).round());
        let inner = ((pp.bx.left + CORNER * s + 2.) as usize, (pp.bx.top + 3.) as usize, (pp.bx.right - CORNER * s - 2.) as usize, (pp.bx.bottom - 3.) as usize);
        let mut fr = Frost::new(&c)?;
        // (one picture: the stand-in, its frost at σ (or none), the overlay over it (or not))
        let mut pic = |sigma: Option<f32>, ov: bool, file: Option<&str>| -> Result<Vec<u8>> {
            c.rt.BeginDraw();
            c.rt.DrawBitmap(&under, None, 1., D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None);
            if let Some(sigma) = sigma {
                fr.draw(&c, &src, cw as u32, ch as u32, (0., 0.), 1., sigma, pp.bx, CORNER * s)?;
            }
            if ov {
                overlay(&c, &l, &pp, s);
            }
            c.rt.EndDraw(None, None)?;
            if let Some(f) = file {
                c.png(&e.wic, &format!("{dir}/{f}"))?;
            }
            Ok(c.px().to_vec())
        };
        pic(None, true, Some("today.png"))?;
        say!(o, "SMOOTH: each frost against an exact Gaussian at full size, inside its box, in levels of 255");
        for (name, sg) in STRENGTH {
            let sigma = sg * s;
            let ex = exact(&src, cw as usize, ch as usize, sigma);
            let (most, mean) = off(&pic(Some(sigma), false, None)?, &ex, cw as usize, inner);
            pic(Some(sigma), true, Some(&format!("frost-{}.png", name.to_lowercase())))?;
            say!(o, "  {name:<6} (σ {sigma:.0} px): {most:.1} at most, {mean:.2} on average: {}", if most <= 4. { "smooth, no steps or blocks" } else { "NOT smooth" });
        }
        drop(fr);
        say!(o, "");

        // --- today's frame: the overlay alone, drawn and shown (on a window off the screen, never shown)
        let at = far();
        let cv = Canvas::new(&e.d2d, ww, wh)?;
        let h0 = window(WS_EX_LAYERED, at, (ww, wh))?;
        let mut today = Times::default();
        let c0 = cpu();
        for _ in 0..90 {
            let t = Instant::now();
            cv.rt.BeginDraw();
            cv.rt.Clear(Some(&rgba(0., 0., 0., 0.)));
            overlay(&cv, &l, &p, s);
            cv.rt.EndDraw(None, None)?;
            let d = ms(t);
            let t = Instant::now();
            present(h0, &cv, at);
            today.push(0., (d, ms(t)));
        }
        today.cpu = cpu() - c0;
        let (t50, t95) = stats(&today.all);
        say!(o, "TODAY (no frost): a frame {t50:.2} ms (95th {t95:.2}), processor {:.2} ms; drawn only while something moves", today.cpu_each());
        say!(o, "");

        // --- way 1: Windows' own blur
        say!(o, "WAY 1 | Windows' own blur behind the window (Windows blurs; nothing more on the overlay's side)");
        let h1 = window(WS_EX_LAYERED, at, (ww, wh))?;
        present(h1, &cv, at);
        let took = accent(h1, 3); // (ACCENT_ENABLE_BLURBEHIND)
        let mut t_rgn = vec![];
        for i in 0..200 {
            let t = Instant::now();
            let r = CreateRoundRectRgn(p.bx.left as i32 - i % 9, p.bx.top as i32, p.bx.right as i32 + 1 + i % 9, p.bx.bottom as i32 + 1, (2. * CORNER * s) as i32, (2. * CORNER * s) as i32);
            SetWindowRgn(h1, Some(r), false);
            t_rgn.push(ms(t));
        }
        say!(o, "  1a accent blur, kept to the box by the window's region: Windows took it: {} | a new region (each line, each step of its coming in) {:.3} ms | corners: hard-edged (a region has no soft edge)", if took { "yes" } else { "no" }, stats(&t_rgn).0);
        let mut said = vec![];
        let (h1b, k, layered) = host_window(at, &p, s, (ww, wh), WINDOW_EX_STYLE(0), &mut said)?;
        let mut t_clip = vec![];
        if let Some(k) = &k {
            for i in 0..200 {
                let t = Instant::now();
                let _ = k.geo.SetSize(Vector2 { X: bw + (i % 9) as f32, Y: bh });
                let _ = k.geo.SetOffset(Vector2 { X: p.bx.left - (i % 9) as f32 / 2., Y: p.bx.top });
                t_clip.push(ms(t));
            }
        }
        say!(o, "  1b host backdrop of Windows' composition, kept to the rounded box: {}", said.join(" | "));
        if k.is_some() {
            say!(o, "     works on a {} window | a new box {:.4} ms | corners: soft (composition's own clip)", if layered { "layered, click-through" } else { "plain (not click-through)" }, stats(&t_clip).0);
        }
        say!(o, "  frame time: today's | smooth: Windows' own blur | recordings: SHOW it (Windows draws the blur into the screen they record)");
        say!(o, "  picture: none off the screen — Windows blurs only what's on a screen; seen with: ovl_frost --show");
        say!(o, "  Windows leaves it out (a plain backing then) with Settings > Personalisation > Colours > Transparency effects off, and in battery saver");
        say!(o, "");

        // --- way 2: a capture of what's under it, the window kept out of captures
        say!(o, "WAY 2 | a capture of what's under it (desktop duplication), blurred at full size");
        let h2 = window(WS_EX_LAYERED, at, (ww, wh))?;
        let wda = SetWindowDisplayAffinity(h2, WDA_EXCLUDEFROMCAPTURE);
        let mut aff = 0u32;
        let _ = GetWindowDisplayAffinity(h2, &mut aff);
        say!(o, "  kept out of captures (so it never captures itself): Windows took it: {} (affinity {aff:#x})", ok(&wda));
        let mut dup = Dup::new();
        say!(o, "  desktop duplication: {}", ok(&dup));
        let mut fr = Frost::new(&cv)?;
        let mut rows2: Vec<Times> = vec![];
        if let Ok(d) = dup.as_mut() {
            for (i, (name, sg)) in STRENGTH.iter().enumerate() {
                let sigma = sg * s;
                let m = (3. * sigma).ceil();
                let (gw, gh) = ((bw + 2. * m) as i32, (bh + 2. * m) as i32);
                let (gx, gy) = (wx + (p.bx.left - m) as i32, wy + (p.bx.top - m) as i32);
                let mut t = Times::default();
                let c0 = cpu();
                let end = Instant::now() + Duration::from_millis(1500);
                while Instant::now() < end {
                    match d.grab(gx, gy, gw, gh, if i == 0 && t.all.is_empty() { 500 } else { 20 }) {
                        Ok(true) => {}
                        Ok(false) => continue, // (nothing new under it: nothing to do)
                        Err(err) => {
                            say!(o, "  {name}: the capture stopped ({:#010x})", err.code().0);
                            break;
                        }
                    }
                    let f = frame(&cv, &mut fr, &d.buf, gw, gh, m, sigma, &l, &p, s, h2, at)?;
                    t.push(d.work, f);
                }
                t.cpu = cpu() - c0;
                say!(o, "  {name:<6}: {} | {} frames in 1.5 s, one each time the screen under it changed", t.line("capture"), t.all.len());
                rows2.push(t);
            }
        }
        say!(o, "  smooth: as SMOOTH above | recordings: HIDDEN — the whole overlay, words and all, is left out of recordings, screenshots, streams and screen sharing");
        say!(o, "  pictures: frost-light.png | frost-medium.png | frost-strong.png (the same blur as way 3's: only where the pixels come from differs)");
        say!(o, "");

        // --- way 3: GDI's copy of the screen under it
        say!(o, "WAY 3 | a copy of the screen under it (GDI), blurred at full size");
        let h3 = window(WS_EX_LAYERED, at, (ww, wh))?;
        let mut rows3: Vec<Times> = vec![];
        for (name, sg) in STRENGTH {
            let sigma = sg * s;
            let m = (3. * sigma).ceil();
            let (gw, gh) = ((bw + 2. * m) as i32, (bh + 2. * m) as i32);
            let (gx, gy) = (wx + (p.bx.left - m) as i32, wy + (p.bx.top - m) as i32);
            let g = Gdi::new(gw, gh)?;
            let mut t = Times::default();
            let c0 = cpu();
            for _ in 0..90 {
                let t0 = Instant::now();
                let px = g.grab(gx, gy)?;
                let gt = ms(t0);
                let f = frame(&cv, &mut fr, px, gw, gh, m, sigma, &l, &p, s, h3, at)?;
                t.push(gt, f);
                std::thread::sleep(Duration::from_secs_f64(((1000. / 60. - ms(t0)) / 1000.).max(0.)));
            }
            t.cpu = cpu() - c0;
            say!(o, "  {name:<6}: {} | every frame while it shows (no word from Windows when the screen changes): {:.0} % of one core at 60 a second", t.line("copy"), t.cpu_each() * 6.);
            rows3.push(t);
        }
        // (whether GDI's copy leaves layered windows out on this PC: GDI's copy and the screen as composed, compared where
        // a layered window shows something)
        let mut check = String::from("not seen on this PC: no layered window showing anything on the main screen now (Windows' documented rule: BitBlt leaves layered windows out unless CAPTUREBLT is asked)");
        if let Ok(d) = dup.as_mut() {
            for (class, r) in layered_on_screen(e.mon).into_iter().take(8) {
                let (w, h) = (r.right - r.left, r.bottom - r.top);
                if !(0..10).any(|_| d.grab(r.left, r.top, w, h, 50).unwrap_or(false)) {
                    continue; // (no new picture of the screen to compare with)
                }
                let gp = Gdi::new(w, h)?.grab(r.left, r.top)?.to_vec();
                let n = (w * h) as usize;
                let differ = (0..n).filter(|&i| (0..3).any(|ch| (gp[i * 4 + ch] as i32 - d.buf[i * 4 + ch] as i32).abs() > 40)).count();
                let f = differ as f32 / n as f32;
                let who = if class.starts_with("NetherFlowNative") { format!("NetherFlow's own {}", class.trim_start_matches("NetherFlowNative").to_lowercase()) } else { "another program's layered window".into() };
                if f > 0.05 {
                    check = format!("YES on this PC: GDI's copy left out {who}, which differs from the screen as shown in {:.0} % of its window", f * 100.);
                    break;
                }
                check = format!("not seen on this PC: {who} looked the same both ways ({:.1} % differs), so it may show nothing there", f * 100.);
            }
        }
        say!(o, "  leaves the overlay out of its own copy: {check}");
        say!(o, "  smooth: as SMOOTH above | recordings: SHOW it (no capture is kept out)");
        say!(o, "  pictures: as way 2's");
        say!(o, "");

        // --- the note
        let mid = |v: &[Times]| v.get(1).map_or((f64::NAN, f64::NAN), |t| (stats(&t.all).0, t.cpu_each()));
        let ((d2, c2), (d3, c3)) = (mid(&rows2), mid(&rows3));
        say!(o, "NOTE (Medium, the middle strength):");
        say!(o, "  1  Windows' own blur: nothing added to today's {t50:.2} ms a frame | smooth | shows in recordings | only while Windows' Transparency effects are on; soft corners only through composition (1b); can be seen only on a screen (ovl_frost --show)");
        say!(o, "  2  capture + blur: {d2:.2} ms a frame (processor {c2:.2}), only when the screen under it changes | smooth | NOT in recordings, screenshots, streams or screen sharing, words and all");
        say!(o, "  3  screen copy + blur: {d3:.2} ms a frame (processor {c3:.2}), every frame while it shows | smooth | shows in recordings");
        for h in [h0, h1, h1b, h2, h3] {
            if !h.is_invalid() {
                let _ = DestroyWindow(h);
            }
        }
        let _ = std::fs::write(format!("{dir}/ovl_frost.txt"), o.join("\r\n") + "\r\n");
        Ok(())
    }

    // ON the screen for the user (or, with `off`, off it and never shown): the ways one after another (or the one picked),
    // each alone at the overlay's own place over whatever is there, for `secs` each; the frost of 2 and 3 at STRENGTH[k]
    pub fn show(secs: f32, k: usize, off: bool, only: Option<usize>) -> Result<()> {
        unsafe { show_(secs, k, off, only) }
    }

    unsafe fn show_(secs: f32, k: usize, off: bool, only: Option<usize>) -> Result<()> {
        let e = env()?;
        let s = e.s;
        let sigma = STRENGTH[k].1 * s;
        let m = (3. * sigma).ceil();
        let top = if off { WINDOW_EX_STYLE(0) } else { WS_EX_TOPMOST };
        let names = ["1a  Windows' own blur (accent, kept to the box by a region)", "1b  Windows' own blur (composition, kept to the rounded box)", "2  a capture, blurred: NOT in recordings or screenshots", "3  a copy of the screen, blurred"];
        let (x, y, w, h) = win_rect(&e, 0);
        let at = if off { far() } else { (x, y) };
        let mut dup = Dup::new();
        for (i, n) in names.iter().enumerate() {
            if only.is_some_and(|o| o != i) {
                continue;
            }
            let l = lines(&e, &if i >= 2 { format!("{n} | {}", STRENGTH[k].0) } else { n.to_string() })?;
            let p = place(&l, s, w as f32, 12. * s);
            let mut under = None; // (1b: the frost's own window, under the words' window)
            if i == 1 {
                let mut said = vec![];
                let (fh, host, layered) = host_window(at, &p, s, (w, h), top, &mut said)?;
                println!("{n}: {} | {}", said.join(" | "), if layered { "click-through" } else { "not click-through" });
                if !fh.is_invalid() {
                    under = Some((fh, host));
                }
            }
            let hw = window(WS_EX_LAYERED | top, at, (w, h))?;
            match i {
                0 => {
                    println!("{n}: Windows took the accent blur: {}", accent(hw, 3));
                    let r = (2. * CORNER * s) as i32;
                    SetWindowRgn(hw, Some(CreateRoundRectRgn(p.bx.left as i32, p.bx.top as i32, p.bx.right as i32 + 1, p.bx.bottom as i32 + 1, r, r)), false);
                }
                2 => println!("{n}: kept out of captures: {} | desktop duplication: {}", ok(&SetWindowDisplayAffinity(hw, WDA_EXCLUDEFROMCAPTURE)), ok(&dup)),
                _ => {}
            }
            let c = Canvas::new(&e.d2d, w, h)?;
            let mut fr = Frost::new(&c)?;
            let (gw, gh) = ((p.bx.right - p.bx.left + 2. * m) as i32, (p.bx.bottom - p.bx.top + 2. * m) as i32);
            let (gx, gy) = (x + (p.bx.left - m) as i32, y + (p.bx.top - m) as i32);
            let g = Gdi::new(gw, gh)?;
            let (mut t, mut shown) = (vec![], false);
            let t0 = Instant::now();
            while t0.elapsed().as_secs_f32() < secs {
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                let tick = Instant::now();
                let (draw, src): (bool, Option<&[u8]>) = match i {
                    2 => match dup.as_mut() {
                        Ok(d) => {
                            let new = d.grab(gx, gy, gw, gh, 0).unwrap_or(false); // (nothing new under it: nothing to draw)
                            (new || !shown, (d.buf.len() == (gw * gh * 4) as usize).then_some(d.buf.as_slice()))
                        }
                        Err(_) => (!shown, None),
                    },
                    3 => (true, g.grab(gx, gy).ok()),
                    _ => (!shown, None), // (Windows' own: the words drawn once)
                };
                if draw {
                    c.rt.BeginDraw();
                    c.rt.Clear(Some(&rgba(0., 0., 0., 0.)));
                    if let Some(px) = src {
                        fr.draw(&c, px, gw as u32, gh as u32, (p.bx.left - m, p.bx.top - m), 1., sigma, p.bx, CORNER * s)?;
                    }
                    overlay(&c, &l, &p, s);
                    c.rt.EndDraw(None, None)?;
                    present(hw, &c, at);
                    t.push(ms(tick));
                }
                if !shown {
                    shown = true;
                    if !off {
                        if let Some((fh, _)) = &under {
                            let _ = ShowWindow(*fh, SW_SHOWNOACTIVATE);
                        }
                        let _ = ShowWindow(hw, SW_SHOWNOACTIVATE);
                    }
                }
                std::thread::sleep(Duration::from_secs_f64(((1000. / 60. - ms(tick)) / 1000.).max(0.)));
            }
            let (a, a95) = stats(&t);
            println!("{n}: {a:.2} ms a frame (95th {a95:.2}), {} frames in {secs} s", t.len());
            let _ = DestroyWindow(hw);
            if let Some((fh, _)) = under {
                let _ = DestroyWindow(fh);
            }
        }
        Ok(())
    }
}
