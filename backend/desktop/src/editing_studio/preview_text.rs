//! Rasterisation du texte des aperçus hors-ligne.
//!
//! `resvg` est déclaré sans sa fonction `text` : un `<text>` SVG ne dessine rien.
//! Le texte passe donc par GDI et les polices installées (Segoe UI, avec le repli
//! automatique de Windows). Le résultat est un masque de couverture que l'appelant
//! colore et compose lui-même.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HorizontalAlign {
    Left,
    Center,
    Right,
}

/// Couverture 0–255 d'un bloc de texte, ligne par ligne.
pub(super) struct TextMask {
    pub width: u32,
    pub height: u32,
    pub coverage: Vec<u8>,
}

/// Dessine `text` (multi-ligne, retour à la ligne aux mots) dans au plus `max_width` pixels.
/// La largeur du masque est celle du plus long segment rendu.
#[cfg(windows)]
pub(super) fn rasterize_text(
    text: &str,
    font_px: u32,
    bold: bool,
    align: HorizontalAlign,
    max_width: u32,
) -> Option<TextMask> {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::Graphics::Gdi::{
        ANTIALIASED_QUALITY, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC,
        CreateDIBSection, CreateFontW, DEFAULT_CHARSET, DIB_RGB_COLORS, DT_CALCRECT, DT_CENTER,
        DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_WORDBREAK, DeleteDC, DeleteObject, DrawTextW, FW_BOLD,
        FW_MEDIUM, GdiFlush, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
    };

    if text.trim().is_empty() || max_width == 0 || font_px == 0 {
        return None;
    }
    let wide: Vec<u16> = text.replace('\r', "").encode_utf16().collect();
    let length = i32::try_from(wide.len()).ok()?;
    let face: Vec<u16> = "Segoe UI\0".encode_utf16().collect();
    let flags = DT_WORDBREAK | DT_NOPREFIX;
    let align_flag = match align {
        HorizontalAlign::Left => DT_LEFT,
        HorizontalAlign::Center => DT_CENTER,
        HorizontalAlign::Right => DT_RIGHT,
    };

    // SAFETY: tous les handles GDI créés ici sont locaux, vérifiés non nuls, désélectionnés
    // puis détruits avant le retour. Le DIB est lu dans ses dimensions exactes après GdiFlush.
    unsafe {
        let dc = CreateCompatibleDC(std::ptr::null_mut());
        if dc.is_null() {
            return None;
        }
        let font = CreateFontW(
            -i32::try_from(font_px).ok()?,
            0,
            0,
            0,
            if bold { FW_BOLD } else { FW_MEDIUM } as i32,
            0,
            0,
            0,
            u32::from(DEFAULT_CHARSET),
            0,
            0,
            u32::from(ANTIALIASED_QUALITY),
            0,
            face.as_ptr(),
        );
        if font.is_null() {
            DeleteDC(dc);
            return None;
        }
        let previous_font = SelectObject(dc, font);

        let mut measured = RECT {
            left: 0,
            top: 0,
            right: i32::try_from(max_width).unwrap_or(i32::MAX),
            bottom: 0,
        };
        DrawTextW(dc, wide.as_ptr(), length, &mut measured, flags | DT_CALCRECT);
        let width = measured.right.clamp(1, max_width as i32);
        let height = measured.bottom.clamp(1, 4096);

        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = width;
        info.bmiHeader.biHeight = -height;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = BI_RGB;
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let bitmap = CreateDIBSection(
            dc,
            &info,
            DIB_RGB_COLORS,
            &mut bits,
            std::ptr::null_mut(),
            0,
        );

        let mask = if bitmap.is_null() || bits.is_null() {
            None
        } else {
            let previous_bitmap = SelectObject(dc, bitmap);
            SetBkMode(dc, TRANSPARENT as i32);
            SetTextColor(dc, 0x00FF_FFFF);
            let mut area = RECT {
                left: 0,
                top: 0,
                right: width,
                bottom: height,
            };
            DrawTextW(dc, wide.as_ptr(), length, &mut area, flags | align_flag);
            GdiFlush();
            let pixels = std::slice::from_raw_parts(
                bits.cast::<u8>(),
                width as usize * height as usize * 4,
            );
            let coverage = pixels
                .chunks_exact(4)
                .map(|bgra| bgra[0].max(bgra[1]).max(bgra[2]))
                .collect();
            SelectObject(dc, previous_bitmap);
            Some(TextMask {
                width: width as u32,
                height: height as u32,
                coverage,
            })
        };

        if !bitmap.is_null() {
            DeleteObject(bitmap);
        }
        SelectObject(dc, previous_font);
        DeleteObject(font);
        DeleteDC(dc);
        mask
    }
}

/// Aucun moteur de texte hors Windows : l'aperçu garde les boîtes sans glyphes.
#[cfg(not(windows))]
pub(super) fn rasterize_text(
    _text: &str,
    _font_px: u32,
    _bold: bool,
    _align: HorizontalAlign,
    _max_width: u32,
) -> Option<TextMask> {
    None
}
