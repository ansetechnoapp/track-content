//! Capture native de la fenêtre Desktop (Windows PrintWindow + recadrage par zone).

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct ZoneRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CapturePixelRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CapturedImageMeta {
    pub width: u32,
    pub height: u32,
    pub byte_len: u64,
    pub sha256: String,
}

pub fn clamp_zone_rect(
    logical: ZoneRect,
    scale: f64,
    img_w: u32,
    img_h: u32,
) -> Option<CapturePixelRect> {
    if !scale.is_finite() || scale <= 0.0 || img_w < 16 || img_h < 16 {
        return None;
    }
    if !logical.x.is_finite()
        || !logical.y.is_finite()
        || !logical.width.is_finite()
        || !logical.height.is_finite()
    {
        return None;
    }
    let raw_x0 = (logical.x * scale).round();
    let raw_y0 = (logical.y * scale).round();
    let raw_x1 = ((logical.x + logical.width) * scale).round();
    let raw_y1 = ((logical.y + logical.height) * scale).round();

    let x0 = raw_x0.clamp(0.0, img_w as f64) as u32;
    let y0 = raw_y0.clamp(0.0, img_h as f64) as u32;
    let x1 = raw_x1.clamp(0.0, img_w as f64) as u32;
    let y1 = raw_y1.clamp(0.0, img_h as f64) as u32;

    let width = x1.saturating_sub(x0);
    let height = y1.saturating_sub(y0);
    if width < 16 || height < 16 {
        return None;
    }
    Some(CapturePixelRect {
        x: x0,
        y: y0,
        width,
        height,
    })
}

