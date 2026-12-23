use crate::{PlatformError, Result};

/// Menunggu proses target berakhir (0% CPU polling) lalu mengembalikan exit code-nya.
#[cfg(windows)]
pub fn wait_for_process_exit(pid: u32) -> Result<u32> {
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, WAIT_FAILED};
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, INFINITE, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
        PROCESS_SYNCHRONIZE, WaitForSingleObject,
    };

    // Safety: handle dibuka hanya untuk SYNCHRONIZE + query exit code dan selalu ditutup.
    let handle = unsafe {
        OpenProcess(
            PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION,
            0,
            pid,
        )
    };
    if handle.is_null() {
        let code = unsafe { GetLastError() };
        return Err(PlatformError::Io {
            path: format!("OpenProcess(pid={pid})"),
            source: std::io::Error::from_raw_os_error(code as i32),
        });
    }

    let wait_res = unsafe { WaitForSingleObject(handle, INFINITE) };
    let mut exit_code: u32 = 0;
    let got_code = unsafe { GetExitCodeProcess(handle, &mut exit_code) };
    let last_err = unsafe { GetLastError() };
    unsafe {
        CloseHandle(handle);
    }

    if wait_res == WAIT_FAILED || got_code == 0 {
        return Err(PlatformError::Io {
            path: format!("WaitForProcess(pid={pid})"),
            source: std::io::Error::from_raw_os_error(last_err as i32),
        });
    }

    Ok(exit_code)
}

#[cfg(not(windows))]
pub fn wait_for_process_exit(_pid: u32) -> Result<u32> {
    Err(PlatformError::UnsupportedPlatform)
}
