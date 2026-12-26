//! Linux updates: only what we signed. Linux has no notarization or publisher signature to check a
//! new app by, as `updater.rs` does on the Mac and Windows, so each release carries a feed signed
//! with Taskboard's update key (ed25519). It names the version, the file, its size and sha256, and
//! the system it's for. The public key is compiled in from `TASKBOARD_UPDATE_PUBKEY`; a build
//! without one never updates.
//!
//! [`check`] is the only way from a downloaded feed to a [`Feed`] to act on. It refuses one that's
//! unsigned, signed with another key, changed, or for another system, and passes over a version
//! that isn't newer. [`Feed::accept`] then checks the downloaded file, before it's run or put in place.
//!
//! `docs/RELEASING.md` has the format and where the keys are.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))] // Only its tests run elsewhere.

mod signed;

use crate::updater::is_newer;
pub use signed::Feed;

/// The update key's public half, base64. None in a build made without it.
pub const KEY: Option<&str> = match option_env!("TASKBOARD_UPDATE_PUBKEY") {
    Some(key) if !key.is_empty() => Some(key),
    _ => None,
};

/// The update a feed offers this machine, or None when it isn't newer than `current`. Refused
/// unless `key` signed it and it's for this system.
pub fn check(feed: &str, key: Option<&str>, current: &str) -> Result<Option<Feed>, String> {
    check_for(std::env::consts::OS, std::env::consts::ARCH, feed, key, current)
}

fn check_for(system: &str, arch: &str, feed: &str, key: Option<&str>, current: &str) -> Result<Option<Feed>, String> {
    let feed = Feed::open(feed, key.ok_or("This build has no update key, so it can't check updates.")?)?;
    if (feed.system.as_str(), feed.arch.as_str()) != (system, arch) {
        return Err(format!("The update is for {} {}; this is {system} {arch}.", feed.system, feed.arch));
    }
    Ok(is_newer(&feed.version, current).then_some(feed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine;
    use base64::engine::general_purpose::STANDARD as BASE64;
    use ring::signature::{Ed25519KeyPair, KeyPair};
    use serde_json::{Value, json};
    use std::path::PathBuf;

    fn key(seed: u8) -> Ed25519KeyPair {
        Ed25519KeyPair::from_seed_unchecked(&[seed; 32]).unwrap()
    }

    fn public(key: &Ed25519KeyPair) -> String {
        BASE64.encode(key.public_key().as_ref())
    }

    /// A download with these bytes, in a file of its own.
    fn download(name: &str, bytes: &[u8]) -> PathBuf {
        let path = std::env::temp_dir().join(format!("taskboard-feed-{name}-{}", std::process::id()));
        std::fs::write(&path, bytes).unwrap();
        path
    }

    fn feed() -> Feed {
        // printf 'the new app' | shasum -a 256
        let sha256 = "8db16634afbe5aa693b640f1f04138f752b2fe98ab8747e1e7c1c32858341bc8".into();
        Feed { version: "1.1.0".into(), file: "Taskboard-1.1.0-linux-x86_64.AppImage".into(), size: 11, sha256, system: "linux".into(), arch: "x86_64".into() }
    }

    fn sign(feed: &Feed, key: &Ed25519KeyPair) -> String {
        feed.to_json(|m| key.sign(m).as_ref().to_vec()).unwrap()
    }

    /// As on a 64-bit Intel Linux machine running 1.0.0, trusting `key(7)`.
    fn check_here(text: &str) -> Result<Option<Feed>, String> {
        check_for("linux", "x86_64", text, Some(&public(&key(7))), "1.0.0")
    }

    #[test]
    fn a_newer_version_we_signed_is_an_update() {
        assert_eq!(check_here(&sign(&feed(), &key(7))), Ok(Some(feed())));
    }

    #[test]
    fn an_unsigned_feed_is_refused() {
        let mut v: Value = serde_json::from_str(&sign(&feed(), &key(7))).unwrap();
        v["signature"] = json!("");
        assert_eq!(check_here(&v.to_string()).unwrap_err(), "The update feed isn't signed.");
        v.as_object_mut().unwrap().remove("signature");
        assert_eq!(check_here(&v.to_string()).unwrap_err(), "The update feed isn't signed.");
    }

    #[test]
    fn a_feed_signed_with_another_key_is_refused() {
        let theirs = check_here(&sign(&feed(), &key(8))).unwrap_err();
        assert_eq!(theirs, "The update feed isn't signed with Taskboard's key.");
    }

    #[test]
    fn a_feed_changed_after_signing_is_refused() {
        let signed: Value = serde_json::from_str(&sign(&feed(), &key(7))).unwrap();
        let changes = [
            ("version", json!("1.2.0")),
            ("file", json!("Other.AppImage")),
            ("size", json!(12)),
            ("sha256", json!("ab".repeat(32))),
            ("system", json!("windows")),
            ("arch", json!("aarch64")),
        ];
        for (field, value) in changes {
            let mut v = signed.clone();
            v[field] = value;
            assert_eq!(check_here(&v.to_string()).unwrap_err(), "The update feed isn't signed with Taskboard's key.", "{field}");
        }
    }

    #[test]
    fn a_changed_file_is_refused() {
        let update = check_here(&sign(&feed(), &key(7))).unwrap().unwrap();
        for (name, bytes, ok) in [("same", &b"the new app"[..], true), ("changed", b"the bad app", false), ("longer", b"the new app and more", false)] {
            let file = download(name, bytes);
            assert_eq!(update.accept(&file).is_ok(), ok, "{name}");
            let _ = std::fs::remove_file(&file);
            assert!(update.accept(&file).is_err(), "one that isn't there");
        }
    }

    #[test]
    fn an_older_or_the_same_version_is_no_update() {
        for (version, newer) in [("0.9.0", false), ("1.0.0-beta.9", false), ("1.0.0", false), ("nonsense", false), ("1.0.1", true)] {
            let signed = sign(&Feed { version: version.into(), ..feed() }, &key(7));
            assert_eq!(check_here(&signed).unwrap().is_some(), newer, "{version}");
        }
    }

    #[test]
    fn a_feed_for_another_system_is_refused() {
        for (system, arch) in [("macos", "x86_64"), ("windows", "x86_64"), ("linux", "aarch64")] {
            let signed = sign(&Feed { system: system.into(), arch: arch.into(), ..feed() }, &key(7));
            assert_eq!(check_here(&signed).unwrap_err(), format!("The update is for {system} {arch}; this is linux x86_64."));
        }
    }

    #[test]
    fn a_build_without_a_key_takes_no_update() {
        assert!(check(&sign(&feed(), &key(7)), None, "1.0.0").is_err());
    }

    #[test]
    fn a_feed_never_names_a_path_or_a_second_line() {
        for file in ["../Taskboard", "/bin/sh", "a\nsha256=b", ".hidden", ""] {
            let bad = Feed { file: file.into(), ..feed() };
            assert!(bad.to_json(|m| key(7).sign(m).as_ref().to_vec()).is_err(), "{file:?} isn't signed");
            let signature = BASE64.encode(key(7).sign(bad.message().as_bytes()));
            let v = json!({"version": bad.version, "file": file, "size": bad.size, "sha256": bad.sha256, "system": "linux", "arch": "x86_64", "signature": signature});
            assert!(check_here(&v.to_string()).is_err(), "{file:?} is refused even when signed");
        }
    }
}
