use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[cfg(windows)]
fn dpapi_encrypt(plain: &[u8]) -> Result<Vec<u8>, String> {
    use std::ptr::null_mut;
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let input = CRYPT_INTEGER_BLOB {
        cbData: plain.len() as u32,
        pbData: plain.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: null_mut(),
    };
    let ok = unsafe {
        CryptProtectData(
            &input,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    if ok == 0 || output.pbData.is_null() {
        return Err("Windows 密钥加密失败，请检查当前用户账户".to_string());
    }
    let slice = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) };
    let result = slice.to_vec();
    unsafe {
        LocalFree(output.pbData as _);
    }
    Ok(result)
}

#[cfg(windows)]
fn dpapi_decrypt(cipher: &[u8]) -> Result<Vec<u8>, String> {
    use std::ptr::null_mut;
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let input = CRYPT_INTEGER_BLOB {
        cbData: cipher.len() as u32,
        pbData: cipher.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: null_mut(),
    };
    let ok = unsafe {
        CryptUnprotectData(
            &input,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    if ok == 0 || output.pbData.is_null() {
        return Err("无法解密已保存的密钥，请在服务设置中重新填写".to_string());
    }
    let slice = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) };
    let result = slice.to_vec();
    unsafe {
        LocalFree(output.pbData as _);
    }
    Ok(result)
}

#[cfg(not(windows))]
fn dpapi_encrypt(_plain: &[u8]) -> Result<Vec<u8>, String> {
    Err("密钥加密仅支持 Windows DPAPI".to_string())
}

#[cfg(not(windows))]
fn dpapi_decrypt(_cipher: &[u8]) -> Result<Vec<u8>, String> {
    Err("密钥解密仅支持 Windows DPAPI".to_string())
}

#[derive(Clone)]
pub struct SecretStore {
    file: PathBuf,
}

impl SecretStore {
    pub fn new(file: PathBuf) -> Self {
        Self { file }
    }

    fn read_map(&self) -> Result<HashMap<String, String>, String> {
        if !self.file.exists() {
            return Ok(HashMap::new());
        }
        let encrypted = fs::read(&self.file).map_err(|_| "无法读取密钥文件".to_string())?;
        let decrypted = dpapi_decrypt(&encrypted)?;
        serde_json::from_slice(&decrypted)
            .map_err(|_| "无法解密已保存的密钥，请在服务设置中重新填写".to_string())
    }

    pub fn get(&self, endpoint: &str) -> String {
        self.read_map()
            .ok()
            .and_then(|m| m.get(endpoint).cloned())
            .unwrap_or_default()
    }

    pub fn set(&self, endpoint: &str, value: &str) -> Result<(), String> {
        let mut keys = self.read_map().unwrap_or_default();
        if value.is_empty() {
            keys.remove(endpoint);
        } else {
            keys.insert(endpoint.to_string(), value.to_string());
        }
        if let Some(parent) = self.file.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("创建密钥目录失败：{e}"))?;
        }
        let plain = serde_json::to_vec(&keys).map_err(|e| e.to_string())?;
        let encrypted = dpapi_encrypt(&plain)?;
        let tmp = Path::new(&format!("{}.tmp", self.file.display())).to_path_buf();
        fs::write(&tmp, encrypted).map_err(|e| format!("写入密钥失败：{e}"))?;
        fs::rename(&tmp, &self.file).map_err(|e| format!("保存密钥失败：{e}"))?;
        Ok(())
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn dpapi_roundtrip_binds_by_endpoint() {
        let dir = std::env::temp_dir().join(format!("livesub-secret-test-{}", uuid::Uuid::new_v4()));
        let store = SecretStore::new(dir.join("credentials.bin"));
        store.set("https://a.example/v1", "secret-123").unwrap();
        assert_eq!(store.get("https://a.example/v1"), "secret-123");
        assert_eq!(store.get("https://b.example/v1"), "");
        let raw = fs::read(dir.join("credentials.bin")).unwrap();
        assert!(!String::from_utf8_lossy(&raw).contains("secret-123"));
        let _ = fs::remove_dir_all(dir);
    }
}
