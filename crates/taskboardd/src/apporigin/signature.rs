//! The signature a Linux app carries at the end of its own executable. An ELF ignores what follows it,
//! and a signature inside the file stays with a running app when an update replaces the file on disk.
//!
//! A signed executable is its bytes, then the 64-byte ed25519 signature, then [`MAGIC`]. Whatever changes
//! the file afterwards (`strip`, `patchelf`) breaks the signature, so signing comes last, right before the
//! packages are made.
//!
//! Only std, ring and base64 here, so that what makes a release can compile this same file.

use std::fs::File;
use std::io::{Error, Read, Result, Seek, SeekFrom};

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use ring::digest::{Context, SHA256};
use ring::signature::{ED25519, Ed25519KeyPair, UnparsedPublicKey};

pub const MAGIC: &[u8; 16] = b"taskboard-sig-1\n";
/// What follows the executable's own bytes: the signature and [`MAGIC`].
pub const TRAILER: usize = 64 + MAGIC.len();

/// The bytes the key signs, for an executable of this sha256. The first line keeps them apart from
/// anything else the same key signs, such as an update's feed.
fn message(sha256: &[u8]) -> String {
    let hex: String = sha256.iter().map(|b| format!("{b:02x}")).collect();
    format!("taskboard-app-v1\nsha256={hex}\n")
}

/// A public key as it's written down: base64 of its 32 bytes.
pub fn public_key(text: &str) -> Option<[u8; 32]> {
    BASE64.decode(text.trim()).ok()?.try_into().ok()
}

/// What to add to the end of `executable` to sign it.
pub fn trailer(executable: &[u8], key: &Ed25519KeyPair) -> Vec<u8> {
    let sha256 = ring::digest::digest(&SHA256, executable);
    [key.sign(message(sha256.as_ref()).as_bytes()).as_ref(), MAGIC].concat()
}

/// The signature `file` ends in, and the length of what it signs. None for a file with none.
pub fn read(file: &mut File) -> Option<([u8; 64], u64)> {
    let len = file.metadata().ok().filter(|m| m.is_file())?.len().checked_sub(TRAILER as u64)?;
    let mut end = [0u8; TRAILER];
    file.seek(SeekFrom::Start(len)).ok()?;
    file.read_exact(&mut end).ok()?;
    let (signature, magic) = end.split_at(64);
    (magic == MAGIC).then(|| (signature.try_into().unwrap(), len))
}

/// Whether `file` ends in a signature of the rest of it by `key`. It reads all of the file.
pub fn verify(file: &mut File, key: &[u8; 32]) -> Result<bool> {
    let Some((signature, mut left)) = read(file) else { return Ok(false) };
    file.seek(SeekFrom::Start(0))?;
    let mut sha256 = Context::new(&SHA256);
    let mut buf = vec![0u8; 1 << 18];
    while left > 0 {
        let want = buf.len().min(usize::try_from(left).unwrap_or(usize::MAX));
        match file.read(&mut buf[..want])? {
            0 => return Err(Error::other("the file got shorter")),
            n => {
                sha256.update(&buf[..n]);
                left -= n as u64;
            }
        }
    }
    Ok(UnparsedPublicKey::new(&ED25519, key).verify(message(sha256.finish().as_ref()).as_bytes(), &signature).is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::KeyPair;

    fn key(seed: u8) -> Ed25519KeyPair {
        Ed25519KeyPair::from_seed_unchecked(&[seed; 32]).unwrap()
    }

    fn signed(executable: &[u8]) -> Vec<u8> {
        [executable, &trailer(executable, &key(7))].concat()
    }

    fn verifies(bytes: &[u8], seed: u8) -> bool {
        let f = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(f.path(), bytes).unwrap();
        let public: [u8; 32] = key(seed).public_key().as_ref().try_into().unwrap();
        verify(&mut File::open(f.path()).unwrap(), &public).unwrap()
    }

    #[test]
    fn only_the_signed_bytes_pass() {
        let app = signed(b"an app");
        assert!(verifies(&app, 7));
        assert!(!verifies(&app, 8), "another key");
        assert!(!verifies(b"an app", 7), "not signed");
        assert!(!verifies(b"", 7), "too short");
        assert!(!verifies(&app[app.len() - TRAILER..], 7), "a signature of nothing");
        assert!(!verifies(&[b"an agent", &app[b"an app".len()..]].concat(), 7), "the app's signature on something else");
        assert!(!verifies(&[&app[..], b"\n"].concat(), 7), "something after the signature");
        // More than one read's worth.
        let mut big = signed(&vec![1; 600_000]);
        assert!(verifies(&big, 7));
        big[599_999] = 2;
        assert!(!verifies(&big, 7));
    }

    /// Releases already out carry these exact bytes: a change here needs a new [`MAGIC`].
    #[test]
    fn the_format_stays() {
        let hex: String = trailer(b"an app", &key(7)).iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(
            hex,
            "c7f4b586d80a56cb97e9a885f60a3587743e75055c3cbc4deba932b704634f3ecd65f0971d5a70ebad13c71862897cce10ee3dfec0dd2e509a8a19cc0ada3a04\
             7461736b626f6172642d7369672d310a"
        );
        assert_eq!(public_key("6kpsY+KcUgq+9VB7Ey7F+ZVHdq6+vnuSQh7qaRRG0iw=\n").unwrap(), key(7).public_key().as_ref());
        assert_eq!(public_key("not a key"), None);
        assert_eq!(public_key("AAAA"), None);
    }
}
