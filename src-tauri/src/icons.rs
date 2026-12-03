use base64::{engine::general_purpose::STANDARD, Engine as _};
use std::collections::HashMap;
use std::ffi::{c_void, OsStr};
use std::os::windows::ffi::OsStrExt;
use std::sync::{Mutex, OnceLock};
use windows::core::PCWSTR;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO};

static CACHE: OnceLock<Mutex<HashMap<String, Option<String>>>> = OnceLock::new();
const CACHE_LIMIT: usize = 96;

pub fn for_path(path: &str) -> Option<String> {
    let path = path.trim();
    if path.is_empty() {
        return None;
    }
    let key = path.to_lowercase();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(cache) = cache.lock() {
        if let Some(v) = cache.get(&key) {
            return v.clone();
        }
    }
    let value = extract(path);
    if value.is_none() {
        // Do not cache misses: the file may appear later.
        return None;
    }
    if let Ok(mut cache) = cache.lock() {
        // Keeps a long session with many edited paths from growing forever.
        if cache.len() >= CACHE_LIMIT {
            cache.clear();
        }
        cache.insert(key, value.clone());
    }
    value
}

fn image_mime(path: &str) -> Option<&'static str> {
    let ext = std::path::Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())?;
    match ext.as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "webp" => Some("image/webp"),
        "gif" => Some("image/gif"),
        "bmp" => Some("image/bmp"),
        "svg" => Some("image/svg+xml"),
        "ico" => Some("image/x-icon"),
        _ => None,
    }
}

// A custom icon is shown as-is, so an image file goes straight to the webview
// instead of the shell's generic "picture file" glyph.
fn image_data_url(path: &str, mime: &str) -> Option<String> {
    const MAX: u64 = 4 * 1024 * 1024;
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    Some(format!("data:{mime};base64,{}", STANDARD.encode(bytes)))
}

fn extract(path: &str) -> Option<String> {
    if path.contains("://") || path.starts_with("ms-") || path.starts_with("shell:") {
        return None;
    }
    if let Some(mime) = image_mime(path) {
        return image_data_url(path, mime);
    }
    unsafe {
        let p = std::path::Path::new(path);
        let is_dir = p.is_dir();
        let exists = p.exists();
        let attrs = if is_dir {
            FILE_ATTRIBUTE_DIRECTORY
        } else {
            FILE_ATTRIBUTE_NORMAL
        };
        let wide: Vec<u16> = OsStr::new(path)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let mut info = SHFILEINFOW::default();
        let mut flags = SHGFI_ICON | SHGFI_LARGEICON;
        if !exists || is_dir {
            flags |= SHGFI_USEFILEATTRIBUTES;
        }
        let ok = SHGetFileInfoW(
            PCWSTR(wide.as_ptr()),
            attrs,
            Some(&mut info),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            flags,
        );
        if ok == 0 || info.hIcon.0.is_null() {
            return None;
        }
        let result = hicon_rgba(info.hIcon).and_then(|(w, h, rgba)| encode_png(w, h, &rgba));
        let _ = DestroyIcon(info.hIcon);
        result
    }
}

unsafe fn hicon_rgba(icon: HICON) -> Option<(usize, usize, Vec<u8>)> {
    let mut ii = ICONINFO::default();
    if GetIconInfo(icon, &mut ii).is_err() {
        return None;
    }

    let mut bmp = BITMAP::default();
    let ok = GetObjectW(
        HGDIOBJ(ii.hbmColor.0),
        std::mem::size_of::<BITMAP>() as i32,
        Some(&mut bmp as *mut _ as *mut c_void),
    );
    if ok == 0 || bmp.bmWidth <= 0 || bmp.bmHeight <= 0 {
        cleanup(&ii);
        return None;
    }

    let w = bmp.bmWidth;
    let h = bmp.bmHeight;
    let hdc = GetDC(None);
    let mem = CreateCompatibleDC(Some(hdc));

    let mut bi = BITMAPINFO::default();
    bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    bi.bmiHeader.biWidth = w;
    bi.bmiHeader.biHeight = -h;
    bi.bmiHeader.biPlanes = 1;
    bi.bmiHeader.biBitCount = 32;
    bi.bmiHeader.biCompression = BI_RGB.0;

    let mut buf = vec![0u8; (w as usize) * (h as usize) * 4];
    let lines = GetDIBits(
        mem,
        ii.hbmColor,
        0,
        h as u32,
        Some(buf.as_mut_ptr() as *mut c_void),
        &mut bi,
        DIB_RGB_COLORS,
    );

    if lines == 0 {
        let _ = DeleteDC(mem);
        ReleaseDC(None, hdc);
        cleanup(&ii);
        return None;
    }

    // Some shell icons come without an alpha channel; derive it from the mask.
    if buf.chunks_exact(4).all(|px| px[3] == 0) && !ii.hbmMask.0.is_null() {
        let stride = (((w as usize) + 31) / 32) * 4;
        let mut mask = vec![0u8; stride * h as usize];
        let mut bmi = BITMAPINFO::default();
        bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = w;
        bmi.bmiHeader.biHeight = -h;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 1;
        bmi.bmiHeader.biCompression = BI_RGB.0;
        let got = GetDIBits(
            mem,
            ii.hbmMask,
            0,
            h as u32,
            Some(mask.as_mut_ptr() as *mut c_void),
            &mut bmi,
            DIB_RGB_COLORS,
        );
        if got != 0 {
            for y in 0..h as usize {
                for x in 0..w as usize {
                    let bit = (mask[y * stride + x / 8] >> (7 - (x % 8))) & 1;
                    buf[(y * (w as usize) + x) * 4 + 3] = if bit == 1 { 0 } else { 255 };
                }
            }
        }
    }

    for px in buf.chunks_exact_mut(4) {
        px.swap(0, 2);
    }

    let _ = DeleteDC(mem);
    ReleaseDC(None, hdc);
    cleanup(&ii);
    Some((w as usize, h as usize, buf))
}

unsafe fn cleanup(ii: &ICONINFO) {
    if !ii.hbmColor.0.is_null() {
        let _ = DeleteObject(HGDIOBJ(ii.hbmColor.0));
    }
    if !ii.hbmMask.0.is_null() {
        let _ = DeleteObject(HGDIOBJ(ii.hbmMask.0));
    }
}

fn encode_png(w: usize, h: usize, rgba: &[u8]) -> Option<String> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w as u32, h as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().ok()?;
        writer.write_image_data(rgba).ok()?;
    }
    Some(format!("data:image/png;base64,{}", STANDARD.encode(&out)))
}
