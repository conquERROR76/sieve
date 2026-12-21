//! Native Win32 system tray quick-control flyout (~0 extra RAM, zero WebView2).

#[derive(Clone, Copy, Debug, Default)]
pub struct FlyoutSnapshot {
    pub service_connected: bool,
    pub running: bool,
    pub busy: bool,
    pub active_connections: usize,
    pub avg_latency_ms: u64,
    pub smart_mode: bool,
    pub crisis_mode: bool,
    pub hotspot_on: bool,
    pub flushed_feedback: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlyoutAction {
    ToggleProtection,
    ToggleMode,
    ToggleCrisis,
    ToggleHotspot,
    FlushDns,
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
        CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, Ellipse, EndPaint, FillRect,
        GetDeviceCaps, GetMonitorInfoW, InvalidateRect, MonitorFromPoint, RoundRect, SelectObject,
        SetBkMode, SetDIBitsToDevice, SetTextColor, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
        CLEARTYPE_QUALITY, DEFAULT_CHARSET, DIB_RGB_COLORS, DT_CENTER, DT_LEFT, DT_RIGHT,
        DT_SINGLELINE, DT_VCENTER, FW_BOLD, FW_NORMAL, FW_SEMIBOLD, HDC, LOGPIXELSX, MONITORINFO,
        MONITOR_DEFAULTTONEAREST, NULL_PEN, PAINTSTRUCT, PS_SOLID, SRCCOPY, TRANSPARENT,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_ESCAPE,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, GetClientRect, GetCursorPos, LoadCursorW,
        PostMessageW, RegisterClassW, SetCursor, SetForegroundWindow, SetWindowPos, ShowWindow,
        HWND_TOPMOST, IDC_ARROW, IDC_HAND, SWP_NOACTIVATE, SW_HIDE, SW_SHOW, WA_INACTIVE,
        WM_ACTIVATE, WM_APP, WM_KEYDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_SETCURSOR,
        WM_TIMER, WNDCLASSW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
    };

    const WM_MOUSELEAVE_MSG: u32 = 0x02A3;
    pub const WM_FLYOUT_ACTION: u32 = WM_APP + 20;
    pub const WM_FLYOUT_REFRESH: u32 = WM_APP + 21;
    const TIMER_CLEAR_FLUSH: usize = 1;
    const TIMER_POLL: usize = 2;

    const LOGICAL_W: i32 = 312;
    const LOGICAL_H: i32 = 330;

    fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
        COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16))
    }

    struct Palette {
        bg: COLORREF,
        bg_bytes: [u8; 3], // R, G, B
        card: COLORREF,
        card_hover: COLORREF,
        border: COLORREF,
        text: COLORREF,
        muted: COLORREF,
        accent: COLORREF,
        accent_hover: COLORREF,
        green: COLORREF,
        green_dim: COLORREF,
        red: COLORREF,
        red_dim: COLORREF,
        amber: COLORREF,
        amber_dim: COLORREF,
        switch_off: COLORREF,
    }

    fn palette(dark: bool) -> Palette {
        if dark {
            Palette {
                bg: rgb(11, 14, 20),
                bg_bytes: [11, 14, 20],
                card: rgb(20, 25, 35),
                card_hover: rgb(29, 37, 52),
                border: rgb(35, 43, 58),
                text: rgb(241, 245, 249),
                muted: rgb(139, 152, 174),
                accent: rgb(59, 130, 246),
                accent_hover: rgb(37, 99, 235),
                green: rgb(34, 197, 94),
                green_dim: rgb(18, 42, 31),
                red: rgb(248, 113, 113),
                red_dim: rgb(49, 23, 27),
                amber: rgb(251, 191, 36),
                amber_dim: rgb(48, 37, 17),
                switch_off: rgb(45, 55, 72),
            }
        } else {
            Palette {
                bg: rgb(248, 250, 252),
                bg_bytes: [248, 250, 252],
                card: rgb(255, 255, 255),
                card_hover: rgb(241, 245, 249),
                border: rgb(203, 213, 225),
                text: rgb(15, 23, 42),
                muted: rgb(71, 85, 105),
                accent: rgb(37, 99, 235),
                accent_hover: rgb(29, 78, 216),
                green: rgb(22, 163, 74),
                green_dim: rgb(220, 252, 231),
                red: rgb(220, 38, 38),
                red_dim: rgb(254, 226, 226),
                amber: rgb(180, 83, 9),
                amber_dim: rgb(254, 243, 199),
                switch_off: rgb(203, 213, 225),
            }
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
        logo_cache: Option<(usize, bool, bool, Vec<u8>)>, // (px, active, dark, bgra)
    }

    static STATE: Mutex<FlyoutState> = Mutex::new(FlyoutState {
        hwnd: 0,
        owner_hwnd: 0,
        snap: FlyoutSnapshot {
            service_connected: false,
            running: false,
            busy: false,
            active_connections: 0,
            avg_latency_ms: 0,
            smart_mode: true,
            crisis_mode: false,
            hotspot_on: false,
            flushed_feedback: false,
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
        row_mode: RECT,
        row_crisis: RECT,
        row_hotspot: RECT,
        footer_flush: RECT,
        footer_open: RECT,
    }

    fn layout(dpi: i32) -> Layout {
        let w = sc(LOGICAL_W, dpi);
        let pad = sc(16, dpi);
        let inner_r = w - pad;
        let btn_top = sc(126, dpi);
        let btn_h = sc(38, dpi);
        let row1_top = btn_top + btn_h + sc(14, dpi);
        let row_h = sc(34, dpi);
        let row_gap = sc(4, dpi);
        let footer_top = row1_top + row_h * 3 + row_gap * 2 + sc(14, dpi);
        let footer_h = sc(32, dpi);
        let mid = w / 2;
        Layout {
            primary_btn: RECT {
                left: pad,
                top: btn_top,
                right: inner_r,
                bottom: btn_top + btn_h,
            },
            row_mode: RECT {
                left: pad,
                top: row1_top,
                right: inner_r,
                bottom: row1_top + row_h,
            },
            row_crisis: RECT {
                left: pad,
                top: row1_top + row_h + row_gap,
                right: inner_r,
                bottom: row1_top + row_h * 2 + row_gap,
            },
            row_hotspot: RECT {
                left: pad,
                top: row1_top + (row_h + row_gap) * 2,
                right: inner_r,
                bottom: row1_top + row_h * 3 + row_gap * 2,
            },
            footer_flush: RECT {
                left: pad,
                top: footer_top,
                right: mid - sc(4, dpi),
                bottom: footer_top + footer_h,
            },
            footer_open: RECT {
                left: mid + sc(4, dpi),
                top: footer_top,
                right: inner_r,
                bottom: footer_top + footer_h,
            },
        }
    }

    fn hit_test(px: i32, py: i32, dpi: i32) -> Option<FlyoutAction> {
        let l = layout(dpi);
        if hit_rect(px, py, l.primary_btn) {
            Some(FlyoutAction::ToggleProtection)
        } else if hit_rect(px, py, l.row_mode) {
            Some(FlyoutAction::ToggleMode)
        } else if hit_rect(px, py, l.row_crisis) {
            Some(FlyoutAction::ToggleCrisis)
        } else if hit_rect(px, py, l.row_hotspot) {
            Some(FlyoutAction::ToggleHotspot)
        } else if hit_rect(px, py, l.footer_flush) {
            Some(FlyoutAction::FlushDns)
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

    unsafe fn draw_toggle_pill(
        hdc: HDC,
        right: i32,
        cy: i32,
        dpi: i32,
        on: bool,
        pal: &Palette,
    ) {
        let tw = sc(32, dpi);
        let th = sc(18, dpi);
        let rc = RECT {
            left: right - tw,
            top: cy - th / 2,
            right,
            bottom: cy + th / 2,
        };
        let track = if on { pal.green } else { pal.switch_off };
        fill_round_rect(hdc, rc, th, track, None);
        let knob_d = th - sc(4, dpi);
        let kx = if on {
            rc.right - sc(2, dpi) - knob_d
        } else {
            rc.left + sc(2, dpi)
        };
        let ky = rc.top + sc(2, dpi);
        let old_p = SelectObject(
            hdc,
            windows::Win32::Graphics::Gdi::GetStockObject(NULL_PEN),
        );
        let kb = CreateSolidBrush(rgb(255, 255, 255));
        let old_b = SelectObject(hdc, kb);
        let _ = Ellipse(hdc, kx, ky, kx + knob_d, ky + knob_d);
        SelectObject(hdc, old_b);
        SelectObject(hdc, old_p);
        let _ = DeleteObject(kb);
    }

    unsafe fn paint_flyout(hwnd: HWND) {
        let (snap, hover, dpi, logo_bgra) = {
            let mut st = STATE.lock().unwrap_or_else(|e| e.into_inner());
            let dark = !crate::win_prefers_light_theme();
            let logo_px = sc(28, st.dpi).clamp(20, 64) as usize;
            let active = st.snap.running;
            let need_rebuild = match &st.logo_cache {
                Some((sz, act, d, _)) => *sz != logo_px || *act != active || *d != dark,
                None => true,
            };
            if need_rebuild {
                let pal = palette(dark);
                let bgra = blended_elek_bgra(logo_px, active, pal.bg_bytes);
                st.logo_cache = Some((logo_px, active, dark, bgra));
            }
            let bgra = st
                .logo_cache
                .as_ref()
                .map(|(_, _, _, b)| b.clone())
                .unwrap_or_default();
            (st.snap, st.hover, st.dpi, bgra)
        };
        let dark = !crate::win_prefers_light_theme();
        let pal = palette(dark);
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut rc = RECT::default();
        let _ = GetClientRect(hwnd, &mut rc);
        let w = (rc.right - rc.left).max(1);
        let h = (rc.bottom - rc.top).max(1);

        let mem_dc = CreateCompatibleDC(hdc);
        let bmp = CreateCompatibleBitmap(hdc, w, h);
        let old_bmp = SelectObject(mem_dc, bmp);

        // Background + subtle 1px border
        let bg_brush = CreateSolidBrush(pal.bg);
        let _ = FillRect(mem_dc, &rc, bg_brush);
        let _ = DeleteObject(bg_brush);

        let border_pen = CreatePen(PS_SOLID, 1, pal.border);
        let null_brush = windows::Win32::Graphics::Gdi::GetStockObject(
            windows::Win32::Graphics::Gdi::NULL_BRUSH,
        );
        let op = SelectObject(mem_dc, border_pen);
        let ob = SelectObject(mem_dc, null_brush);
        let _ = RoundRect(mem_dc, 0, 0, w, h, sc(12, dpi), sc(12, dpi));
        SelectObject(mem_dc, ob);
        SelectObject(mem_dc, op);
        let _ = DeleteObject(border_pen);

        let pad = sc(16, dpi);
        let logo_px = sc(28, dpi).clamp(20, 64);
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

        // Title + status pill
        draw_text_line(
            mem_dc,
            "Sieve",
            RECT {
                left: pad + logo_px + sc(10, dpi),
                top: logo_y,
                right: w - sc(110, dpi),
                bottom: logo_y + logo_px,
            },
            pal.text,
            (DT_LEFT | DT_VCENTER | DT_SINGLELINE).0,
            sc(15, dpi),
            FW_BOLD.0 as i32,
        );

        let (pill_txt, pill_fg, pill_bg) = if !snap.service_connected {
            ("Bağlı değil", pal.amber, pal.amber_dim)
        } else if snap.running {
            ("● Aktif", pal.green, pal.green_dim)
        } else {
            ("Durduruldu", pal.muted, pal.card)
        };
        let pill_rc = RECT {
            left: w - pad - sc(92, dpi),
            top: logo_y + sc(3, dpi),
            right: w - pad,
            bottom: logo_y + logo_px - sc(3, dpi),
        };
        fill_round_rect(mem_dc, pill_rc, sc(20, dpi), pill_bg, Some(pal.border));
        draw_text_line(
            mem_dc,
            pill_txt,
            pill_rc,
            pill_fg,
            (DT_CENTER | DT_VCENTER | DT_SINGLELINE).0,
            sc(11, dpi),
            FW_SEMIBOLD.0 as i32,
        );

        // Two mini metric cards
        let m_top = sc(56, dpi);
        let m_h = sc(56, dpi);
        let gap = sc(10, dpi);
        let card_w = (w - pad * 2 - gap) / 2;
        let m1 = RECT {
            left: pad,
            top: m_top,
            right: pad + card_w,
            bottom: m_top + m_h,
        };
        let m2 = RECT {
            left: pad + card_w + gap,
            top: m_top,
            right: w - pad,
            bottom: m_top + m_h,
        };
        for (rc_m, label, val) in [
            (
                m1,
                "AKTİF BAĞLANTI",
                if snap.running {
                    snap.active_connections.to_string()
                } else {
                    "0".to_string()
                },
            ),
            (
                m2,
                "ORT. GECİKME",
                if snap.avg_latency_ms > 0 {
                    format!("{} ms", snap.avg_latency_ms)
                } else {
                    "—".to_string()
                },
            ),
        ] {
            fill_round_rect(mem_dc, rc_m, sc(10, dpi), pal.card, Some(pal.border));
            draw_text_line(
                mem_dc,
                label,
                RECT {
                    left: rc_m.left + sc(10, dpi),
                    top: rc_m.top + sc(8, dpi),
                    right: rc_m.right - sc(8, dpi),
                    bottom: rc_m.top + sc(24, dpi),
                },
                pal.muted,
                (DT_LEFT | DT_VCENTER | DT_SINGLELINE).0,
                sc(10, dpi),
                FW_SEMIBOLD.0 as i32,
            );
            draw_text_line(
                mem_dc,
                &val,
                RECT {
                    left: rc_m.left + sc(10, dpi),
                    top: rc_m.top + sc(24, dpi),
                    right: rc_m.right - sc(8, dpi),
                    bottom: rc_m.bottom - sc(6, dpi),
                },
                pal.text,
                (DT_LEFT | DT_VCENTER | DT_SINGLELINE).0,
                sc(16, dpi),
                FW_BOLD.0 as i32,
            );
        }

        // Primary toggle button
        let lay = layout(dpi);
        let btn_hovered = hover == Some(FlyoutAction::ToggleProtection);
        let (btn_bg, btn_fg, btn_border, btn_text) = if snap.busy {
            (pal.card, pal.muted, pal.border, "İşleniyor…")
        } else if snap.running {
            (
                if btn_hovered { rgb(66, 28, 33) } else { pal.red_dim },
                pal.red,
                pal.red,
                "Korumayı Durdur",
            )
        } else {
            (
                if btn_hovered { pal.accent_hover } else { pal.accent },
                rgb(255, 255, 255),
                pal.accent,
                "Korumayı Başlat",
            )
        };
        let btn_fill = if !dark && snap.running && btn_hovered {
            rgb(254, 202, 202)
        } else {
            btn_bg
        };
        fill_round_rect(
            mem_dc,
            lay.primary_btn,
            sc(10, dpi),
            btn_fill,
            Some(btn_border),
        );
        draw_text_line(
            mem_dc,
            btn_text,
            lay.primary_btn,
            btn_fg,
            (DT_CENTER | DT_VCENTER | DT_SINGLELINE).0,
            sc(13, dpi),
            FW_BOLD.0 as i32,
        );

        // Quick toggle rows
        let rows = [
            (
                lay.row_mode,
                FlyoutAction::ToggleMode,
                "Çalışma Modu",
                if snap.smart_mode { "Akıllı Oto" } else { "Seçili" },
                snap.smart_mode,
            ),
            (
                lay.row_crisis,
                FlyoutAction::ToggleCrisis,
                "Sosyal Medya Kriz",
                if snap.crisis_mode { "Açık" } else { "Kapalı" },
                snap.crisis_mode,
            ),
            (
                lay.row_hotspot,
                FlyoutAction::ToggleHotspot,
                "Hotspot Paylaşımı",
                if snap.hotspot_on { "Açık" } else { "Kapalı" },
                snap.hotspot_on,
            ),
        ];
        for (rc_r, act, label, sub, is_on) in rows {
            let bg = if hover == Some(act) { pal.card_hover } else { pal.card };
            fill_round_rect(mem_dc, rc_r, sc(8, dpi), bg, Some(pal.border));
            draw_text_line(
                mem_dc,
                label,
                RECT {
                    left: rc_r.left + sc(11, dpi),
                    top: rc_r.top,
                    right: rc_r.right - sc(98, dpi),
                    bottom: rc_r.bottom,
                },
                pal.text,
                (DT_LEFT | DT_VCENTER | DT_SINGLELINE).0,
                sc(12, dpi),
                FW_NORMAL.0 as i32,
            );
            if act == FlyoutAction::ToggleMode {
                draw_text_line(
                    mem_dc,
                    sub,
                    RECT {
                        left: rc_r.right - sc(102, dpi),
                        top: rc_r.top,
                        right: rc_r.right - sc(10, dpi),
                        bottom: rc_r.bottom,
                    },
                    if is_on { pal.accent } else { pal.muted },
                    (DT_RIGHT | DT_VCENTER | DT_SINGLELINE).0,
                    sc(11, dpi),
                    FW_SEMIBOLD.0 as i32,
                );
            } else {
                draw_toggle_pill(
                    mem_dc,
                    rc_r.right - sc(10, dpi),
                    (rc_r.top + rc_r.bottom) / 2,
                    dpi,
                    is_on,
                    &pal,
                );
            }
        }

        // Divider above footer
        let div_y = lay.footer_flush.top - sc(8, dpi);
        let div_rc = RECT {
            left: pad,
            top: div_y,
            right: w - pad,
            bottom: div_y + 1,
        };
        let db = CreateSolidBrush(pal.border);
        let _ = FillRect(mem_dc, &div_rc, db);
        let _ = DeleteObject(db);

        // Footer buttons
        let flush_bg = if hover == Some(FlyoutAction::FlushDns) {
            pal.card_hover
        } else {
            pal.card
        };
        fill_round_rect(
            mem_dc,
            lay.footer_flush,
            sc(8, dpi),
            flush_bg,
            Some(pal.border),
        );
        draw_text_line(
            mem_dc,
            if snap.flushed_feedback {
                "Temizlendi ✓"
            } else {
                "DNS Temizle"
            },
            lay.footer_flush,
            if snap.flushed_feedback {
                pal.green
            } else {
                pal.text
            },
            (DT_CENTER | DT_VCENTER | DT_SINGLELINE).0,
            sc(11, dpi),
            FW_SEMIBOLD.0 as i32,
        );

        let open_bg = if hover == Some(FlyoutAction::OpenDashboard) {
            pal.card_hover
        } else {
            pal.card
        };
        fill_round_rect(
            mem_dc,
            lay.footer_open,
            sc(8, dpi),
            open_bg,
            Some(pal.border),
        );
        draw_text_line(
            mem_dc,
            "Tam Paneli Aç →",
            lay.footer_open,
            pal.accent,
            (DT_CENTER | DT_VCENTER | DT_SINGLELINE).0,
            sc(11, dpi),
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
                    if matches!(act, FlyoutAction::OpenDashboard) {
                        hide_flyout();
                    }
                    if owner != 0 {
                        let code = match act {
                            FlyoutAction::ToggleProtection => 1,
                            FlyoutAction::ToggleMode => 2,
                            FlyoutAction::ToggleCrisis => 3,
                            FlyoutAction::ToggleHotspot => 4,
                            FlyoutAction::FlushDns => 5,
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
                if wparam.0 == TIMER_CLEAR_FLUSH {
                    let _ = windows::Win32::UI::WindowsAndMessaging::KillTimer(
                        hwnd,
                        TIMER_CLEAR_FLUSH,
                    );
                    {
                        let mut st = STATE.lock().unwrap_or_else(|e| e.into_inner());
                        st.snap.flushed_feedback = false;
                    }
                    let _ = InvalidateRect(hwnd, None, false);
                } else if wparam.0 == TIMER_POLL {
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
            let prev_flush = st.snap.flushed_feedback;
            st.snap = snap;
            if prev_flush && !snap.flushed_feedback {
                st.snap.flushed_feedback = true;
            }
            st.hwnd
        };
        if hwnd_raw != 0 && is_visible() {
            unsafe {
                let _ = InvalidateRect(HWND(hwnd_raw as *mut _), None, false);
            }
        }
    }

    pub fn show_flushed_feedback() {
        let hwnd_raw = {
            let mut st = STATE.lock().unwrap_or_else(|e| e.into_inner());
            st.snap.flushed_feedback = true;
            st.hwnd
        };
        if hwnd_raw != 0 {
            unsafe {
                let hwnd = HWND(hwnd_raw as *mut _);
                let _ = windows::Win32::UI::WindowsAndMessaging::SetTimer(
                    hwnd,
                    TIMER_CLEAR_FLUSH,
                    1800,
                    None,
                );
                if is_visible() {
                    let _ = InvalidateRect(hwnd, None, false);
                }
            }
        }
    }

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
    destroy, hide_flyout, show_flushed_feedback, toggle_flyout, update_snapshot,
    WM_FLYOUT_ACTION, WM_FLYOUT_REFRESH,
};

#[cfg(test)]
mod tests {
    use super::clamp_flyout_origin;

    #[test]
    fn flyout_origin_clamps_inside_work_area() {
        // Bottom-right taskbar click
        let (x, y) = clamp_flyout_origin(1900, 1050, 312, 330, 0, 0, 1920, 1032, 10);
        assert!(x >= 10 && x + 312 <= 1910);
        assert!(y >= 10 && y + 330 <= 1022);

        // Top-left taskbar click
        let (x, y) = clamp_flyout_origin(5, 10, 312, 330, 0, 48, 1920, 1080, 10);
        assert_eq!(x, 10);
        assert_eq!(y, 58);

        // Multi-monitor negative coordinates
        let (x, y) = clamp_flyout_origin(-100, 1060, 312, 330, -1920, 0, 0, 1032, 10);
        assert!(x >= -1910 && x + 312 <= -10);
        assert!(y >= 10 && y + 330 <= 1022);
    }
}
