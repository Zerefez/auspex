use std::ptr::null;
use windows_sys::Win32::Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE};

/// In lower-case hex, the way checksums are published.
pub fn sha256(data: &[u8]) -> Option<String> {
    let mut hash = [0u8; 32];
    let length = u32::try_from(data.len()).ok()?;
    let status = unsafe {
        BCryptHash(BCRYPT_SHA256_ALG_HANDLE, null(), 0, data.as_ptr(), length, hash.as_mut_ptr(), hash.len() as u32)
    };
    (status == 0).then(|| hash.iter().map(|byte| format!("{byte:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_a_published_value() {
        let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(sha256(b"abc").as_deref(), Some(abc));
    }
}