#[cfg(windows)]
pub fn capture_window_to_png(
    window: &tao::window::Window,
    crop_px: Option<CapturePixelRect>,
    output_path: &Path,
) -> Result<CapturedImageMeta, String> {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection,
        DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, HBITMAP, HDC, ReleaseDC, SelectObject,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect;
    use wry::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    unsafe extern "system" {
        fn PrintWindow(hwnd: *mut std::ffi::c_void, hdc_blt: HDC, n_flags: u32) -> i32;
    }

    const PW_RENDERFULLCONTENT: u32 = 0x0000_0002;

    let handle = window
        .window_handle()
        .map_err(|e| format!("Impossible d'obtenir le handle fenêtre : {e}"))?;
    let hwnd = match handle.as_raw() {
        RawWindowHandle::Win32(win32) => win32.hwnd.get() as *mut std::ffi::c_void,
        _ => return Err("Handle fenêtre non-Win32.".into()),
    };

    let mut rect = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: hwnd is a valid Win32 window handle from tao::window::Window.
    if unsafe { GetClientRect(hwnd, &mut rect) } == 0 {
        return Err("GetClientRect a échoué.".into());
    }
    let width = (rect.right - rect.left).max(0) as u32;
    let height = (rect.bottom - rect.top).max(0) as u32;
    if width == 0 || height == 0 {
        return Err("La fenêtre Desktop est minimisée ou de taille nulle.".into());
    }

    struct GdiGuard {
        hwnd: *mut std::ffi::c_void,
        screen_dc: HDC,
        mem_dc: HDC,
        bitmap: HBITMAP,
        old_obj: *mut std::ffi::c_void,
    }
    impl Drop for GdiGuard {
        fn drop(&mut self) {
            unsafe {
                if !self.mem_dc.is_null() && !self.old_obj.is_null() {
                    SelectObject(self.mem_dc, self.old_obj);
                }
                if !self.bitmap.is_null() {
                    DeleteObject(self.bitmap);
                }
                if !self.mem_dc.is_null() {
                    DeleteDC(self.mem_dc);
                }
                if !self.screen_dc.is_null() {
                    ReleaseDC(self.hwnd, self.screen_dc);
                }
            }
        }
    }

    let mut guard = GdiGuard {
        hwnd,
        screen_dc: std::ptr::null_mut(),
        mem_dc: std::ptr::null_mut(),
        bitmap: std::ptr::null_mut(),
        old_obj: std::ptr::null_mut(),
    };

    unsafe {
        guard.screen_dc = GetDC(hwnd);
        if guard.screen_dc.is_null() {
            return Err("GetDC a échoué.".into());
        }
        guard.mem_dc = CreateCompatibleDC(guard.screen_dc);
        if guard.mem_dc.is_null() {
            return Err("CreateCompatibleDC a échoué.".into());
        }

        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = width as i32;
        bmi.bmiHeader.biHeight = -(height as i32);
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;

        let mut bits_ptr: *mut std::ffi::c_void = std::ptr::null_mut();
        guard.bitmap = CreateDIBSection(
            guard.mem_dc,
            &bmi,
            DIB_RGB_COLORS,
            &mut bits_ptr,
            std::ptr::null_mut(),
            0,
        );
        if guard.bitmap.is_null() || bits_ptr.is_null() {
            return Err("CreateDIBSection a échoué.".into());
        }
        guard.old_obj = SelectObject(guard.mem_dc, guard.bitmap);

        if PrintWindow(hwnd, guard.mem_dc, PW_RENDERFULLCONTENT) == 0
            && PrintWindow(hwnd, guard.mem_dc, 0) == 0
        {
            return Err("PrintWindow a échoué.".into());
        }

        let byte_count = (width as usize) * (height as usize) * 4;
        let bgra = std::slice::from_raw_parts(bits_ptr as *const u8, byte_count);
        let mut rgba = Vec::with_capacity(byte_count);
        for chunk in bgra.chunks_exact(4) {
            rgba.push(chunk[2]);
            rgba.push(chunk[1]);
            rgba.push(chunk[0]);
            rgba.push(255);
        }
        drop(guard);

        let full_img = image::RgbaImage::from_raw(width, height, rgba)
            .ok_or("Impossible de construire l'image RGBA.")?;
        let final_img = if let Some(crop) = crop_px
            && crop.x + crop.width <= width
            && crop.y + crop.height <= height
            && crop.width >= 16
            && crop.height >= 16
        {
            image::imageops::crop_imm(&full_img, crop.x, crop.y, crop.width, crop.height)
                .to_image()
        } else {
            full_img
        };

        if let Some(parent) = output_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Impossible de créer le dossier de capture : {e}"))?;
        }
        final_img
            .save(output_path)
            .map_err(|e| format!("Impossible d'enregistrer le PNG : {e}"))?;
        let byte_len = fs::metadata(output_path).map(|m| m.len()).unwrap_or(0);
        let sha256 = crate::editing_studio::hash_file(output_path)?;
        Ok(CapturedImageMeta {
            width: final_img.width(),
            height: final_img.height(),
            byte_len,
            sha256,
        })
    }
}

#[cfg(not(windows))]
pub fn capture_window_to_png(
    _window: &tao::window::Window,
    _crop_px: Option<CapturePixelRect>,
    _output_path: &Path,
) -> Result<CapturedImageMeta, String> {
    Err("Capture fenêtre native disponible uniquement sur Windows.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screenshot_clamp_zone_rect_scales_clamps_and_rejects_degenerate_boxes() {
        let r1 = clamp_zone_rect(
            ZoneRect {
                x: 100.0,
                y: 50.0,
                width: 400.0,
                height: 300.0,
            },
            1.25,
            1920,
            1080,
        )
        .expect("valid scaled rect");
        assert_eq!(r1.x, 125);
        assert_eq!(r1.y, 63);
        assert_eq!(r1.width, 500);
        assert_eq!(r1.height, 375);

        let clamped = clamp_zone_rect(
            ZoneRect {
                x: -20.0,
                y: 500.0,
                width: 200.0,
                height: 500.0,
            },
            1.5,
            1920,
            1080,
        )
        .expect("clamped rect");
        assert_eq!(clamped.x, 0);
        assert_eq!(clamped.y, 750);
        assert_eq!(clamped.width, 270);
        assert_eq!(clamped.height, 330);

        assert!(
            clamp_zone_rect(
                ZoneRect {
                    x: 10.0,
                    y: 10.0,
                    width: 5.0,
                    height: 100.0,
                },
                1.0,
                1920,
                1080,
            )
            .is_none()
        );
    }
}
