//! Secrets in the Windows Credential Manager (encrypted for the user account by Windows):
//! never in config.json, never in a file of ours.

#[derive(Debug, Clone, PartialEq)]
pub struct Secret {
    pub user: String,
    pub password: String,
}

#[cfg(windows)]
mod win {
    use super::Secret;
    use windows::core::{HSTRING, PWSTR};
    use windows::Win32::Security::Credentials::{
        CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE,
        CRED_TYPE_GENERIC,
    };

    pub fn save(target: &str, secret: &Secret) -> Result<(), String> {
        let mut target_w: Vec<u16> = target.encode_utf16().chain([0]).collect();
        let mut user_w: Vec<u16> = secret.user.encode_utf16().chain([0]).collect();
        let mut blob: Vec<u8> = secret
            .password
            .encode_utf16()
            .flat_map(|c| c.to_le_bytes())
            .collect();
        let cred = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: PWSTR(target_w.as_mut_ptr()),
            UserName: PWSTR(user_w.as_mut_ptr()),
            CredentialBlobSize: blob.len() as u32,
            CredentialBlob: blob.as_mut_ptr(),
            // "Local machine" = this user on this PC (not roamed to other machines).
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            ..Default::default()
        };
        // SAFETY: every pointer in `cred` points into buffers that outlive the call.
        let r = unsafe { CredWriteW(&cred, 0) };
        blob.fill(0);
        r.map_err(|e| format!("Gestionnaire d'identification : {}", e.message()))
    }

    pub fn load(target: &str) -> Option<Secret> {
        let mut ptr: *mut CREDENTIALW = std::ptr::null_mut();
        // SAFETY: on success Windows allocates the credential, freed below with CredFree.
        unsafe {
            CredReadW(&HSTRING::from(target), CRED_TYPE_GENERIC, None, &mut ptr).ok()?;
            let c = &*ptr;
            let user = c.UserName.to_string().unwrap_or_default();
            let bytes = std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize);
            let wide: Vec<u16> = bytes
                .chunks_exact(2)
                .map(|b| u16::from_le_bytes([b[0], b[1]]))
                .collect();
            let password = String::from_utf16_lossy(&wide);
            CredFree(ptr as *const _);
            Some(Secret { user, password })
        }
    }

    pub fn delete(target: &str) {
        // SAFETY: plain call with a NUL-terminated string.
        let _ = unsafe { CredDeleteW(&HSTRING::from(target), CRED_TYPE_GENERIC, None) };
    }
}

#[cfg(windows)]
pub use win::{delete, load, save};

#[cfg(not(windows))]
pub fn save(_target: &str, _secret: &Secret) -> Result<(), String> {
    Err("unsupported".into())
}
#[cfg(not(windows))]
pub fn load(_target: &str) -> Option<Secret> {
    None
}
#[cfg(not(windows))]
pub fn delete(_target: &str) {}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn round_trips_through_credential_manager() {
        let target = format!("DeskWidgets/test-{}", std::process::id());
        let s = Secret {
            user: "moi@icloud.com".into(),
            password: "abcd-efgh-ijkl-mnop".into(),
        };
        save(&target, &s).unwrap();
        assert_eq!(load(&target), Some(s));
        delete(&target);
        assert_eq!(load(&target), None);
    }
}
