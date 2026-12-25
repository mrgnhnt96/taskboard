//! The accounts' tokens on Windows: generic credentials in Credential Manager (Control Panel shows them
//! under Windows Credentials), which only this Windows user can read. `accounts.rs` keeps them in the
//! login Keychain on macOS, under the same names.

use windows_sys::Win32::Foundation::{GetLastError, ERROR_NOT_FOUND};
use windows_sys::Win32::Security::Credentials::{CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_MAX_CREDENTIAL_BLOB_SIZE, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// The credential's account and secret, None when there's no such credential.
pub fn read(service: &str) -> Result<Option<(String, String)>, String> {
    let mut found: *mut CREDENTIALW = std::ptr::null_mut();
    // SAFETY: the name is null-terminated, and `found` is only read when the call says it was set.
    if unsafe { CredReadW(wide(service).as_ptr(), CRED_TYPE_GENERIC, 0, &mut found) } == 0 {
        return match unsafe { GetLastError() } {
            ERROR_NOT_FOUND => Ok(None),
            e => Err(format!("Couldn't read Credential Manager: {}", std::io::Error::from_raw_os_error(e as i32))),
        };
    }
    // SAFETY: a credential Windows filled in, freed once both texts are copied out. An empty one may
    // have null pointers.
    let (account, secret) = unsafe {
        let c = &*found;
        let account = match c.UserName.is_null() {
            true => String::new(),
            false => {
                let len = (0..).take_while(|i| *c.UserName.add(*i) != 0).count();
                String::from_utf16_lossy(std::slice::from_raw_parts(c.UserName, len))
            }
        };
        let secret = match c.CredentialBlob.is_null() {
            true => String::new(),
            false => String::from_utf8_lossy(std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize)).into_owned(),
        };
        CredFree(found.cast());
        (account, secret)
    };
    Ok((!secret.is_empty()).then_some((account, secret)))
}

/// Saves `secret` under `service`, in place of one already there.
pub fn set(service: &str, account: &str, secret: &str) -> Result<(), String> {
    if secret.len() > CRED_MAX_CREDENTIAL_BLOB_SIZE as usize {
        return Err("That token is longer than Credential Manager can keep.".into());
    }
    let (mut name, mut user, mut blob) = (wide(service), wide(account), secret.as_bytes().to_vec());
    let c = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: name.as_mut_ptr(),
        UserName: user.as_mut_ptr(),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    // SAFETY: everything `c` points to outlives the call, which copies it.
    match unsafe { CredWriteW(&c, 0) } {
        0 => Err(format!("Couldn't save the token in Credential Manager: {}", std::io::Error::last_os_error())),
        _ => Ok(()),
    }
}

pub fn delete(service: &str) {
    // SAFETY: a null-terminated name. One that isn't there is already deleted.
    unsafe { CredDeleteW(wide(service).as_ptr(), CRED_TYPE_GENERIC, 0) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_credential_is_saved_replaced_and_deleted() {
        let name = format!("taskboard-test-{}", std::process::id());
        assert_eq!(read(&name), Ok(None));
        set(&name, "me@example.com", "first").unwrap();
        set(&name, "zoë", "second \"quoted\" \\ ✓").unwrap();
        assert_eq!(read(&name), Ok(Some(("zoë".into(), "second \"quoted\" \\ ✓".into()))));
        assert!(set(&name, "me", &"x".repeat(3000)).is_err());
        delete(&name);
        assert_eq!(read(&name), Ok(None));
    }
}
