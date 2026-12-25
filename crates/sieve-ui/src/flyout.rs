//! Native Win32 system tray quick-control flyout (~0 extra RAM, zero WebView2).
//! Minimal ByKyo design mirroring the main app's Quick Controls sidebar.

#[derive(Clone, Copy, Debug, Default)]
pub struct FlyoutSnapshot {
    pub service_connected: bool,
    pub running: bool,
    pub busy: bool,
    pub gsb_active: bool,
    pub adblock_on: bool,
    pub hotspot_on: bool,
    pub english: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlyoutAction {
    ToggleProtection,
    ToggleGsb,
    ToggleAdBlock,
    OpenLan,
    OpenHotspot,
    OpenDashboard,
}

/// Pure coordinate helper clamped inside the monitor's work area (`rcWork`).
#[allow(clippy::too_many_arguments)]
pub fn clamp_flyout_origin(
    cursor_x: i32,
    cursor_y: i32,
    width: i32,
    height: i32,
    work_left: i32,
    work_top: i32,
    work_right: i32,
    work_bottom: i32,
    margin: i32,
) -> (i32, i32) {
    let min_x = work_left + margin;
    let max_x = (work_right - width - margin).max(min_x);
    let min_y = work_top + margin;
    let max_y = (work_bottom - height - margin).max(min_y);

    let x = (cursor_x - width / 2).clamp(min_x, max_x);
    let prefer_above = cursor_y > (work_top + work_bottom) / 2;
    let y = if prefer_above {
        (cursor_y - height - margin).clamp(min_y, max_y)
    } else {
        (cursor_y + margin).clamp(min_y, max_y)
    };
    (x, y)
}

#[cfg(windows)]
mod win_impl {
    use super::{clamp_flyout_origin, FlyoutAction, FlyoutSnapshot};
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows::Win32::Graphics::Dwm::DwmSetWindowAttribute;
    use windows::Win32::Graphics::Gdi::{
        BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreatePen,
        CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, EndPaint, FillRect, GetDeviceCaps,
        GetMonitorInfoW, InvalidateRect, MonitorFromPoint, RoundRect, SelectObject, SetBkMode,
        SetDIBitsToDevice, SetTextColor, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CLEARTYPE_QUALITY,
        DEFAULT_CHARSET, DIB_RGB_COLORS, DT_CENTER, DT_LEFT, DT_SINGLELINE, DT_VCENTER, FW_BOLD,
        FW_NORMAL, FW_SEMIBOLD, HDC, LOGPIXELSX, MONITORINFO, MONITOR_DEFAULTTONEAREST, NULL_PEN,
        PAINTSTRUCT, PS_SOLID, SRCCOPY, TRANSPARENT,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_ESCAPE,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, GetClientRect, GetCursorPos, LoadCursorW, PostMessageW,
        RegisterClassW, SetCursor, SetForegroundWindow, SetWindowPos, ShowWindow, HWND_TOPMOST,
        IDC_ARROW, IDC_HAND, SWP_NOACTIVATE, SW_HIDE, SW_SHOW, WA_INACTIVE, WM_ACTIVATE, WM_APP,
        WM_KEYDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_SETCURSOR, WM_TIMER, WNDCLASSW,
        WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
    };

    const WM_MOUSELEAVE_MSG: u32 = 0x02A3;
    pub const WM_FLYOUT_ACTION: u32 = WM_APP + 20;
    pub const WM_FLYOUT_REFRESH: u32 = WM_APP + 21;
    const TIMER_POLL: usize = 2;

    const LOGICAL_W: i32 = 286;
    const LOGICAL_H: i32 = 312;

    fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
        COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16))
    }

    struct Palette {
        bg: COLORREF,
        bg_bytes: [u8; 3],
        card: COLORREF,
        card_hover: COLORREF,
        border: COLORREF,
        border_hi: COLORREF,
        text: COLORREF,
        muted: COLORREF,
        yellow: COLORREF,
        yellow_hover: COLORREF,
        dark_on_yellow: COLORREF,
        green: COLORREF,
        green_dim: COLORREF,
        amber: COLORREF,
        amber_dim: COLORREF,
        seg_bg: COLORREF,
        seg_off: COLORREF,
    }

    fn palette() -> Palette {
        // Default ByKyo palette (matte black + pure white + vibrant yellow)
        Palette {
            bg: rgb(9, 9, 11),
            bg_bytes: [9, 9, 11],
            card: rgb(18, 18, 22),
            card_hover: rgb(26, 26, 33),
            border: rgb(39, 39, 47),
            border_hi: rgb(250, 204, 21),
            text: rgb(255, 255, 255),
            muted: rgb(161, 161, 170),
            yellow: rgb(250, 204, 21),
            yellow_hover: rgb(253, 224, 71),
            dark_on_yellow: rgb(9, 9, 11),
            green: rgb(34, 197, 94),
            green_dim: rgb(14, 38, 24),
            amber: rgb(250, 204, 21),
            amber_dim: rgb(42, 34, 12),
            seg_bg: rgb(11, 11, 14),
            seg_off: rgb(36, 36, 44),
        }
    }

    struct FlyoutState {
        hwnd: isize,
        owner_hwnd: isize,
        snap: FlyoutSnapshot,
        hover: Option<FlyoutAction>,
        tracking_leave: bool,
        last_hide: Option<Instant>,
        dpi: i32,
        logo_cache: Option<(usize, bool, Vec<u8>)>,
    }

    static STATE: Mutex<FlyoutState> = Mutex::new(FlyoutState {
        hwnd: 0,
        owner_hwnd: 0,
        snap: FlyoutSnapshot {
            service_connected: false,
            running: false,
            busy: false,
            gsb_active: false,
            adblock_on: false,
            hotspot_on: false,
            english: false,
        },
        hover: None,
        tracking_leave: false,
        last_hide: None,
        dpi: 96,
        logo_cache: None,
    });

    fn sc(logical: i32, dpi: i32) -> i32 {
        (logical * dpi + 48) / 96
    }

    fn hit_rect(px: i32, py: i32, rc: RECT) -> bool {
        px >= rc.left && px < rc.right && py >= rc.top && py < rc.bottom
    }

    struct Layout {
        primary_btn: RECT,
        tile_gsb: RECT,
        tile_ads: RECT,
        tile_lan: RECT,
        tile_hotspot: RECT,
        footer_open: RECT,
    }

    fn layout(dpi: i32) -> Layout {
        let w = sc(LOGICAL_W, dpi);
        let pad = sc(14, dpi);
        let gap = sc(8, dpi);
        let inner_w = w - pad * 2;
        let tile_w = (inner_w - gap) / 2;

        let btn_top = sc(54, dpi);
        let btn_h = sc(38, dpi);

        let r1_top = btn_top + btn_h + sc(10, dpi);
        let tile_h = sc(72, dpi);
        let r2_top = r1_top + tile_h + gap;
        let tile2_h = sc(62, dpi);

        let footer_top = r2_top + tile2_h + sc(10, dpi);
        let footer_h = sc(34, dpi);

        Layout {
            primary_btn: RECT {
                left: pad,
                top: btn_top,
                right: w - pad,
                bottom: btn_top + btn_h,
            },
            tile_gsb: RECT {
                left: pad,
                top: r1_top,
                right: pad + tile_w,
                bottom: r1_top + tile_h,
            },
            tile_ads: RECT {
                left: pad + tile_w + gap,
                top: r1_top,
                right: w - pad,
                bottom: r1_top + tile_h,
            },
            tile_lan: RECT {
                left: pad,
                top: r2_top,
                right: pad + tile_w,
                bottom: r2_top + tile2_h,
            },
            tile_hotspot: RECT {
                left: pad + tile_w + gap,
                top: r2_top,
                right: w - pad,
                bottom: r2_top + tile2_h,
            },
            footer_open: RECT {
                left: pad,
                top: footer_top,
                right: w - pad,
                bottom: footer_top + footer_h,
            },
        }
    }

    fn hit_test(px: i32, py: i32, dpi: i32) -> Option<FlyoutAction> {
        let l = layout(dpi);
        if hit_rect(px, py, l.primary_btn) {
            Some(FlyoutAction::ToggleProtection)
        } else if hit_rect(px, py, l.tile_gsb) {
            Some(FlyoutAction::ToggleGsb)
        } else if hit_rect(px, py, l.tile_ads) {
            Some(FlyoutAction::ToggleAdBlock)
        } else if hit_rect(px, py, l.tile_lan) {
            Some(FlyoutAction::OpenLan)
        } else if hit_rect(px, py, l.tile_hotspot) {
            Some(FlyoutAction::OpenHotspot)
        } else if hit_rect(px, py, l.footer_open) {
            Some(FlyoutAction::OpenDashboard)
        } else {
            None
        }
    }

    fn blended_elek_bgra(size: usize, active: bool, bg_rgb: [u8; 3]) -> Vec<u8> {
        let rgba = crate::render_elek_rgba(size, active);
        let mut bgra = vec![0u8; size * size * 4];
        for i in 0..(size * size) {
            let s = i * 4;
            let a = rgba[s + 3] as f32 / 255.0;
            let r = (rgba[s] as f32 * a + bg_rgb[0] as f32 * (1.0 - a)).round() as u8;
            let g = (rgba[s + 1] as f32 * a + bg_rgb[1] as f32 * (1.0 - a)).round() as u8;
            let b = (rgba[s + 2] as f32 * a + bg_rgb[2] as f32 * (1.0 - a)).round() as u8;
            bgra[s] = b;
            bgra[s + 1] = g;
            bgra[s + 2] = r;
            bgra[s + 3] = 255;
        }
        bgra
    }

    unsafe fn fill_round_rect(
        hdc: HDC,
        rc: RECT,
        radius: i32,
        fill: COLORREF,
        stroke: Option<COLORREF>,
    ) {
        let pen = match stroke {
            Some(c) => CreatePen(PS_SOLID, 1, c),
            None => windows::Win32::Graphics::Gdi::HPEN(
                windows::Win32::Graphics::Gdi::GetStockObject(NULL_PEN).0,
            ),
        };
        let brush = CreateSolidBrush(fill);
        let old_p = SelectObject(hdc, pen);
        let old_b = SelectObject(hdc, brush);
        let _ = RoundRect(hdc, rc.left, rc.top, rc.right, rc.bottom, radius, radius);
        SelectObject(hdc, old_b);
        SelectObject(hdc, old_p);
        let _ = DeleteObject(brush);
        if stroke.is_some() {
            let _ = DeleteObject(pen);
        }
    }

    unsafe fn draw_text_line(
        hdc: HDC,
        text: &str,
        mut rc: RECT,
        color: COLORREF,
        flags: u32,
        font_h: i32,
        weight: i32,
    ) {
        let face: Vec<u16> = "Segoe UI\0".encode_utf16().collect();
        let font = CreateFontW(
            -font_h,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET.0 as u32,
            0,
            0,
            CLEARTYPE_QUALITY.0 as u32,
            0,
            PCWSTR(face.as_ptr()),
        );
        let old_f = SelectObject(hdc, font);
        let _ = SetTextColor(hdc, color);
        let _ = SetBkMode(hdc, TRANSPARENT);
        let mut wide: Vec<u16> = text.encode_utf16().collect();
        let _ = DrawTextW(
            hdc,
            &mut wide,
            &mut rc,
            windows::Win32::Graphics::Gdi::DRAW_TEXT_FORMAT(flags),
        );
        SelectObject(hdc, old_f);
        let _ = DeleteObject(font);
    }

    unsafe fn draw_toggle_tile(
        hdc: HDC,
        rc: RECT,
        label: &str,
        on: bool,
        hovered: bool,
        dpi: i32,
        pal: &Palette,
    ) {
        let fill = if hovered { pal.card_hover } else { pal.card };
        let border = if on {
            pal.green
        } else if hovered {
            pal.border_hi
        } else {
            pal.border
        };
        fill_round_rect(hdc, rc, sc(11, dpi), fill, Some(border));

        draw_text_line(
            hdc,
            label,
            RECT {
                left: rc.left + sc(6, dpi),
                top: rc.top + sc(10, dpi),
                right: rc.right - sc(6, dpi),
                bottom: rc.top + sc(32, dpi),
            },
            pal.text,
            DT_CENTER.0 | DT_VCENTER.0 | DT_SINGLELINE.0,
            sc(12, dpi),
            FW_BOLD.0 as i32,
        );

        let seg_pad = sc(12, dpi);
        let seg_rc = RECT {
            left: rc.left + seg_pad,
            top: rc.bottom - sc(30, dpi),
            right: rc.right - seg_pad,
            bottom: rc.bottom - sc(10, dpi),
        };
        fill_round_rect(hdc, seg_rc, sc(7, dpi), pal.seg_bg, Some(pal.border));

        let mid = (seg_rc.left + seg_rc.right) / 2;
        let inset = sc(2, dpi);
        let on_rc = RECT {
            left: seg_rc.left + inset,
            top: seg_rc.top + inset,
            right: mid - sc(1, dpi),
            bottom: seg_rc.bottom - inset,
        };
        let off_rc = RECT {
            left: mid + sc(1, dpi),
            top: seg_rc.top + inset,
            right: seg_rc.right - inset,
            bottom: seg_rc.bottom - inset,
        };
        if on {
            fill_round_rect(hdc, on_rc, sc(5, dpi), pal.yellow, None);
        } else {
            fill_round_rect(hdc, off_rc, sc(5, dpi), pal.seg_off, None);
        }
        draw_text_line(
            hdc,
            "On",
            on_rc,
            if on { pal.dark_on_yellow } else { pal.muted },
            DT_CENTER.0 | DT_VCENTER.0 | DT_SINGLELINE.0,
            sc(10, dpi),
            FW_BOLD.0 as i32,
        );
        draw_text_line(
            hdc,
            "Off",
            off_rc,
            if !on { pal.text } else { pal.muted },
            DT_CENTER.0 | DT_VCENTER.0 | DT_SINGLELINE.0,
            sc(10, dpi),
            FW_SEMIBOLD.0 as i32,
        );
    }

    unsafe fn draw_nav_tile(
        hdc: HDC,
        rc: RECT,
        title: &str,
        sub: &str,
        active: bool,
        hovered: bool,
        dpi: i32,
        pal: &Palette,
    ) {
        let fill = if hovered { pal.card_hover } else { pal.card };
        let border = if active {
            pal.green
        } else if hovered {
            pal.border_hi
        } else {
            pal.border
        };
        fill_round_rect(hdc, rc, sc(11, dpi), fill, Some(border));

        draw_text_line(
            hdc,
            title,
            RECT {
                left: rc.left + sc(6, dpi),
                top: rc.top + sc(12, dpi),
                right: rc.right - sc(6, dpi),
                bottom: rc.top + sc(32, dpi),
            },
            pal.text,
            DT_CENTER.0 | DT_VCENTER.0 | DT_SINGLELINE.0,
            sc(12, dpi),
            FW_BOLD.0 as i32,
        );
        draw_text_line(
            hdc,
            sub,
            RECT {
                left: rc.left + sc(6, dpi),
                top: rc.top + sc(34, dpi),
                right: rc.right - sc(6, dpi),
                bottom: rc.bottom - sc(8, dpi),
            },
            if active { pal.green } else { pal.muted },
            DT_CENTER.0 | DT_VCENTER.0 | DT_SINGLELINE.0,
            sc(10, dpi),
            FW_NORMAL.0 as i32,
        );
    }

    unsafe fn paint_flyout(hwnd: HWND) {
        let (snap, hover, dpi, logo_bgra) = {
            let mut st = STATE.lock().unwrap_or_else(|e| e.into_inner());
            let logo_px = sc(26, st.dpi).clamp(20, 64) as usize;
            let active = st.snap.running;
            let need_rebuild = match &st.logo_cache {
                Some((sz, act, _)) => *sz != logo_px || *act != active,
                None => true,
            };
            if need_rebuild {
                let pal = palette();
                let bgra = blended_elek_bgra(logo_px, active, pal.bg_bytes);
                st.logo_cache = Some((logo_px, active, bgra));
            }
            let bgra = st
                .logo_cache
                .as_ref()
                .map(|(_, _, b)| b.clone())
                .unwrap_or_default();
            (st.snap, st.hover, st.dpi, bgra)
        };
        let pal = palette();
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut rc = RECT::default();
        let _ = GetClientRect(hwnd, &mut rc);
        let w = (rc.right - rc.left).max(1);
        let h = (rc.bottom - rc.top).max(1);

        let mem_dc = CreateCompatibleDC(hdc);
        let bmp = CreateCompatibleBitmap(hdc, w, h);
        let old_bmp = SelectObject(mem_dc, bmp);

        let bg_brush = CreateSolidBrush(pal.bg);
        let _ = FillRect(mem_dc, &rc, bg_brush);
        let _ = DeleteObject(bg_brush);

        let border_pen = CreatePen(PS_SOLID, 1, pal.border);
        let null_brush = windows::Win32::Graphics::Gdi::GetStockObject(
            windows::Win32::Graphics::Gdi::NULL_BRUSH,
        );
        let op = SelectObject(mem_dc, border_pen);
        let ob = SelectObject(mem_dc, null_brush);
        let _ = RoundRect(mem_dc, 0, 0, w, h, sc(14, dpi), sc(14, dpi));
        SelectObject(mem_dc, ob);
        SelectObject(mem_dc, op);
        let _ = DeleteObject(border_pen);

        let pad = sc(14, dpi);
        let logo_px = sc(26, dpi).clamp(20, 64);
        let logo_y = sc(14, dpi);
        if !logo_bgra.is_empty() {
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: logo_px,
                    biHeight: -logo_px,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                bmiColors: [Default::default()],
            };
            SetDIBitsToDevice(
                mem_dc,
                pad,
                logo_y,
                logo_px as u32,
                logo_px as u32,
                0,
                0,
                0,
                logo_px as u32,
                logo_bgra.as_ptr().cast(),
                &bmi,
                DIB_RGB_COLORS,
            );
        }

        // Brand: "Sieve" centered vertically to logo + muted "v1.0.1" next to it
        let title_x = pad + logo_px + sc(8, dpi);
        draw_text_line(
            mem_dc,
            "Sieve",
            RECT {
                left: title_x,
                top: logo_y,
                right: title_x + sc(48, dpi),
                bottom: logo_y + logo_px,
            },
            pal.text,
            DT_LEFT.0 | DT_VCENTER.0 | DT_SINGLELINE.0,
            sc(15, dpi),
            FW_BOLD.0 as i32,
        );
        draw_text_line(
            mem_dc,
            "v1.1",
            RECT {
                left: title_x + sc(46, dpi),
                top: logo_y + sc(2, dpi),
                right: title_x + sc(96, dpi),
                bottom: logo_y + logo_px,
            },
            pal.muted,
            DT_LEFT.0 | DT_VCENTER.0 | DT_SINGLELINE.0,
            sc(10, dpi),
            FW_NORMAL.0 as i32,
        );

        let en = snap.english;

        // Status pill top-right
        let (pill_txt, pill_fg, pill_bg) = if !snap.service_connected {
            (if en { "Offline" } else { "Bağlı Değil" }, pal.amber, pal.amber_dim)
        } else if snap.running {
            (if en { "• Active" } else { "• Aktif" }, pal.green, pal.green_dim)
        } else {
            (if en { "Off" } else { "Kapalı" }, pal.muted, pal.card)
        };
        let pill_rc = RECT {
            left: w - pad - sc(78, dpi),
            top: logo_y + sc(2, dpi),
            right: w - pad,
            bottom: logo_y + logo_px - sc(2, dpi),
        };
        fill_round_rect(mem_dc, pill_rc, sc(11, dpi), pill_bg, Some(pal.border));
        draw_text_line(
            mem_dc,
            pill_txt,
            pill_rc,
            pill_fg,
            DT_CENTER.0 | DT_VCENTER.0 | DT_SINGLELINE.0,
            sc(10, dpi),
            FW_SEMIBOLD.0 as i32,
        );

        let l = layout(dpi);

        // Primary button: Sieve'i Aç (ByKyo yellow) / Sieve'i Kapat (green)
        let (p_fill, p_fg, p_txt) = if snap.busy {
            (pal.card, pal.muted, if en { "Working…" } else { "İşleniyor…" })
        } else if snap.running {
            (pal.green, pal.dark_on_yellow, if en { "Stop Sieve" } else { "Sieve'i Kapat" })
        } else if hover == Some(FlyoutAction::ToggleProtection) {
            (pal.yellow_hover, pal.dark_on_yellow, if en { "Start Sieve" } else { "Sieve'i Aç" })
        } else {
            (pal.yellow, pal.dark_on_yellow, if en { "Start Sieve" } else { "Sieve'i Aç" })
        };
        fill_round_rect(mem_dc, l.primary_btn, sc(10, dpi), p_fill, None);
        draw_text_line(
            mem_dc,
            p_txt,
            l.primary_btn,
            p_fg,
            DT_CENTER.0 | DT_VCENTER.0 | DT_SINGLELINE.0,
            sc(13, dpi),
            FW_BOLD.0 as i32,
        );

        // 2x2 Quick Controls grid
        draw_toggle_tile(
            mem_dc,
            l.tile_gsb,
            if en { "GSB Mode" } else { "GSB Modu" },
            snap.gsb_active,
            hover == Some(FlyoutAction::ToggleGsb),
            dpi,
            &pal,
        );
        draw_toggle_tile(
            mem_dc,
            l.tile_ads,
            "ADS Blocker",
            snap.adblock_on,
            hover == Some(FlyoutAction::ToggleAdBlock),
            dpi,
            &pal,
        );
        draw_nav_tile(
            mem_dc,
            l.tile_lan,
            if en { "Virtual LAN" } else { "Sanal LAN" },
            if en { "Games ›" } else { "Oyun ›" },
            false,
            hover == Some(FlyoutAction::OpenLan),
            dpi,
            &pal,
        );
        draw_nav_tile(
            mem_dc,
            l.tile_hotspot,
            "Hotspot",
            if snap.hotspot_on {
                if en { "Active ›" } else { "Aktif ›" }
            } else if en {
                "Share ›"
            } else {
                "Paylaşım ›"
            },
            snap.hotspot_on,
            hover == Some(FlyoutAction::OpenHotspot),
            dpi,
            &pal,
        );

        // Bottom single button: Tam Paneli Aç ›
        let f_fill = if hover == Some(FlyoutAction::OpenDashboard) {
            pal.card_hover
        } else {
            pal.card
        };
        let f_border = if hover == Some(FlyoutAction::OpenDashboard) {
            pal.border_hi
        } else {
            pal.border
        };
        fill_round_rect(mem_dc, l.footer_open, sc(9, dpi), f_fill, Some(f_border));
        draw_text_line(
            mem_dc,
            if en { "Open Full Panel  ›" } else { "Tam Paneli Aç  ›" },
            l.footer_open,
            pal.text,
            DT_CENTER.0 | DT_VCENTER.0 | DT_SINGLELINE.0,
            sc(12, dpi),
            FW_SEMIBOLD.0 as i32,
        );

        let _ = BitBlt(hdc, 0, 0, w, h, mem_dc, 0, 0, SRCCOPY);
        SelectObject(mem_dc, old_bmp);
        let _ = DeleteObject(bmp);
        let _ = DeleteDC(mem_dc);
        let _ = EndPaint(hwnd, &ps);
    }

    unsafe extern "system" fn flyout_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_PAINT => {
                paint_flyout(hwnd);
                LRESULT(0)
            }
            WM_SETCURSOR => {
                let hover = STATE
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .hover
                    .is_some();
                if let Ok(cur) = LoadCursorW(None, if hover { IDC_HAND } else { IDC_ARROW }) {
                    let _ = SetCursor(cur);
                }
                LRESULT(1)
            }
            WM_MOUSEMOVE => {
                let x = (lparam.0 & 0xFFFF) as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                let (changed, need_track) = {
                    let mut st = STATE.lock().unwrap_or_else(|e| e.into_inner());
                    let next = hit_test(x, y, st.dpi);
                    let changed = next != st.hover;
                    st.hover = next;
                    let nt = !st.tracking_leave;
                    st.tracking_leave = true;
                    (changed, nt)
                };
                if need_track {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    let _ = TrackMouseEvent(&mut tme);
                }
                if changed {
                    let _ = InvalidateRect(hwnd, None, false);
                }
                LRESULT(0)
            }
            WM_MOUSELEAVE_MSG => {
                let changed = {
                    let mut st = STATE.lock().unwrap_or_else(|e| e.into_inner());
                    st.tracking_leave = false;
                    let c = st.hover.is_some();
                    st.hover = None;
                    c
                };
                if changed {
                    let _ = InvalidateRect(hwnd, None, false);
                }
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let x = (lparam.0 & 0xFFFF) as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                let (action, owner) = {
                    let st = STATE.lock().unwrap_or_else(|e| e.into_inner());
                    (hit_test(x, y, st.dpi), st.owner_hwnd)
                };
                if let Some(act) = action {
                    if matches!(
                        act,
                        FlyoutAction::OpenDashboard
                            | FlyoutAction::OpenLan
                            | FlyoutAction::OpenHotspot
                    ) {
                        hide_flyout();
                    }
                    if owner != 0 {
                        let code = match act {
                            FlyoutAction::ToggleProtection => 1,
                            FlyoutAction::ToggleGsb => 2,
                            FlyoutAction::ToggleAdBlock => 3,
                            FlyoutAction::OpenLan => 4,
                            FlyoutAction::OpenHotspot => 5,
                            FlyoutAction::OpenDashboard => 6,
                        };
                        let _ = PostMessageW(
                            HWND(owner as *mut _),
                            WM_FLYOUT_ACTION,
                            WPARAM(code),
                            LPARAM(0),
                        );
                    }
                }
                LRESULT(0)
            }
            WM_KEYDOWN => {
                if wparam.0 as u16 == VK_ESCAPE.0 {
                    hide_flyout();
                }
                LRESULT(0)
            }
            WM_ACTIVATE => {
                if (wparam.0 & 0xFFFF) as u32 == WA_INACTIVE {
                    hide_flyout();
                }
                LRESULT(0)
            }
            WM_TIMER => {
                if wparam.0 == TIMER_POLL {
                    let owner = STATE.lock().unwrap_or_else(|e| e.into_inner()).owner_hwnd;
                    if owner != 0 {
                        let _ = PostMessageW(
                            HWND(owner as *mut _),
                            WM_FLYOUT_REFRESH,
                            WPARAM(0),
                            LPARAM(0),
                        );
                    }
                }
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    pub fn ensure_created(owner: HWND) -> HWND {
        let mut st = STATE.lock().unwrap_or_else(|e| e.into_inner());
        if st.hwnd != 0 {
            return HWND(st.hwnd as *mut _);
        }
        unsafe {
            let hinst: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
            let class_name: Vec<u16> = "SieveTrayFlyoutWnd\0".encode_utf16().collect();
            let wc = WNDCLASSW {
                lpfnWndProc: Some(flyout_proc),
                hInstance: hinst,
                lpszClassName: PCWSTR(class_name.as_ptr()),
                ..Default::default()
            };
            let _ = RegisterClassW(&wc);
            let hwnd = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                PCWSTR(class_name.as_ptr()),
                PCWSTR(class_name.as_ptr()),
                WS_POPUP,
                0,
                0,
                LOGICAL_W,
                LOGICAL_H,
                None,
                None,
                hinst,
                None,
            )
            .unwrap_or_default();
            if !hwnd.is_invalid() {
                let round_pref: i32 = 2; // DWMWCP_ROUND on Windows 11
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    windows::Win32::Graphics::Dwm::DWMWINDOWATTRIBUTE(33),
                    &round_pref as *const i32 as *const _,
                    std::mem::size_of::<i32>() as u32,
                );
                let hdc = windows::Win32::Graphics::Gdi::GetDC(hwnd);
                let dpi = if !hdc.is_invalid() {
                    let d = GetDeviceCaps(hdc, LOGPIXELSX).clamp(72, 288);
                    let _ = windows::Win32::Graphics::Gdi::ReleaseDC(hwnd, hdc);
                    d
                } else {
                    96
                };
                st.hwnd = hwnd.0 as isize;
                st.owner_hwnd = owner.0 as isize;
                st.dpi = dpi;
            }
            hwnd
        }
    }

    pub fn is_visible() -> bool {
        let raw = STATE.lock().unwrap_or_else(|e| e.into_inner()).hwnd;
        if raw == 0 {
            return false;
        }
        unsafe {
            windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(HWND(raw as *mut _)).as_bool()
        }
    }

    pub fn hide_flyout() {
        let hwnd_raw = {
            let mut st = STATE.lock().unwrap_or_else(|e| e.into_inner());
            if st.hwnd == 0 {
                return;
            }
            st.hover = None;
            st.tracking_leave = false;
            st.last_hide = Some(Instant::now());
            st.hwnd
        };
        unsafe {
            let hwnd = HWND(hwnd_raw as *mut _);
            let _ = windows::Win32::UI::WindowsAndMessaging::KillTimer(hwnd, TIMER_POLL);
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
    }

    pub fn toggle_flyout(owner: HWND, snap: FlyoutSnapshot) {
        let hwnd = ensure_created(owner);
        if hwnd.is_invalid() {
            return;
        }
        if is_visible() {
            hide_flyout();
            return;
        }
        let recently_hidden = STATE
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .last_hide
            .is_some_and(|t| t.elapsed() < Duration::from_millis(200));
        if recently_hidden {
            return;
        }
        unsafe {
            let hdc = windows::Win32::Graphics::Gdi::GetDC(hwnd);
            let dpi = if !hdc.is_invalid() {
                let d = GetDeviceCaps(hdc, LOGPIXELSX).clamp(72, 288);
                let _ = windows::Win32::Graphics::Gdi::ReleaseDC(hwnd, hdc);
                d
            } else {
                96
            };
            {
                let mut st = STATE.lock().unwrap_or_else(|e| e.into_inner());
                st.snap = snap;
                st.dpi = dpi;
                st.hover = None;
            }
            let w = sc(LOGICAL_W, dpi);
            let h = sc(LOGICAL_H, dpi);
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let hmon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            let (wl, wt, wr, wb) = if GetMonitorInfoW(hmon, &mut mi).as_bool() {
                (
                    mi.rcWork.left,
                    mi.rcWork.top,
                    mi.rcWork.right,
                    mi.rcWork.bottom,
                )
            } else {
                (0, 0, 1920, 1080)
            };
            let (x, y) = clamp_flyout_origin(pt.x, pt.y, w, h, wl, wt, wr, wb, sc(10, dpi));
            let _ = SetWindowPos(hwnd, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE);
            let _ = InvalidateRect(hwnd, None, false);
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);
            let _ = windows::Win32::UI::WindowsAndMessaging::SetTimer(
                hwnd,
                TIMER_POLL,
                2000,
                None,
            );
            let _ = PostMessageW(owner, WM_FLYOUT_REFRESH, WPARAM(0), LPARAM(0));
        }
    }

    pub fn update_snapshot(snap: FlyoutSnapshot) {
        let hwnd_raw = {
            let mut st = STATE.lock().unwrap_or_else(|e| e.into_inner());
            st.snap = snap;
            st.hwnd
        };
        if hwnd_raw != 0 && is_visible() {
            unsafe {
                let _ = InvalidateRect(HWND(hwnd_raw as *mut _), None, false);
            }
        }
    }

    pub fn show_flushed_feedback() {}

    pub fn destroy() {
        let hwnd_raw = {
            let mut st = STATE.lock().unwrap_or_else(|e| e.into_inner());
            let h = st.hwnd;
            st.hwnd = 0;
            h
        };
        if hwnd_raw != 0 {
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::DestroyWindow(HWND(
                    hwnd_raw as *mut _,
                ));
            }
        }
    }
}

#[cfg(windows)]
pub use win_impl::{
    destroy, hide_flyout, show_flushed_feedback, toggle_flyout, update_snapshot, WM_FLYOUT_ACTION,
    WM_FLYOUT_REFRESH,
};

#[cfg(test)]
mod tests {
    use super::clamp_flyout_origin;

    #[test]
    fn flyout_origin_clamps_inside_work_area() {
        let (x, y) = clamp_flyout_origin(1900, 1050, 286, 312, 0, 0, 1920, 1032, 10);
        assert!(x >= 10 && x + 286 <= 1910);
        assert!(y >= 10 && y + 312 <= 1022);

        let (x, y) = clamp_flyout_origin(5, 10, 286, 312, 0, 48, 1920, 1080, 10);
        assert_eq!(x, 10);
        assert_eq!(y, 58);

        let (x, y) = clamp_flyout_origin(-100, 1060, 286, 312, -1920, 0, 0, 1032, 10);
        assert!(x >= -1910 && x + 286 <= -10);
        assert!(y >= 10 && y + 312 <= 1022);
    }
}
