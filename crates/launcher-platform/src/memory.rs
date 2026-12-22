use crate::Result;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemorySnapshot {
    pub total_mb: u64,
    pub available_mb: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryPlan {
    pub xms_mb: u64,
    pub xmx_mb: u64,
}

/// Menghitung batas heap aman dengan mempertimbangkan VRAM iGPU Vega 6 & RAM Windows.
pub fn compute_safe_memory(
    total_ram_mb: u64,
    available_ram_mb: u64,
    user_override_mb: Option<u64>,
) -> MemoryPlan {
    let default_mb = match total_ram_mb {
        0..=8192 => 3072,     // Laptop 8 GB: sisakan ruang untuk Windows + iGPU
        8193..=13312 => 4096, // Laptop 12 GB (Ryzen 3 5300U): target optimal
        _ => 6144,            // 16 GB+
    };

    // Jangan mengalokasikan lebih dari ~65% RAM bebas saat game diluncurkan
    let safe_ceiling = ((available_ram_mb as f64) * 0.65) as u64;
    let chosen = user_override_mb
        .unwrap_or(default_mb)
        .min(safe_ceiling.max(2048))
        .clamp(2048, 8192);

    MemoryPlan {
        xms_mb: chosen,
        xmx_mb: chosen,
    }
}

#[cfg(windows)]
pub fn query_system_memory() -> Result<MemorySnapshot> {
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

    let mut status = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        dwMemoryLoad: 0,
        ullTotalPhys: 0,
        ullAvailPhys: 0,
        ullTotalPageFile: 0,
        ullAvailPageFile: 0,
        ullTotalVirtual: 0,
        ullAvailVirtual: 0,
        ullAvailExtendedVirtual: 0,
    };

    // Safety: dwLength sudah diset sesuai ukuran struct.
    let ok = unsafe { GlobalMemoryStatusEx(&mut status) };
    if ok == 0 {
        let code = unsafe { GetLastError() };
        return Err(crate::PlatformError::MemoryQuery(code));
    }

    const MIB: u64 = 1024 * 1024;
    Ok(MemorySnapshot {
        total_mb: status.ullTotalPhys / MIB,
        available_mb: status.ullAvailPhys / MIB,
    })
}

#[cfg(not(windows))]
pub fn query_system_memory() -> Result<MemorySnapshot> {
    Ok(MemorySnapshot {
        total_mb: 12288,
        available_mb: 8192,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_for_ryzen_5300u_12gb() {
        // 11.627 MB total, 8.000 MB bebas -> 65% = 5.200 MB -> default 4.096 MB dipakai
        let plan = compute_safe_memory(11627, 8000, None);
        assert_eq!(plan.xmx_mb, 4096);
        assert_eq!(plan.xms_mb, 4096);

        // RAM bebas sempit (4.000 MB) -> 65% = 2.600 MB
        let constrained = compute_safe_memory(11627, 4000, None);
        assert_eq!(constrained.xmx_mb, 2600);

        // Override user tetap di-clamp
        let capped = compute_safe_memory(11627, 8000, Some(10240));
        assert_eq!(capped.xmx_mb, 5200);
    }

    #[cfg(windows)]
    #[test]
    fn queries_live_windows_memory() {
        let mem = query_system_memory().unwrap();
        assert!(mem.total_mb > 1024);
        assert!(mem.available_mb > 0 && mem.available_mb <= mem.total_mb);
    }
}
