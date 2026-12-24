//! Cross-platform OS integrations: Windows Taskbar progress (`ITaskbarList3`),
//! completion chime, and post-copy power actions (Sleep / Shutdown).

use crate::job::PostCopyAction;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskbarState {
    None,
    Normal,
    Paused,
    Error,
    Indeterminate,
}

/// Updates the taskbar progress indicator for the current foreground/app window on Windows.
/// No-op on platforms without a native taskbar progress API.
pub fn update_taskbar_progress(state: TaskbarState, completed: u64, total: u64) {
    #[cfg(target_os = "windows")]
    {
        windows_impl::set_taskbar_progress(state, completed, total);
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (state, completed, total);
    }
}

/// Executes a post-copy OS action (PlaySound / Sleep / Shutdown).
/// `CloseApp` is handled directly by the UI layer.
pub fn execute_post_copy_action(action: PostCopyAction) {
    match action {
        PostCopyAction::None | PostCopyAction::CloseApp => {}
        PostCopyAction::PlaySound => {
            #[cfg(target_os = "windows")]
            {
                let _ = std::process::Command::new("powershell")
                    .args([
                        "-NoProfile",
                        "-Command",
                        "[System.Media.SystemSounds]::Asterisk.Play()",
                    ])
                    .spawn();
            }
            #[cfg(target_os = "macos")]
            {
                let _ = std::process::Command::new("afplay")
                    .arg("/System/Library/Sounds/Glass.aiff")
                    .spawn();
            }
            #[cfg(target_os = "linux")]
            {
                let _ = std::process::Command::new("paplay")
                    .arg("/usr/share/sounds/freedesktop/stereo/complete.oga")
                    .spawn();
            }
        }
        PostCopyAction::Sleep => {
            #[cfg(target_os = "windows")]
            {
                let _ = std::process::Command::new("rundll32.exe")
                    .args(["powrprof.dll,SetSuspendState", "0,1,0"])
                    .spawn();
            }
            #[cfg(target_os = "macos")]
            {
                let _ = std::process::Command::new("pmset").arg("sleepnow").spawn();
            }
            #[cfg(target_os = "linux")]
            {
                let _ = std::process::Command::new("systemctl")
                    .arg("suspend")
                    .spawn();
            }
        }
        PostCopyAction::Shutdown => {
            #[cfg(target_os = "windows")]
            {
                let _ = std::process::Command::new("shutdown")
                    .args(["/s", "/t", "15", "/c", "Macrocopy transfer complete."])
                    .spawn();
            }
            #[cfg(target_os = "macos")]
            {
                let _ = std::process::Command::new("osascript")
                    .args(["-e", "tell app \"System Events\" to shut down"])
                    .spawn();
            }
            #[cfg(target_os = "linux")]
            {
                let _ = std::process::Command::new("systemctl")
                    .arg("poweroff")
                    .spawn();
            }
        }
    }
}

#[cfg(target_os = "windows")]
mod windows_impl {
    use super::TaskbarState;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    };
    use windows::Win32::UI::Shell::{
        ITaskbarList3, TBPF_ERROR, TBPF_INDETERMINATE, TBPF_NOPROGRESS, TBPF_NORMAL, TBPF_PAUSED,
        TaskbarList,
    };

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetActiveWindow() -> HWND;
    }

    pub fn set_taskbar_progress(state: TaskbarState, completed: u64, total: u64) {
        unsafe {
            let hwnd = GetActiveWindow();
            if hwnd.0.is_null() {
                return;
            }
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let Ok(taskbar): windows::core::Result<ITaskbarList3> =
                CoCreateInstance(&TaskbarList, None, CLSCTX_ALL)
            else {
                return;
            };
            let _ = taskbar.HrInit();
            let flags = match state {
                TaskbarState::None => TBPF_NOPROGRESS,
                TaskbarState::Normal => TBPF_NORMAL,
                TaskbarState::Paused => TBPF_PAUSED,
                TaskbarState::Error => TBPF_ERROR,
                TaskbarState::Indeterminate => TBPF_INDETERMINATE,
            };
            let _ = taskbar.SetProgressState(hwnd, flags);
            if matches!(
                state,
                TaskbarState::Normal | TaskbarState::Paused | TaskbarState::Error
            ) && total > 0
            {
                let _ = taskbar.SetProgressValue(hwnd, completed, total);
            }
        }
    }
}
