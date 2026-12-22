//! What Windows draws behind the see-through search window.

use std::ffi::c_void;
use windows::core::GUID;
use windows::Win32::Foundation::{ERROR_SUCCESS, HANDLE, HWND};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMSBT_NONE, DWMSBT_TRANSIENTWINDOW, DWMWA_SYSTEMBACKDROP_TYPE,
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DWMWINDOWATTRIBUTE,
};
use windows::Win32::System::Power::{
    PowerSettingRegisterNotification, DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS, POWERBROADCAST_SETTING,
};
use windows::Win32::UI::WindowsAndMessaging::DEVICE_NOTIFY_CALLBACK;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glass {
    /// Not supported here (before Windows 11 22H2): the window must paint itself solid.
    None,
    /// Whatever is behind shows through sharply.
    Clear,
    /// Whatever is behind shows through blurred.
    Frosted,
}

impl Glass {
    pub fn name(self) -> &'static str {
        match self {
            Glass::None => "none",
            Glass::Clear => "clear",
            Glass::Frosted => "frosted",
        }
    }
}

/// Round the window's corners and set what is behind it. The compositor draws the blur, so Glint
/// needs no GPU process for it. While energy saver is on, Windows accepts a request for blur but
/// draws flat gray, so the window is left clear instead.
pub fn apply(hwnd: *mut c_void, energy_saver: bool) -> Glass {
    let hwnd = HWND(hwnd);
    let _ = set(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND.0);
    let (backdrop, glass) = if energy_saver {
        (DWMSBT_NONE, Glass::Clear)
    } else {
        (DWMSBT_TRANSIENTWINDOW, Glass::Frosted)
    };
    match set(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, backdrop.0) {
        Ok(()) => glass,
        Err(_) => Glass::None,
    }
}

fn set(hwnd: HWND, attribute: DWMWINDOWATTRIBUTE, value: i32) -> windows::core::Result<()> {
    // SAFETY: the pointer and size describe one live i32, which is what these attributes take.
    // An invalid window handle only returns an error.
    unsafe { DwmSetWindowAttribute(hwnd, attribute, (&raw const value).cast(), 4) }
}

/// `GUID_ENERGY_SAVER_STATUS`, new in Windows 11 24H2. The older battery saver flag, which
/// `GetSystemPowerStatus` also reports, can stay off while energy saver is on.
const ENERGY_SAVER_STATUS: GUID = GUID::from_u128(0x550e8400_e29b_41d4_a716_446655440000);

type OnChange = Box<dyn Fn(bool) + Send + Sync>;

/// Call `on_change` with whether energy saver is on: once soon after this call, then on every
/// change, from a Windows thread. Lasts as long as the process. Returns false if Windows cannot
/// report it, in which case `on_change` is never called.
pub fn watch_energy_saver(on_change: impl Fn(bool) + Send + Sync + 'static) -> bool {
    // Leaked on purpose: Windows keeps using both until the process ends.
    let on_change: OnChange = Box::new(on_change);
    let context: &'static OnChange = Box::leak(Box::new(on_change));
    let recipient = Box::leak(Box::new(DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS {
        Callback: Some(energy_saver_changed),
        Context: (context as *const OnChange).cast_mut().cast(),
    }));
    let mut registration = std::ptr::null_mut();
    // SAFETY: the recipient and its context are never freed, and the callback matches the
    // signature DEVICE_NOTIFY_CALLBACK requires.
    let result = unsafe {
        PowerSettingRegisterNotification(
            &ENERGY_SAVER_STATUS,
            DEVICE_NOTIFY_CALLBACK,
            HANDLE((recipient as *mut DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS).cast()),
            &mut registration,
        )
    };
    result == ERROR_SUCCESS
}

unsafe extern "system" fn energy_saver_changed(
    context: *const c_void,
    _event: u32,
    setting: *const c_void,
) -> u32 {
    if !setting.is_null() {
        // SAFETY: Windows passes a POWERBROADCAST_SETTING, valid for this call, and the context
        // registered above. The status is 0 when off, so its low byte is enough.
        let (on_change, status) = unsafe {
            let setting = &*setting.cast::<POWERBROADCAST_SETTING>();
            (&*context.cast::<OnChange>(), setting.Data[0])
        };
        on_change(status != 0);
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;
    use std::time::Duration;

    #[test]
    fn a_window_that_cannot_have_glass_reports_none() {
        for energy_saver in [false, true] {
            assert_eq!(apply(std::ptr::null_mut(), energy_saver), Glass::None);
        }
    }

    #[test]
    fn energy_saver_state_is_reported_without_waiting_for_a_change() {
        let (tx, rx) = channel();
        // Older Windows cannot report it; then there is nothing to check.
        if watch_energy_saver(move |on| tx.send(on).unwrap_or_default()) {
            rx.recv_timeout(Duration::from_secs(5)).unwrap();
        }
    }
}
