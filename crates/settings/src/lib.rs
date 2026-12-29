mod history;
mod settings_dialog;
mod store;
mod theme_presets;
mod updater;

pub use history::HistoryStore;
pub use settings_dialog::open_settings_dialog;
pub use store::{ConfigStore, default_config_path};
pub use theme_presets::{apply_theme_preset, apply_ui_font_size};
pub use updater::{
    APP_VERSION, UpdateManifest, UpdateStatus, evaluate_manifest_json, is_newer_version,
};

/// Prevents Windows from sleeping or turning off the display while `enabled` is true.
pub fn apply_stay_awake(enabled: bool) {
    #[cfg(windows)]
    {
        const ES_CONTINUOUS: u32 = 0x8000_0000;
        const ES_SYSTEM_REQUIRED: u32 = 0x0000_0001;
        const ES_DISPLAY_REQUIRED: u32 = 0x0000_0002;

        unsafe extern "system" {
            fn SetThreadExecutionState(es_flags: u32) -> u32;
        }

        let flags = if enabled {
            ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED
        } else {
            ES_CONTINUOUS
        };
        unsafe {
            SetThreadExecutionState(flags);
        }
    }
    #[cfg(not(windows))]
    {
        let _ = enabled;
    }
}

/// Applies Windows 11 DWM Mica / Acrylic / Solid backdrop to the active window.
pub fn apply_window_backdrop(backdrop: cmdgui_shared::WindowBackdrop) {
    #[cfg(windows)]
    {
        use cmdgui_shared::WindowBackdrop;
        const DWMWA_SYSTEMBACKDROP_TYPE: u32 = 38;
        let val: u32 = match backdrop {
            WindowBackdrop::Solid => 1,
            WindowBackdrop::Mica => 2,
            WindowBackdrop::Acrylic => 3,
        };
        #[link(name = "dwmapi")]
        unsafe extern "system" {
            fn DwmSetWindowAttribute(
                hwnd: isize,
                dw_attribute: u32,
                pv_attribute: *const u32,
                cb_attribute: u32,
            ) -> i32;
        }
        unsafe extern "system" {
            fn GetActiveWindow() -> isize;
            fn GetForegroundWindow() -> isize;
        }
        unsafe {
            let mut hwnd = GetActiveWindow();
            if hwnd == 0 {
                hwnd = GetForegroundWindow();
            }
            if hwnd != 0 {
                DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_SYSTEMBACKDROP_TYPE,
                    &val as *const u32,
                    std::mem::size_of::<u32>() as u32,
                );
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = backdrop;
    }
}

/// Toggles Always-on-Top and registers the global `Ctrl+Alt+\`` Quake Mode hotkey on Windows.
pub fn apply_quake_mode(enabled: bool) {
    #[cfg(windows)]
    {
        use std::sync::Once;
        use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

        static QUAKE_ENABLED: AtomicBool = AtomicBool::new(false);
        static MAIN_HWND: AtomicIsize = AtomicIsize::new(0);
        static HOTKEY_INIT: Once = Once::new();

        const HWND_TOPMOST: isize = -1;
        const HWND_NOTOPMOST: isize = -2;
        const SWP_NOMOVE: u32 = 0x0002;
        const SWP_NOSIZE: u32 = 0x0001;
        const SWP_NOACTIVATE: u32 = 0x0010;
        const MOD_ALT: u32 = 0x0001;
        const MOD_CONTROL: u32 = 0x0002;
        const VK_OEM_3: u32 = 0xC0;
        const WM_HOTKEY: u32 = 0x0312;
        const SW_MINIMIZE: i32 = 6;
        const SW_RESTORE: i32 = 9;

        #[repr(C)]
        struct Msg {
            hwnd: isize,
            message: u32,
            w_param: usize,
            l_param: isize,
            time: u32,
            pt_x: i32,
            pt_y: i32,
        }

        unsafe extern "system" {
            fn GetActiveWindow() -> isize;
            fn GetForegroundWindow() -> isize;
            fn SetWindowPos(
                hwnd: isize,
                hwnd_insert_after: isize,
                x: i32,
                y: i32,
                cx: i32,
                cy: i32,
                u_flags: u32,
            ) -> i32;
            fn RegisterHotKey(hwnd: isize, id: i32, fs_modifiers: u32, vk: u32) -> i32;
            fn GetMessageW(lp_msg: *mut Msg, hwnd: isize, min: u32, max: u32) -> i32;
            fn IsIconic(hwnd: isize) -> i32;
            fn ShowWindowAsync(hwnd: isize, n_cmd_show: i32) -> i32;
            fn SetForegroundWindow(hwnd: isize) -> i32;
        }

        QUAKE_ENABLED.store(enabled, Ordering::Relaxed);
        unsafe {
            let mut hwnd = GetActiveWindow();
            if hwnd == 0 {
                hwnd = GetForegroundWindow();
            }
            if hwnd != 0 {
                MAIN_HWND.store(hwnd, Ordering::Relaxed);
                let insert_after = if enabled { HWND_TOPMOST } else { HWND_NOTOPMOST };
                SetWindowPos(
                    hwnd,
                    insert_after,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }

        HOTKEY_INIT.call_once(|| {
            std::thread::spawn(move || unsafe {
                if RegisterHotKey(0, 1, MOD_CONTROL | MOD_ALT, VK_OEM_3) == 0 {
                    return;
                }
                let mut msg = Msg {
                    hwnd: 0,
                    message: 0,
                    w_param: 0,
                    l_param: 0,
                    time: 0,
                    pt_x: 0,
                    pt_y: 0,
                };
                while GetMessageW(&mut msg, 0, 0, 0) > 0 {
                    if msg.message == WM_HOTKEY && QUAKE_ENABLED.load(Ordering::Relaxed) {
                        let hwnd = MAIN_HWND.load(Ordering::Relaxed);
                        if hwnd != 0 {
                            if IsIconic(hwnd) == 0 && GetForegroundWindow() == hwnd {
                                ShowWindowAsync(hwnd, SW_MINIMIZE);
                            } else {
                                ShowWindowAsync(hwnd, SW_RESTORE);
                                SetForegroundWindow(hwnd);
                            }
                        }
                    }
                }
            });
        });
    }
    #[cfg(not(windows))]
    {
        let _ = enabled;
    }
}
