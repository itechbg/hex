//! Windows current-user DPAPI protection for Google credentials.

use std::ptr;
use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::Cryptography::{
    CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
};
use zeroize::Zeroize;

pub fn protect(bytes: &[u8]) -> Result<Vec<u8>, String> {
    crypt(bytes, true)
}
pub fn unprotect(bytes: &[u8]) -> Result<Vec<u8>, String> {
    crypt(bytes, false)
}

fn crypt(bytes: &[u8], protect: bool) -> Result<Vec<u8>, String> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(bytes.len()).map_err(|_| "Credential document is too large")?,
        pbData: bytes.as_ptr().cast_mut(),
    };
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: ptr::null_mut(),
    };
    // SAFETY: Input remains valid throughout the call. Optional pointers are
    // null; DPAPI returns a LocalAlloc buffer, freed below. No machine-wide
    // protection flag is set: credentials remain tied to this Windows user.
    let success = unsafe {
        if protect {
            CryptProtectData(
                &input,
                ptr::null(),
                ptr::null(),
                ptr::null_mut(),
                ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &input,
                ptr::null_mut(),
                ptr::null(),
                ptr::null_mut(),
                ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        }
    };
    if success == 0 {
        return Err("Windows could not protect or unlock Google credentials for this user".into());
    }
    if output.pbData.is_null() || output.cbData == 0 {
        // SAFETY: LocalFree accepts null; any non-null pointer here is owned
        // by the successful DPAPI call even if no bytes were returned.
        unsafe {
            let _ = LocalFree(output.pbData.cast());
        }
        return Err("Windows returned an empty protected credential document".into());
    }
    // SAFETY: A successful DPAPI call owns exactly cbData bytes at pbData.
    // Copy them, clear the native allocation, and release it with LocalFree.
    let result = unsafe {
        let native = std::slice::from_raw_parts_mut(output.pbData, output.cbData as usize);
        let copy = native.to_vec();
        native.zeroize();
        let _ = LocalFree(output.pbData.cast());
        copy
    };
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_user_protection_roundtrips_synthetic_data_only() {
        let value = b"synthetic credential fixture";
        let encrypted = crypt(value, true).unwrap();
        assert_ne!(encrypted, value);
        assert_eq!(crypt(&encrypted, false).unwrap(), value);
        assert!(crypt(b"not a DPAPI document", false).is_err());
    }
}
