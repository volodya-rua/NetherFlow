// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// What Windows really shows of one window, frame by frame (Windows Graphics Capture: each frame the compositor makes of
// it), counted for white and black, by its edges too; odd frames and a few ordinary ones kept as raw BGRA.
// wgc-probe <hwnd> <seconds> <out folder>
use std::io::Write;
use windows::core::{Interface, Result};
use windows::Graphics::Capture::{Direct3D11CaptureFramePool, GraphicsCaptureItem};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Win32::Foundation::{HMODULE, HWND};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::System::WinRT::Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

fn main() -> Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let hwnd = HWND(a[1].parse::<isize>().unwrap() as *mut _);
    let secs: f64 = a[2].parse().unwrap();
    let out = std::path::PathBuf::from(&a[3]);
    std::fs::create_dir_all(&out).unwrap();
    unsafe { RoInitialize(RO_INIT_MULTITHREADED)? };
    let (mut dev, mut ctx) = (None, None);
    unsafe { D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut dev), None, Some(&mut ctx))? };
    let (dev, ctx): (ID3D11Device, ID3D11DeviceContext) = (dev.unwrap(), ctx.unwrap());
    let dxgi: IDXGIDevice = dev.cast()?;
    let d3d: IDirect3DDevice = unsafe { CreateDirect3D11DeviceFromDXGIDevice(&dxgi)? }.cast()?;
    let interop = windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
    let item: GraphicsCaptureItem = unsafe { interop.CreateForWindow(hwnd)? };
    let fmt = DirectXPixelFormat::B8G8R8A8UIntNormalized;
    // (a pool bigger than the window will ever be: a pool of the window's size cut a growing window's frame to the old size)
    let size = windows::Graphics::SizeInt32 { Width: 4096, Height: 2400 };
    let _ = item.Size()?;
    let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&d3d, fmt, 3, size)?;
    let session = pool.CreateCaptureSession(&item)?;
    let _ = session.SetIsCursorCaptureEnabled(false);
    let _ = session.SetIsBorderRequired(false);
    session.StartCapture()?;
    let t0 = std::time::Instant::now();
    let mut log = std::fs::File::create(out.join("frames.txt")).unwrap();
    let (mut saved, mut n) = (0, 0);
    let mut keep: Option<ID3D11Texture2D> = None; // (one copy to read from, made once: one a frame cost frames)
    while t0.elapsed().as_secs_f64() < secs {
        let Ok(frame) = pool.TryGetNextFrame() else {
            std::thread::sleep(std::time::Duration::from_micros(300));
            continue;
        };
        n += 1;
        let cs = frame.ContentSize()?;
        let at = frame.SystemRelativeTime()?.Duration; // (100 ns units, the compositor's time of this frame)
        let tex: ID3D11Texture2D = unsafe { frame.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()? };
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        unsafe { tex.GetDesc(&mut desc) };
        if keep.is_none() {
            let mut sd = desc;
            sd.Usage = D3D11_USAGE_STAGING;
            sd.BindFlags = 0;
            sd.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
            sd.MiscFlags = 0;
            unsafe { dev.CreateTexture2D(&sd, None, Some(&mut keep))? };
        }
        let st = keep.as_ref().unwrap();
        let (w, h) = ((cs.Width as usize).min(desc.Width as usize), (cs.Height as usize).min(desc.Height as usize));
        // (only the window's part of the pool's frame)
        let bx = D3D11_BOX { left: 0, top: 0, front: 0, right: w as u32, bottom: h as u32, back: 1 };
        unsafe { ctx.CopySubresourceRegion(st, 0, 0, 0, 0, &tex, 0, Some(&bx)) };
        let mut m = D3D11_MAPPED_SUBRESOURCE::default();
        unsafe { ctx.Map(st, 0, D3D11_MAP_READ, 0, Some(&mut m))? };
        let pitch = m.RowPitch as usize;
        let px = unsafe { std::slice::from_raw_parts(m.pData as *const u8, pitch * desc.Height as usize) };
        // (white and black over the whole, and over each edge's outer 15 %)
        let mut sum = 0u64;
        let mut c = [[0usize; 3]; 5]; // whole, right, bottom, left, top: [all, white, black]
        for y in (0..h).step_by(2) {
            for x in (0..w).step_by(2) {
                let p = &px[y * pitch + x * 4..][..3];
                sum += p[0] as u64 + p[1] as u64 + p[2] as u64;
                let wh = p.iter().all(|&v| v >= 235) as usize;
                let bl = p.iter().all(|&v| v <= 3) as usize;
                for (k, inside) in [true, x * 100 >= w * 85, y * 100 >= h * 85, x * 100 < w * 15, y * 100 < h * 15].into_iter().enumerate() {
                    if inside {
                        c[k][0] += 1;
                        c[k][1] += wh;
                        c[k][2] += bl;
                    }
                }
            }
        }
        let f = |k: usize, i: usize| c[k][i] as f64 / c[k][0].max(1) as f64;
        // (the close button's place: the middle of the bright pixels in the top right corner, from the right edge)
        let (mut sx, mut cnt) = (0usize, 0usize);
        for y in 4..40.min(h) {
            for x in w.saturating_sub(70)..w.saturating_sub(4) {
                let p = &px[y * pitch + x * 4..][..3];
                if p.iter().all(|&v| v >= 140) {
                    sx += x;
                    cnt += 1;
                }
            }
        }
        let xr = if cnt > 3 { w as f64 - sx as f64 / cnt as f64 } else { -1. };
        // (the bottom bar's place: the middle of the bright pixels in its right part, from the bottom edge)
        let (mut sy, mut cy) = (0usize, 0usize);
        for y in h.saturating_sub(120)..h.saturating_sub(10) {
            for x in w.saturating_sub(300)..w.saturating_sub(20) {
                let p = &px[y * pitch + x * 4..][..3];
                if p.iter().all(|&v| v >= 140) {
                    sy += y;
                    cy += 1;
                }
            }
        }
        let yb = if cy > 3 { h as f64 - sy as f64 / cy as f64 } else { -1. };
        // (the size the frame was drawn at, as the app paints it with NETHERFLOW_SIZE_MARK: a colour at 28, 28)
        let mk = if w > 28 && h > 28 { px[28 * pitch + 28 * 4..][..3].iter().rev().map(|v| format!("{v:02x}")).collect::<String>() } else { "-".into() };
        let odd = f(0, 1) > 0.01 || f(0, 2) > 0.3 || f(1, 2) > 0.5 || f(2, 2) > 0.5;
        let keep = (odd && saved < 60) || n % 40 == 5 || std::env::var("KEEP").ok().and_then(|k| k.split_once('-').map(|(a, b)| (a.parse::<usize>().unwrap_or(0)..=b.parse().unwrap_or(0)).contains(&n))).unwrap_or(false);
        let name = if keep { format!("f{n:05}_{w}x{h}.bgra") } else { String::new() };
        writeln!(log, "{n} {:.4} {} {} xr {xr:.1} sum {sum} yb {yb:.1} mk {mk} tex {}x{} | white {:.3} r {:.3} b {:.3} l {:.3} | black {:.3} r {:.3} b {:.3} l {:.3} t {:.3} {name}",
            at as f64 / 1e7, cs.Width, cs.Height, desc.Width, desc.Height, f(0, 1), f(1, 1), f(2, 1), f(3, 1), f(0, 2), f(1, 2), f(2, 2), f(3, 2), f(4, 2)).unwrap();
        if keep {
            saved += odd as usize;
            let mut buf = Vec::with_capacity(w * h * 4 + 8);
            buf.extend_from_slice(&(w as u32).to_le_bytes());
            buf.extend_from_slice(&(h as u32).to_le_bytes());
            for y in 0..h {
                buf.extend_from_slice(&px[y * pitch..y * pitch + w * 4]);
            }
            std::fs::write(out.join(&name), buf).unwrap();
        }
        unsafe { ctx.Unmap(st, 0) };
    }
    session.Close()?;
    pool.Close()?;
    println!("{n} frames");
    Ok(())
}
