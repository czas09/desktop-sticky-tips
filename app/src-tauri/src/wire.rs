use sha2::{Digest, Sha256};
use std::{
    io::{self, BufRead},
    ptr,
};
use windows_sys::Win32::Security::Credentials::*;

pub fn pipe() -> String {
    let salt = std::env::var("LOCALAPPDATA").unwrap_or_default();
    pipe_for(&salt)
}
pub fn pipe_for(salt: &str) -> String {
    format!(
        r"\\.\pipe\desktop-sticky-{:x}",
        Sha256::digest(salt.as_bytes())
    )
}
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub fn valid(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 48
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}
pub fn credential(profile: &str, action: &str) -> io::Result<Vec<u8>> {
    if !valid(profile) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut name = wide(&format!("DesktopStickyTips/MCP/{profile}"));
    // Windows owns the read buffer until CredFree. Copy only this application's pairing key.
    unsafe {
        if action == "remove" {
            CredDeleteW(name.as_ptr(), CRED_TYPE_GENERIC, 0);
            return Ok(vec![]);
        }
        if action == "pair" {
            let mut key = uuid::Uuid::new_v4().into_bytes();
            let mut user = wide(profile);
            let c = CREDENTIALW {
                Type: CRED_TYPE_GENERIC,
                TargetName: name.as_mut_ptr(),
                CredentialBlobSize: 16,
                CredentialBlob: key.as_mut_ptr(),
                Persist: CRED_PERSIST_LOCAL_MACHINE,
                UserName: user.as_mut_ptr(),
                ..Default::default()
            };
            if CredWriteW(&c, 0) == 0 {
                return Err(io::Error::last_os_error());
            }
            return Ok(vec![]);
        }
        let mut c = ptr::null_mut();
        if CredReadW(name.as_ptr(), CRED_TYPE_GENERIC, 0, &mut c) == 0 {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let key = if (*c).CredentialBlobSize == 16 {
            std::slice::from_raw_parts((*c).CredentialBlob, 16).to_vec()
        } else {
            vec![]
        };
        CredFree(c.cast());
        if key.is_empty() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(key)
    }
}
pub fn proof(key: &[u8], nonce: &str, msg: &str) -> String {
    let mut h = Sha256::new();
    h.update(nonce);
    h.update(Sha256::digest(msg));
    h.update(key);
    format!("{:x}", h.finalize())
}
pub fn line(r: &mut impl BufRead) -> io::Result<String> {
    let mut s = String::new();
    use io::Read;
    r.take(4 * 1024 * 1024).read_line(&mut s)?;
    if !s.ends_with('\n') {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(s.trim_end().to_owned())
}
