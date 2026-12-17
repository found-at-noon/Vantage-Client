//! `Win32` layered-window overlay used when the game presents through Vulkan
//! (`VulkanMod` / Polydium). The overlay is click-through, never takes focus,
//! follows the game's client area, and draws the same token rects as the
//! OpenGL HUD using a small premultiplied-alpha device bitmap.

#![allow(
    clippy::borrow_as_ptr,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    clippy::too_many_lines
)]

use crate::render::{HudFrame, HudLayout};

pub struct OverlayRenderer {
    #[cfg(windows)]
    inner: win::Overlay,
}

impl OverlayRenderer {
    pub fn new() -> Option<Self> {
        #[cfg(windows)]
        {
            win::Overlay::new().map(|inner| Self { inner })
        }
        #[cfg(not(windows))]
        {
            None
        }
    }

    pub fn draw(&mut self, layout: &HudLayout, frame: HudFrame) {
        #[cfg(windows)]
        self.inner.draw(layout, frame);
        #[cfg(not(windows))]
        let _ = (layout, frame);
    }

    pub fn hide(&mut self) {
        #[cfg(windows)]
        self.inner.hide();
    }
}

pub fn right_shift_down() -> bool {
    #[cfg(windows)]
    {
        win::right_shift_down()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Posts `WM_CLOSE` to the game window so automated benchmark exits go
/// through GLFW/Minecraft's normal shutdown and release the GL context cleanly.
pub fn request_game_close() -> bool {
    #[cfg(windows)]
    {
        win::request_game_close()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Polls WASD, Space, Shift, LMB and RMB for Vulkan present hooks, which have
/// no portable LWJGL input API to interrogate.
pub fn poll_input_mask() -> u8 {
    #[cfg(windows)]
    {
        win::poll_input_mask()
    }
    #[cfg(not(windows))]
    {
        0
    }
}

#[cfg(windows)]
mod win {
    use std::ffi::c_void;
    use std::ptr;
    use std::sync::atomic::{AtomicBool, Ordering};

    use crate::render::{HudFrame, HudLayout, build_rects};

    static LOG_FOUND: AtomicBool = AtomicBool::new(false);
    static LOG_HIDDEN: AtomicBool = AtomicBool::new(false);
    static LOG_UPDATED: AtomicBool = AtomicBool::new(false);
    static LOG_PIXELS: AtomicBool = AtomicBool::new(false);

    fn debug_log(flag: &AtomicBool, message: &str) {
        if std::env::var_os("VANTAGE_HUD_DEBUG").is_some() && !flag.swap(true, Ordering::Relaxed) {
            eprintln!("[Vantage HUD] {message}");
        }
    }

    const WS_POPUP: u32 = 0x8000_0000;
    const WS_EX_LAYERED: u32 = 0x0008_0000;
    const WS_EX_TRANSPARENT: u32 = 0x0000_0020;
    const WS_EX_TOPMOST: u32 = 0x0000_0008;
    const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
    const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
    const SW_HIDE: i32 = 0;
    const SW_SHOWNOACTIVATE: i32 = 4;
    const ULW_ALPHA: u32 = 0x02;
    const AC_SRC_OVER: u8 = 0;
    const AC_SRC_ALPHA: u8 = 1;
    const DIB_RGB_COLORS: u32 = 0;
    const VK_RSHIFT: i32 = 0xA1;

    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    struct Size {
        cx: i32,
        cy: i32,
    }

    #[repr(C)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[repr(C)]
    struct BlendFunction {
        blend_op: u8,
        blend_flags: u8,
        source_constant_alpha: u8,
        alpha_format: u8,
    }

    #[repr(C)]
    struct BitmapInfoHeader {
        size: u32,
        width: i32,
        height: i32,
        planes: u16,
        bit_count: u16,
        compression: u32,
        size_image: u32,
        x_pels_per_meter: i32,
        y_pels_per_meter: i32,
        clr_used: u32,
        clr_important: u32,
    }

    #[repr(C)]
    struct BitmapInfo {
        header: BitmapInfoHeader,
        colors: [u32; 1],
    }

    type WndProc = unsafe extern "system" fn(*mut c_void, u32, usize, isize) -> isize;

    #[repr(C)]
    struct WndClassExW {
        cb_size: u32,
        style: u32,
        lpfn_wnd_proc: Option<WndProc>,
        cb_cls_extra: i32,
        cb_wnd_extra: i32,
        h_instance: *mut c_void,
        h_icon: *mut c_void,
        h_cursor: *mut c_void,
        hbr_background: *mut c_void,
        lpsz_menu_name: *const u16,
        lpsz_class_name: *const u16,
        h_icon_sm: *mut c_void,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetAsyncKeyState(vkey: i32) -> i16;
        fn GetForegroundWindow() -> *mut c_void;
        fn EnumWindows(
            callback: Option<unsafe extern "system" fn(*mut c_void, isize) -> i32>,
            lparam: isize,
        ) -> i32;
        fn GetWindowThreadProcessId(hwnd: *mut c_void, pid: *mut u32) -> u32;
        fn GetClassNameW(hwnd: *mut c_void, class: *mut u16, max_count: i32) -> i32;
        fn PostMessageW(hwnd: *mut c_void, msg: u32, wparam: usize, lparam: isize) -> i32;
        fn IsWindow(hwnd: *mut c_void) -> i32;
        fn IsWindowVisible(hwnd: *mut c_void) -> i32;
        fn IsIconic(hwnd: *mut c_void) -> i32;
        fn GetClientRect(hwnd: *mut c_void, rect: *mut Rect) -> i32;
        fn ClientToScreen(hwnd: *mut c_void, point: *mut Point) -> i32;
        fn RegisterClassExW(class: *const WndClassExW) -> u16;
        fn CreateWindowExW(
            ex_style: u32,
            class_name: *const u16,
            window_name: *const u16,
            style: u32,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
            parent: *mut c_void,
            menu: *mut c_void,
            instance: *mut c_void,
            param: *mut c_void,
        ) -> *mut c_void;
        fn ShowWindow(hwnd: *mut c_void, command: i32) -> i32;
        fn UpdateLayeredWindow(
            hwnd: *mut c_void,
            dst_dc: *mut c_void,
            dst_point: *const Point,
            size: *const Size,
            src_dc: *mut c_void,
            src_point: *const Point,
            key: u32,
            blend: *const BlendFunction,
            flags: u32,
        ) -> i32;
        fn DestroyWindow(hwnd: *mut c_void) -> i32;
        fn SetWindowPos(
            hwnd: *mut c_void,
            insert_after: *mut c_void,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            flags: u32,
        ) -> i32;
        fn DefWindowProcW(hwnd: *mut c_void, msg: u32, wparam: usize, lparam: isize) -> isize;
        fn GetDC(hwnd: *mut c_void) -> *mut c_void;
        fn ReleaseDC(hwnd: *mut c_void, dc: *mut c_void) -> i32;
    }

    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn CreateCompatibleDC(dc: *mut c_void) -> *mut c_void;
        fn DeleteDC(dc: *mut c_void) -> i32;
        fn CreateDIBSection(
            dc: *mut c_void,
            info: *const BitmapInfo,
            usage: u32,
            bits: *mut *mut c_void,
            section: *mut c_void,
            offset: u32,
        ) -> *mut c_void;
        fn SelectObject(dc: *mut c_void, object: *mut c_void) -> *mut c_void;
        fn DeleteObject(object: *mut c_void) -> i32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleW(name: *const u16) -> *mut c_void;
        fn GetCurrentProcessId() -> u32;
    }

    unsafe extern "system" fn def_window_proc(
        hwnd: *mut c_void,
        msg: u32,
        wparam: usize,
        lparam: isize,
    ) -> isize {
        // SAFETY: forwarding an unhandled message to the system default proc.
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn right_shift_down() -> bool {
        // SAFETY: querying key state has no pointer arguments.
        let state = unsafe { GetAsyncKeyState(VK_RSHIFT) };
        (state as u16 & 0x8000) != 0
    }

    const WM_CLOSE: u32 = 0x0010;

    struct CloseTarget {
        pid: u32,
        best: *mut c_void,
        best_area: i64,
    }

    unsafe extern "system" fn close_target_proc(hwnd: *mut c_void, lparam: isize) -> i32 {
        // SAFETY: lparam is the &mut CloseTarget passed to EnumWindows below.
        let target = unsafe { &mut *(lparam as *mut CloseTarget) };
        let mut pid = 0u32;
        // SAFETY: pid is a valid out pointer; hwnd is supplied by EnumWindows.
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        if pid != target.pid {
            return 1;
        }
        let mut class = [0u16; 64];
        // SAFETY: class buffer is valid for the supplied length.
        let len = unsafe { GetClassNameW(hwnd, class.as_mut_ptr(), 64) };
        if len <= 0 {
            return 1;
        }
        let class_name = String::from_utf16_lossy(&class[..len as usize]);
        if class_name == "VantageHudOverlay" {
            return 1;
        }
        // SAFETY: all calls take the enumerated window handle and output structs.
        unsafe {
            if IsWindowVisible(hwnd) != 0 {
                let mut rect = Rect {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                if GetClientRect(hwnd, &mut rect) != 0 {
                    let area =
                        i64::from(rect.right - rect.left) * i64::from(rect.bottom - rect.top);
                    if area > target.best_area {
                        target.best = hwnd;
                        target.best_area = area;
                    }
                }
            }
        }
        1
    }

    pub fn request_game_close() -> bool {
        let mut target = CloseTarget {
            // SAFETY: querying current process id has no arguments.
            pid: unsafe { GetCurrentProcessId() },
            best: ptr::null_mut(),
            best_area: 0,
        };
        let target_ptr = std::ptr::from_mut(&mut target).cast::<c_void>() as isize;
        // SAFETY: callback receives a pointer to target for the synchronous call.
        unsafe {
            EnumWindows(Some(close_target_proc), target_ptr);
        }
        if target.best.is_null() {
            return false;
        }
        // SAFETY: target.best is a visible window owned by this process.
        let posted = unsafe { PostMessageW(target.best, WM_CLOSE, 0, 0) } != 0;
        if std::env::var_os("VANTAGE_HUD_DEBUG").is_some() {
            eprintln!("[Vantage HUD] request game close posted={posted}");
        }
        posted
    }

    pub fn poll_input_mask() -> u8 {
        const KEYS: [(u8, i32); 8] = [
            (0, 0x57), // W
            (1, 0x41), // A
            (2, 0x53), // S
            (3, 0x44), // D
            (4, 0x20), // Space
            (5, 0xA0), // Left Shift
            (6, 0x01), // Left mouse button
            (7, 0x02), // Right mouse button
        ];
        let mut mask = 0_u8;
        for (bit, vk) in KEYS {
            // SAFETY: querying key state has no pointer arguments.
            let state = unsafe { GetAsyncKeyState(vk) };
            if (state as u16 & 0x8000) != 0 {
                mask |= 1_u8 << bit;
            }
        }
        mask
    }

    struct FindWindow {
        pid: u32,
        skip: *mut c_void,
        best: *mut c_void,
        best_area: i64,
    }

    unsafe extern "system" fn find_window_proc(hwnd: *mut c_void, lparam: isize) -> i32 {
        // SAFETY: lparam is the &mut FindWindow passed to EnumWindows below.
        let finder = unsafe { &mut *(lparam as *mut FindWindow) };
        let mut pid = 0u32;
        // SAFETY: pid is a valid out pointer; hwnd is supplied by EnumWindows.
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        // SAFETY: all calls take the enumerated window handle and output structs.
        unsafe {
            if pid == finder.pid
                && hwnd != finder.skip
                && IsWindowVisible(hwnd) != 0
                && IsIconic(hwnd) == 0
            {
                let mut rect = Rect {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                if GetClientRect(hwnd, &mut rect) != 0 {
                    let width = i64::from(rect.right - rect.left);
                    let height = i64::from(rect.bottom - rect.top);
                    let area = width * height;
                    if area > finder.best_area {
                        finder.best = hwnd;
                        finder.best_area = area;
                    }
                }
            }
        }
        1
    }

    pub struct Overlay {
        hwnd: *mut c_void,
        game_hwnd: *mut c_void,
        _class_name: Vec<u16>,
        mem_dc: *mut c_void,
        dib: *mut c_void,
        old_bitmap: *mut c_void,
        bits: *mut u8,
        bitmap_width: i32,
        bitmap_height: i32,
        shown: bool,
        last_frame: Option<HudFrame>,
        last_layout: Option<HudLayout>,
        last_geometry: Option<(i32, i32, i32, i32)>,
    }

    impl Overlay {
        pub fn new() -> Option<Self> {
            let class_name = wide("VantageHudOverlay");
            // SAFETY: GetModuleHandleW(null) returns the current executable module.
            let instance = unsafe { GetModuleHandleW(ptr::null()) };
            let class = WndClassExW {
                cb_size: u32::try_from(std::mem::size_of::<WndClassExW>()).unwrap_or(0),
                style: 0,
                lpfn_wnd_proc: Some(def_window_proc),
                cb_cls_extra: 0,
                cb_wnd_extra: 0,
                h_instance: instance,
                h_icon: ptr::null_mut(),
                h_cursor: ptr::null_mut(),
                hbr_background: ptr::null_mut(),
                lpsz_menu_name: ptr::null(),
                lpsz_class_name: class_name.as_ptr(),
                h_icon_sm: ptr::null_mut(),
            };
            // SAFETY: class points to a fully initialized WNDCLASSEXW for this call.
            unsafe { RegisterClassExW(&class) };
            let title = wide("Vantage HUD");
            // SAFETY: class name/title are NUL-terminated UTF-16 strings; the
            // window starts hidden and never activates.
            let hwnd = unsafe {
                CreateWindowExW(
                    WS_EX_LAYERED
                        | WS_EX_TRANSPARENT
                        | WS_EX_TOPMOST
                        | WS_EX_TOOLWINDOW
                        | WS_EX_NOACTIVATE,
                    class_name.as_ptr(),
                    title.as_ptr(),
                    WS_POPUP,
                    0,
                    0,
                    1,
                    1,
                    ptr::null_mut(),
                    ptr::null_mut(),
                    instance,
                    ptr::null_mut(),
                )
            };
            if hwnd.is_null() {
                return None;
            }
            Some(Self {
                hwnd,
                game_hwnd: ptr::null_mut(),
                _class_name: class_name,
                mem_dc: ptr::null_mut(),
                dib: ptr::null_mut(),
                old_bitmap: ptr::null_mut(),
                bits: ptr::null_mut(),
                bitmap_width: 0,
                bitmap_height: 0,
                shown: false,
                last_frame: None,
                last_layout: None,
                last_geometry: None,
            })
        }

        fn find_game_window(&mut self) -> *mut c_void {
            // SAFETY: IsWindow is safe for any handle; invalid handles return 0.
            if !self.game_hwnd.is_null() && unsafe { IsWindow(self.game_hwnd) } != 0 {
                return self.game_hwnd;
            }
            let mut finder = FindWindow {
                // SAFETY: querying current process id has no arguments.
                pid: unsafe { GetCurrentProcessId() },
                skip: self.hwnd,
                best: ptr::null_mut(),
                best_area: 0,
            };
            let finder_ptr = std::ptr::from_mut(&mut finder).cast::<c_void>() as isize;
            // SAFETY: callback receives a pointer to finder for the duration of
            // the synchronous EnumWindows call.
            unsafe {
                EnumWindows(Some(find_window_proc), finder_ptr);
            }
            self.game_hwnd = finder.best;
            self.game_hwnd
        }

        pub fn hide(&mut self) {
            if self.shown {
                // SAFETY: hwnd is our own overlay window.
                unsafe { ShowWindow(self.hwnd, SW_HIDE) };
                self.shown = false;
            }
            self.last_frame = None;
            self.last_layout = None;
        }

        fn destroy_bitmap(&mut self) {
            // SAFETY: each handle is either null or owned by this overlay; the
            // original bitmap is restored before deletion.
            unsafe {
                if !self.mem_dc.is_null() && !self.old_bitmap.is_null() {
                    SelectObject(self.mem_dc, self.old_bitmap);
                }
                if !self.dib.is_null() {
                    DeleteObject(self.dib);
                }
                if !self.mem_dc.is_null() {
                    DeleteDC(self.mem_dc);
                }
            }
            self.mem_dc = ptr::null_mut();
            self.dib = ptr::null_mut();
            self.old_bitmap = ptr::null_mut();
            self.bits = ptr::null_mut();
            self.bitmap_width = 0;
            self.bitmap_height = 0;
        }

        fn ensure_bitmap(&mut self, width: i32, height: i32) -> bool {
            if self.mem_dc.is_null() || self.bitmap_width != width || self.bitmap_height != height {
                self.destroy_bitmap();
                // SAFETY: screen DC acquisition / compatible DC creation.
                unsafe {
                    let screen_dc = GetDC(ptr::null_mut());
                    if screen_dc.is_null() {
                        return false;
                    }
                    let mem_dc = CreateCompatibleDC(screen_dc);
                    ReleaseDC(ptr::null_mut(), screen_dc);
                    if mem_dc.is_null() {
                        return false;
                    }
                    let info = BitmapInfo {
                        header: BitmapInfoHeader {
                            size: u32::try_from(std::mem::size_of::<BitmapInfoHeader>())
                                .unwrap_or(0),
                            width,
                            height: -height,
                            planes: 1,
                            bit_count: 32,
                            compression: 0,
                            size_image: u32::try_from(i64::from(width) * i64::from(height) * 4)
                                .unwrap_or(0),
                            x_pels_per_meter: 0,
                            y_pels_per_meter: 0,
                            clr_used: 0,
                            clr_important: 0,
                        },
                        colors: [0],
                    };
                    let mut bits: *mut c_void = ptr::null_mut();
                    let dib = CreateDIBSection(
                        mem_dc,
                        &info,
                        DIB_RGB_COLORS,
                        &mut bits,
                        ptr::null_mut(),
                        0,
                    );
                    if dib.is_null() || bits.is_null() {
                        if !dib.is_null() {
                            DeleteObject(dib);
                        }
                        DeleteDC(mem_dc);
                        return false;
                    }
                    let old_bitmap = SelectObject(mem_dc, dib);
                    self.mem_dc = mem_dc;
                    self.dib = dib;
                    self.old_bitmap = old_bitmap;
                    self.bits = bits.cast::<u8>();
                    self.bitmap_width = width;
                    self.bitmap_height = height;
                }
            }
            !self.bits.is_null()
        }

        pub fn draw(&mut self, layout: &HudLayout, frame: HudFrame) {
            let game = self.find_game_window();
            if game.is_null() {
                debug_log(&LOG_HIDDEN, "overlay: no game window found");
                self.hide();
                return;
            }
            debug_log(&LOG_FOUND, "overlay: game window found");
            // SAFETY: checking visibility/focus of valid window handles.
            unsafe {
                let foreground_ok = GetForegroundWindow() == game
                    || std::env::var_os("VANTAGE_HUD_OVERLAY_FORCE").is_some();
                if IsWindowVisible(game) == 0 || IsIconic(game) != 0 || !foreground_ok {
                    debug_log(
                        &LOG_HIDDEN,
                        &format!(
                            "overlay: hidden (visible={} iconic={} foreground={})",
                            IsWindowVisible(game),
                            IsIconic(game),
                            GetForegroundWindow() == game
                        ),
                    );
                    self.hide();
                    return;
                }
            }
            let mut rect = Rect {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            let mut origin = Point { x: 0, y: 0 };
            // SAFETY: rect/origin are valid out parameters; ClientToScreen maps
            // the client origin into screen coordinates.
            unsafe {
                if GetClientRect(game, &mut rect) == 0 || ClientToScreen(game, &mut origin) == 0 {
                    self.hide();
                    return;
                }
            }
            let client_width = rect.right - rect.left;
            let client_height = rect.bottom - rect.top;
            if client_width <= 0 || client_height <= 0 {
                self.hide();
                return;
            }
            let rects = build_rects(layout, frame, client_width as f32, client_height as f32);
            if rects.is_empty() {
                self.hide();
                return;
            }
            let mut min_x = f32::MAX;
            let mut min_y = f32::MAX;
            let mut max_x = f32::MIN;
            let mut max_y = f32::MIN;
            for item in &rects {
                min_x = min_x.min(item.x);
                min_y = min_y.min(item.y);
                max_x = max_x.max(item.x + item.w);
                max_y = max_y.max(item.y + item.h);
            }
            let left = min_x.floor() as i32;
            let top = min_y.floor() as i32;
            let width = ((max_x.ceil() as i32) - left).max(1);
            let height = ((max_y.ceil() as i32) - top).max(1);
            let geometry = (origin.x + left, origin.y + top, width, height);
            if self.shown
                && self.last_frame == Some(frame)
                && self.last_layout.as_ref() == Some(layout)
                && self.last_geometry == Some(geometry)
            {
                return;
            }
            if !self.ensure_bitmap(width, height) {
                return;
            }
            let byte_len = usize::try_from(i64::from(width) * i64::from(height) * 4).unwrap_or(0);
            // SAFETY: bits points to the DIB section allocated for width×height
            // BGRA pixels above.
            let buffer = unsafe { std::slice::from_raw_parts_mut(self.bits, byte_len) };
            buffer.fill(0);
            for item in &rects {
                let x0 = ((item.x.floor() as i32) - left).clamp(0, width);
                let y0 = ((item.y.floor() as i32) - top).clamp(0, height);
                let x1 = ((item.x + item.w).ceil() as i32)
                    .saturating_sub(left)
                    .clamp(0, width);
                let y1 = ((item.y + item.h).ceil() as i32)
                    .saturating_sub(top)
                    .clamp(0, height);
                if x0 >= x1 || y0 >= y1 {
                    continue;
                }
                let alpha = (item.color[3].clamp(0.0, 1.0) * 255.0).round() as u32;
                if alpha == 0 {
                    continue;
                }
                let red = (item.color[0].clamp(0.0, 1.0) * 255.0).round() as u32;
                let green = (item.color[1].clamp(0.0, 1.0) * 255.0).round() as u32;
                let blue = (item.color[2].clamp(0.0, 1.0) * 255.0).round() as u32;
                let src_r = (red * alpha + 127) / 255;
                let src_g = (green * alpha + 127) / 255;
                let src_b = (blue * alpha + 127) / 255;
                let inv = 255 - alpha;
                for y in y0..y1 {
                    for x in x0..x1 {
                        let index = (y * width + x) as usize * 4;
                        let dst_b = u32::from(buffer[index]);
                        let dst_g = u32::from(buffer[index + 1]);
                        let dst_r = u32::from(buffer[index + 2]);
                        let dst_a = u32::from(buffer[index + 3]);
                        let out_b = (src_b + (dst_b * inv + 127) / 255).min(255);
                        let out_g = (src_g + (dst_g * inv + 127) / 255).min(255);
                        let out_r = (src_r + (dst_r * inv + 127) / 255).min(255);
                        let out_a = (alpha + (dst_a * inv + 127) / 255).min(255);
                        buffer[index] = out_b as u8;
                        buffer[index + 1] = out_g as u8;
                        buffer[index + 2] = out_r as u8;
                        buffer[index + 3] = out_a as u8;
                    }
                }
            }
            let nonzero = buffer.chunks_exact(4).filter(|pixel| pixel[3] > 0).count();
            debug_log(
                &LOG_PIXELS,
                &format!("overlay: {nonzero} pixels with alpha"),
            );
            let blend = BlendFunction {
                blend_op: AC_SRC_OVER,
                blend_flags: 0,
                source_constant_alpha: 255,
                alpha_format: AC_SRC_ALPHA,
            };
            let dst = Point {
                x: geometry.0,
                y: geometry.1,
            };
            let size = Size {
                cx: geometry.2,
                cy: geometry.3,
            };
            let src = Point { x: 0, y: 0 };
            // SAFETY: UpdateLayeredWindow takes valid local structs and the
            // memory DC selected with our DIB section.
            let updated = unsafe {
                UpdateLayeredWindow(
                    self.hwnd,
                    ptr::null_mut(),
                    &dst,
                    &size,
                    self.mem_dc,
                    &src,
                    0,
                    &blend,
                    ULW_ALPHA,
                )
            };
            if updated == 0 {
                debug_log(&LOG_UPDATED, "overlay: UpdateLayeredWindow failed");
                return;
            }
            debug_log(
                &LOG_UPDATED,
                &format!(
                    "overlay: updated at ({}, {}) size {}x{}",
                    geometry.0, geometry.1, geometry.2, geometry.3
                ),
            );
            if !self.shown {
                // SAFETY: showing our own overlay without activating it.
                unsafe { ShowWindow(self.hwnd, SW_SHOWNOACTIVATE) };
                self.shown = true;
            }
            // Keep the overlay above fullscreen/maximized game windows without
            // ever taking focus.
            let topmost = usize::MAX as *mut c_void;
            let flags = 0x0001 | 0x0002 | 0x0010 | 0x0040; // NOSIZE|NOMOVE|NOACTIVATE|SHOWWINDOW
            // SAFETY: hwnd is our own overlay window; topmost is HWND_TOPMOST.
            unsafe { SetWindowPos(self.hwnd, topmost, 0, 0, 0, 0, flags) };
            self.last_frame = Some(frame);
            self.last_layout = Some(layout.clone());
            self.last_geometry = Some(geometry);
        }
    }

    // SAFETY: the overlay only holds Win32 handles and buffers used under the
    // global HUD mutex on the render thread.
    unsafe impl Send for Overlay {}

    impl Drop for Overlay {
        fn drop(&mut self) {
            self.destroy_bitmap();
            if !self.hwnd.is_null() {
                // SAFETY: destroying our own overlay window.
                unsafe { DestroyWindow(self.hwnd) };
            }
        }
    }
}
