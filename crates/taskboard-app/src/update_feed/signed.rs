//! The signed feed itself: its fields, the bytes the key signs, and reading it back. The release
//! tool (`packaging/release-tool`) compiles this same file, so what it signs is what the app
//! checks. Only std, ring, base64 and serde_json here: nothing of the app's.
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde_json::{Value, json};
use std::io::Read;
use std::path::Path;

/// What a feed says. Every field is signed.
#[derive(Clone, Debug, PartialEq)]
pub struct Feed {
    pub version: String,
    /// The file's name, as attached to the release.
    pub file: String,
    pub size: u64,
    /// Lowercase hex.
    pub sha256: String,
    /// `std::env::consts::OS` and `ARCH` of the machines it's for.
    pub system: String,
    pub arch: String,
}

impl Feed {
    /// The exact bytes the update key signs. A line can't hold another one: see [`Feed::sound`].
    pub fn message(&self) -> String {
        let Feed { version, file, size, sha256, system, arch } = self;
        format!("taskboard-update-v1\nversion={version}\nfile={file}\nsize={size}\nsha256={sha256}\nsystem={system}\narch={arch}\n")
    }

    /// The feed as published, with its signature (`sign` signs the message).
    #[allow(dead_code)] // The release tool's; the app only reads feeds.
    pub fn to_json(&self, sign: impl Fn(&[u8]) -> Vec<u8>) -> Result<String, String> {
        self.sound()?;
        let signature = BASE64.encode(sign(self.message().as_bytes()));
        let feed = json!({
            "version": self.version, "file": self.file, "size": self.size, "sha256": self.sha256,
            "system": self.system, "arch": self.arch, "signature": signature,
        });
        Ok(format!("{feed:#}\n"))
    }

    /// Reads a published feed, refused unless `key` (base64 of the raw 32 bytes) signed it.
    pub fn open(text: &str, key: &str) -> Result<Feed, String> {
        let v: Value = serde_json::from_str(text).map_err(|e| format!("The update feed didn't parse: {e}"))?;
        let field = |name: &str| v[name].as_str().map(str::to_string).ok_or(format!("The update feed has no {name}."));
        let signature = v["signature"].as_str().filter(|s| !s.is_empty()).ok_or("The update feed isn't signed.")?;
        let feed = Feed {
            version: field("version")?,
            file: field("file")?,
            size: v["size"].as_u64().ok_or("The update feed has no size.")?,
            sha256: field("sha256")?,
            system: field("system")?,
            arch: field("arch")?,
        };
        let key = BASE64.decode(key.trim()).map_err(|_| "The update key isn't base64.")?;
        let signature = BASE64.decode(signature).map_err(|_| "The update feed's signature isn't base64.")?;
        ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, key)
            .verify(feed.message().as_bytes(), &signature)
            .map_err(|_| "The update feed isn't signed with Taskboard's key.")?;
        feed.sound()?;
        Ok(feed)
    }

    /// Whether every field is one a feed may hold: the file a plain name (never a path), the sum a
    /// sha256, nothing with a line break in it.
    fn sound(&self) -> Result<(), String> {
        let plain = |s: &str| !s.is_empty() && !s.starts_with(['.', '-']) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
        for (name, value) in [("version", &self.version), ("file", &self.file), ("system", &self.system), ("arch", &self.arch)] {
            if !plain(value) {
                return Err(format!("The update feed's {name} can't be {value:?}."));
            }
        }
        if self.sha256.len() != 64 || !self.sha256.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            return Err("The update feed's sha256 isn't one.".into());
        }
        Ok(())
    }

    /// Refuses a file that isn't byte for byte the one the feed names.
    pub fn accept(&self, file: &Path) -> Result<(), String> {
        let (size, sha256) = measure(file).map_err(|e| format!("Couldn't read {}: {e}", file.display()))?;
        if (size, &sha256) != (self.size, &self.sha256) {
            return Err(format!("{} isn't the file Taskboard {} was signed with.", file.display(), self.version));
        }
        Ok(())
    }
}

/// A file's size and sha256.
pub fn measure(file: &Path) -> std::io::Result<(u64, String)> {
    let mut f = std::fs::File::open(file)?;
    let mut hash = ring::digest::Context::new(&ring::digest::SHA256);
    let mut buf = vec![0u8; 1 << 16];
    let mut size = 0;
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            return Ok((size, hash.finish().as_ref().iter().map(|b| format!("{b:02x}")).collect()));
        }
        size += n as u64;
        hash.update(&buf[..n]);
    }
}
