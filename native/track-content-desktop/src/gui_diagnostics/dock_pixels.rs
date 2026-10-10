//! Screen pixels include the native Chromium child, unlike egui's framebuffer.
use image::ImageEncoder;
use std::path::Path;
use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, ClientToScreen,
        CreateCompatibleBitmap, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC,
        GetDIBits, ReleaseDC, SRCCOPY, SelectObject,
    },
    UI::WindowsAndMessaging::GetClientRect,
};

pub fn capture(parent: HWND, output: &Path, child: &serde_json::Value) -> Result<bool, String> {
    let mut rect = RECT::default();
    let mut origin = POINT::default();
    // SAFETY: Query this diagnostic's live native parent, then copy its client
    // area from the desktop. Every acquired GDI object is released below.
    unsafe {
        if GetClientRect(parent, &mut rect) == 0 || ClientToScreen(parent, &mut origin) == 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let width = rect.right.max(1);
        let height = rect.bottom.max(1);
        let screen = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, width, height);
        if screen.is_null() || dc.is_null() || bitmap.is_null() {
            if !bitmap.is_null() {
                DeleteObject(bitmap);
            }
            if !dc.is_null() {
                DeleteDC(dc);
            }
            if !screen.is_null() {
                ReleaseDC(std::ptr::null_mut(), screen);
            }
            return Err("Capture GDI indisponible".into());
        }
        let previous = SelectObject(dc, bitmap);
        let copied = BitBlt(
            dc,
            0,
            0,
            width,
            height,
            screen,
            origin.x,
            origin.y,
            SRCCOPY | CAPTUREBLT,
        );
        SelectObject(dc, previous);
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut pixels = vec![0u8; width as usize * height as usize * 4];
        let rows = GetDIBits(
            dc,
            bitmap,
            0,
            height as u32,
            pixels.as_mut_ptr().cast(),
            &mut info,
            DIB_RGB_COLORS,
        );
        DeleteObject(bitmap);
        DeleteDC(dc);
        ReleaseDC(std::ptr::null_mut(), screen);
        if copied == 0 || rows != height {
            return Err("Lecture des pixels native incomplète".into());
        }
        for pixel in pixels.chunks_exact_mut(4) {
            pixel.swap(0, 2);
            pixel[3] = 255;
        }
        let x = child["x"].as_i64().ok_or("Origine CEF absente")?
            + child["width"].as_i64().ok_or("Largeur CEF absente")? / 2;
        let y = child["y"].as_i64().ok_or("Origine CEF absente")?
            + child["height"].as_i64().ok_or("Hauteur CEF absente")? / 2;
        let index = ((y.clamp(0, (height - 1) as i64) * width as i64
            + x.clamp(0, (width - 1) as i64))
            * 4) as usize;
        // The loopback fixture fills its viewport with #245a9a.
        let painted = pixels[index..index + 3]
            .iter()
            .zip([36u8, 90, 154])
            .all(|(a, b)| a.abs_diff(b) <= 4);
        image::codecs::png::PngEncoder::new(
            std::fs::File::create(output).map_err(|e| e.to_string())?,
        )
        .write_image(
            &pixels,
            width as u32,
            height as u32,
            image::ExtendedColorType::Rgba8,
        )
        .map_err(|e| e.to_string())?;
        Ok(painted)
    }
}
