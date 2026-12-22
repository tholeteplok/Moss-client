use std::path::Path;

use crate::paths::MossPaths;
use crate::{PlatformError, Result};

/// Penyimpanan secret per-user berbasis Windows DPAPI (`CryptProtectData`).
///
/// Sengaja menggunakan file `.dpapi` alih-alih blob Windows Credential Manager
/// karena batas Credential Manager hanya 2.560 byte, sedangkan gabungan token
/// Microsoft + Xbox + Minecraft sering melampaui angka tersebut.
#[derive(Debug, Clone)]
pub struct SecretStore {
    paths: MossPaths,
}

impl SecretStore {
    pub fn new(paths: MossPaths) -> Self {
        Self { paths }
    }

    pub fn save_secret(&self, account_id: &str, plaintext: &[u8]) -> Result<()> {
        let target = self.paths.token_file(account_id)?;
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|source| PlatformError::Io {
                path: parent.display().to_string(),
                source,
            })?;
        }
        let encrypted = protect_bytes(plaintext)?;
        write_atomic(&target, &encrypted)
    }

    pub fn load_secret(&self, account_id: &str) -> Result<Option<Vec<u8>>> {
        let target = self.paths.token_file(account_id)?;
        if !target.exists() {
            return Ok(None);
        }
        let encrypted = std::fs::read(&target).map_err(|source| PlatformError::Io {
            path: target.display().to_string(),
            source,
        })?;
        let plaintext = unprotect_bytes(&encrypted)?;
        Ok(Some(plaintext))
    }

    pub fn delete_secret(&self, account_id: &str) -> Result<()> {
        let target = self.paths.token_file(account_id)?;
        if target.exists() {
            std::fs::remove_file(&target).map_err(|source| PlatformError::Io {
                path: target.display().to_string(),
                source,
            })?;
        }
        Ok(())
    }
}

fn write_atomic(target: &Path, data: &[u8]) -> Result<()> {
    let tmp = target.with_extension("dpapi.part");
    std::fs::write(&tmp, data).map_err(|source| PlatformError::Io {
        path: tmp.display().to_string(),
        source,
    })?;
    if target.exists() {
        std::fs::remove_file(target).map_err(|source| PlatformError::Io {
            path: target.display().to_string(),
            source,
        })?;
    }
    std::fs::rename(&tmp, target).map_err(|source| PlatformError::Io {
        path: target.display().to_string(),
        source,
    })?;
    Ok(())
}

#[cfg(windows)]
pub fn protect_bytes(plaintext: &[u8]) -> Result<Vec<u8>> {
    use windows_sys::Win32::Foundation::{GetLastError, LocalFree};
    use windows_sys::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData,
    };

    let input = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(plaintext.len()).map_err(|_| PlatformError::Dpapi {
            context: "payload terlalu besar",
            code: 0,
        })?,
        pbData: plaintext.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };

    // Safety: pointer input valid selama pemanggilan, output dialokasikan Windows dan dibebaskan via LocalFree.
    let ok = unsafe {
        CryptProtectData(
            &input,
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };

    if ok == 0 {
        let code = unsafe { GetLastError() };
        return Err(PlatformError::Dpapi {
            context: "CryptProtectData",
            code,
        });
    }

    let bytes = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) }.to_vec();
    unsafe {
        LocalFree(output.pbData as _);
    }
    Ok(bytes)
}

#[cfg(windows)]
pub fn unprotect_bytes(ciphertext: &[u8]) -> Result<Vec<u8>> {
    use windows_sys::Win32::Foundation::{GetLastError, LocalFree};
    use windows_sys::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptUnprotectData,
    };

    let input = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(ciphertext.len()).map_err(|_| PlatformError::Dpapi {
            context: "ciphertext terlalu besar",
            code: 0,
        })?,
        pbData: ciphertext.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };

    // Safety: pointer input valid selama pemanggilan, output dialokasikan Windows dan dibebaskan via LocalFree.
    let ok = unsafe {
        CryptUnprotectData(
            &input,
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };

    if ok == 0 {
        let code = unsafe { GetLastError() };
        return Err(PlatformError::Dpapi {
            context: "CryptUnprotectData",
            code,
        });
    }

    let bytes = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) }.to_vec();
    unsafe {
        LocalFree(output.pbData as _);
    }
    Ok(bytes)
}

#[cfg(not(windows))]
pub fn protect_bytes(_plaintext: &[u8]) -> Result<Vec<u8>> {
    Err(PlatformError::UnsupportedPlatform)
}

#[cfg(not(windows))]
pub fn unprotect_bytes(_ciphertext: &[u8]) -> Result<Vec<u8>> {
    Err(PlatformError::UnsupportedPlatform)
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn dpapi_round_trip_handles_large_token_bundle() {
        let tmp = tempfile::tempdir().unwrap();
        let store = SecretStore::new(MossPaths::from_root(tmp.path()));

        // > 4 KB untuk membuktikan tidak terkena limit 2.560 byte Credential Manager
        let payload = "tok_".repeat(1200);
        store.save_secret("acc-test-1", payload.as_bytes()).unwrap();

        let disk_path = MossPaths::from_root(tmp.path())
            .token_file("acc-test-1")
            .unwrap();
        let raw_on_disk = std::fs::read(&disk_path).unwrap();
        assert_ne!(raw_on_disk, payload.as_bytes(), "token tidak boleh plaintext");

        let loaded = store.load_secret("acc-test-1").unwrap().unwrap();
        assert_eq!(loaded, payload.as_bytes());

        store.delete_secret("acc-test-1").unwrap();
        assert!(store.load_secret("acc-test-1").unwrap().is_none());
    }
}
