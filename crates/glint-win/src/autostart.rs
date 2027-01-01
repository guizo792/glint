//! Start with Windows, plus small registry helpers. A normal install uses the per-user Run key
//! (no admin needed). The Store package uses its startup task, because Windows keeps a package's
//! registry writes private to it, so a Run entry written there never runs.
use crate::wide;
use windows::core::{Error, Result, HSTRING, PCWSTR};
use windows::ApplicationModel::{StartupTask, StartupTaskState};
use windows::Win32::Foundation::{APPMODEL_ERROR_NO_PACKAGE, ERROR_FILE_NOT_FOUND, E_ACCESSDENIED};
use windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName;
use windows::Win32::System::Registry::{
    RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_DWORD, REG_SZ,
    RRF_RT_REG_DWORD, RRF_RT_REG_SZ,
};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// Must match the `TaskId` in `packaging/msix/AppxManifest.xml`.
const STARTUP_TASK_ID: &str = "Glint";

/// Turn autostart on or off for `name`, launching `command` at sign-in. In the Store package
/// the manifest already says what to launch, so both are ignored there.
pub fn set(name: &str, command: &str, enabled: bool) -> Result<()> {
    if is_packaged() {
        set_startup_task(enabled)
    } else {
        set_run_entry(name, command, enabled)
    }
}

fn is_packaged() -> bool {
    let mut len = 0;
    // SAFETY: a zero length with no buffer only asks for the size.
    unsafe { GetCurrentPackageFullName(&mut len, None) != APPMODEL_ERROR_NO_PACKAGE }
}

fn set_startup_task(enabled: bool) -> Result<()> {
    let task = StartupTask::GetAsync(&HSTRING::from(STARTUP_TASK_ID))?.join()?;
    if !enabled {
        return task.Disable();
    }
    match task.RequestEnableAsync()?.join()? {
        StartupTaskState::Enabled | StartupTaskState::EnabledByPolicy => Ok(()),
        // Windows does not let an app undo this choice.
        _ => Err(Error::new(
            E_ACCESSDENIED,
            "turned off in Windows. Turn it on in Settings > Apps > Startup.",
        )),
    }
}

fn set_run_entry(name: &str, command: &str, enabled: bool) -> Result<()> {
    let (key, value) = (wide(RUN_KEY), wide(name));
    // SAFETY: all strings outlive the calls, and the data length matches the buffer.
    unsafe {
        if enabled {
            let data = wide(command);
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                PCWSTR(key.as_ptr()),
                PCWSTR(value.as_ptr()),
                REG_SZ.0,
                Some(data.as_ptr() as *const _),
                (data.len() * 2) as u32,
            )
            .ok()
        } else {
            let result = RegDeleteKeyValueW(
                HKEY_CURRENT_USER,
                PCWSTR(key.as_ptr()),
                PCWSTR(value.as_ptr()),
            );
            if result == ERROR_FILE_NOT_FOUND {
                Ok(())
            } else {
                result.ok()
            }
        }
    }
}

/// The command registered for `name`, if any.
pub fn get(name: &str) -> Option<String> {
    let (key, value) = (wide(RUN_KEY), wide(name));
    let mut buf = vec![0u16; 2048];
    let mut bytes = (buf.len() * 2) as u32;
    // SAFETY: the buffer and its length are valid for the call.
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(key.as_ptr()),
            PCWSTR(value.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut _),
            Some(&mut bytes),
        )
    };
    result.ok().ok()?;
    let chars = (bytes as usize / 2).saturating_sub(1);
    Some(String::from_utf16_lossy(&buf[..chars]))
}

pub(crate) fn read_dword(key: &str, name: &str) -> Result<u32> {
    let (key, name) = (wide(key), wide(name));
    let mut out = 0u32;
    let mut bytes = 4u32;
    // SAFETY: `out` is a valid 4-byte buffer for the call.
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(key.as_ptr()),
            PCWSTR(name.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut out as *mut _ as *mut _),
            Some(&mut bytes),
        )
        .ok()?;
    }
    Ok(out)
}

pub(crate) fn write_dword(key: &str, name: &str, value: u32) -> Result<()> {
    let (key, name) = (wide(key), wide(name));
    // SAFETY: `value` is a valid 4-byte buffer for the call.
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            PCWSTR(key.as_ptr()),
            PCWSTR(name.as_ptr()),
            REG_DWORD.0,
            Some(&value as *const _ as *const _),
            4,
        )
        .ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn package_manifest_declares_the_startup_task() {
        let manifest = include_str!("../../../packaging/msix/AppxManifest.xml");
        assert!(manifest.contains(&format!("TaskId=\"{STARTUP_TASK_ID}\"")));
    }

    #[test]
    fn sets_reads_and_removes_an_entry() {
        let name = format!("GlintTest{}", std::process::id());
        set(&name, "C:\\x\\glint.exe --hidden", true).unwrap();
        assert_eq!(get(&name).as_deref(), Some("C:\\x\\glint.exe --hidden"));
        set(&name, "", false).unwrap();
        assert_eq!(get(&name), None);
        set(&name, "", false).unwrap();
    }
}
