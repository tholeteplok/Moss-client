/// Informasi display adapter Windows dan status driver (khusus deteksi AMD Radeon lawas).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GpuDriverInfo {
    pub adapter_name: String,
    pub provider: String,
    pub driver_version: String,
    /// Format Windows registry umum: `MM-DD-YYYY` (mis. `10-27-2020`).
    pub driver_date: String,
    pub driver_year: Option<u32>,
    pub is_amd: bool,
}

impl GpuDriverInfo {
    /// Peringatan lembut bila adapter AMD Radeon memakai driver sebelum 2023.
    pub fn outdated_amd_warning(&self) -> Option<String> {
        if !self.is_amd {
            return None;
        }
        if let Some(year) = self.driver_year
            && year < 2023
        {
            return Some(format!(
                "Driver {} terdeteksi lawas ({}, tahun {}). Disarankan update AMD Adrenalin agar performa OpenGL Sodium optimal.",
                self.adapter_name, self.driver_version, year
            ));
        }
        None
    }
}

/// Memparse tahun dari string `DriverDate` Windows registry (`MM-DD-YYYY` atau `YYYY-MM-DD`).
pub fn parse_driver_year(raw: &str) -> Option<u32> {
    let trimmed = raw.trim();
    for part in trimmed.split(['-', '/', ' ']) {
        if part.len() == 4
            && part.chars().all(|c| c.is_ascii_digit())
            && let Ok(year) = part.parse::<u32>()
            && (2000..=2100).contains(&year)
        {
            return Some(year);
        }
    }
    None
}

/// Mendeteksi seluruh display adapter dari Windows Registry (tanpa crate `winreg` tambahan).
#[cfg(windows)]
pub fn detect_gpu_drivers() -> Vec<GpuDriverInfo> {
    use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, KEY_READ, RegCloseKey, RegOpenKeyExW};

    const BASE_SUBKEY: &str =
        r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";

    let mut results = Vec::new();

    for idx in 0..16 {
        let subkey_str = format!(r"{BASE_SUBKEY}\{idx:04}");
        let wide_subkey = to_wide_null(&subkey_str);
        let mut hkey = std::ptr::null_mut();

        // Safety: wide_subkey null-terminated, hkey valid jika return == 0.
        let status = unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, wide_subkey.as_ptr(), 0, KEY_READ, &mut hkey) };
        if status != 0 || hkey.is_null() {
            continue;
        }

        let adapter_name = read_reg_sz(hkey, "DriverDesc");
        let provider = read_reg_sz(hkey, "ProviderName").unwrap_or_default();
        let driver_version = read_reg_sz(hkey, "DriverVersion").unwrap_or_default();
        let driver_date = read_reg_sz(hkey, "DriverDate").unwrap_or_default();

        unsafe {
            RegCloseKey(hkey);
        }

        if let Some(name) = adapter_name {
            let lower_name = name.to_ascii_lowercase();
            let lower_prov = provider.to_ascii_lowercase();
            let is_amd = lower_name.contains("radeon")
                || lower_name.contains("vega")
                || lower_name.contains("amd")
                || lower_prov.contains("advanced micro devices")
                || lower_prov.contains("amd");

            let driver_year = parse_driver_year(&driver_date);
            results.push(GpuDriverInfo {
                adapter_name: name,
                provider,
                driver_version,
                driver_date,
                driver_year,
                is_amd,
            });
        }
    }

    results
}

#[cfg(not(windows))]
pub fn detect_gpu_drivers() -> Vec<GpuDriverInfo> {
    Vec::new()
}

/// Mengembalikan adapter AMD pertama bila ada, atau adapter pertama yang terdeteksi.
pub fn primary_amd_warning() -> Option<String> {
    let gpus = detect_gpu_drivers();
    gpus.iter().find_map(GpuDriverInfo::outdated_amd_warning)
}

#[cfg(windows)]
fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
fn read_reg_sz(hkey: windows_sys::Win32::System::Registry::HKEY, value_name: &str) -> Option<String> {
    use windows_sys::Win32::System::Registry::{REG_SZ, RegQueryValueExW};

    let wide_name = to_wide_null(value_name);
    let mut reg_type: u32 = 0;
    let mut byte_len: u32 = 0;

    let status = unsafe {
        RegQueryValueExW(
            hkey,
            wide_name.as_ptr(),
            std::ptr::null_mut(),
            &mut reg_type,
            std::ptr::null_mut(),
            &mut byte_len,
        )
    };
    if status != 0 || reg_type != REG_SZ || byte_len == 0 {
        return None;
    }

    let mut buf: Vec<u16> = vec![0u16; (byte_len as usize).div_ceil(2)];
    let status = unsafe {
        RegQueryValueExW(
            hkey,
            wide_name.as_ptr(),
            std::ptr::null_mut(),
            &mut reg_type,
            buf.as_mut_ptr() as *mut u8,
            &mut byte_len,
        )
    };
    if status != 0 {
        return None;
    }

    let u16_len = (byte_len as usize) / 2;
    let slice = &buf[..u16_len.min(buf.len())];
    let trimmed = slice.iter().copied().take_while(|&c| c != 0).collect::<Vec<u16>>();
    Some(String::from_utf16_lossy(&trimmed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_windows_driver_date_year() {
        assert_eq!(parse_driver_year("10-27-2020"), Some(2020));
        assert_eq!(parse_driver_year("2025-03-14"), Some(2025));
        assert_eq!(parse_driver_year("unknown"), None);
    }

    #[test]
    fn warns_only_for_outdated_amd_driver() {
        let old_amd = GpuDriverInfo {
            adapter_name: "AMD Radeon(TM) Graphics".to_string(),
            provider: "Advanced Micro Devices, Inc.".to_string(),
            driver_version: "27.20.14016.13".to_string(),
            driver_date: "10-27-2020".to_string(),
            driver_year: Some(2020),
            is_amd: true,
        };
        assert!(old_amd.outdated_amd_warning().is_some());

        let new_amd = GpuDriverInfo {
            driver_year: Some(2026),
            driver_date: "05-01-2026".to_string(),
            ..old_amd.clone()
        };
        assert!(new_amd.outdated_amd_warning().is_none());
    }

    #[cfg(windows)]
    #[test]
    fn queries_live_windows_display_adapters() {
        let gpus = detect_gpu_drivers();
        assert!(!gpus.is_empty(), "minimal 1 display adapter harus terdeteksi");
    }
}
