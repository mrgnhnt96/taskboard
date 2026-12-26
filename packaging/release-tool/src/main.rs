//! taskboard-release: Taskboard's update key, and the Linux feed and app it signs (docs/RELEASING.md).
//!
//!   taskboard-release keygen <secret.key>    make a key (mode 600, never over one that's there); prints the public half
//!   taskboard-release pubkey <secret.key>    print its public half
//!   taskboard-release feed <secret.key> <file> --version V --system linux --arch x86_64
//!                                            print the signed feed for a file
//!   taskboard-release verify <feed.json> <public key> <file>
//!                                            check a feed and its file the way the app does
//!   taskboard-release sign-app <secret.key> <executable>
//!                                            sign the Linux app, which the daemon knows it by; nothing
//!                                            may change the file afterwards
//!   taskboard-release verify-app <public key> <executable>
//!
//! It never prints a secret key.
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use ring::signature::{Ed25519KeyPair, KeyPair};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

/// The app's own code, so the two can't disagree on what's signed.
#[path = "../../../crates/taskboard-app/src/update_feed/signed.rs"]
mod signed;
use signed::Feed;

/// The daemon's own code, for the same reason.
#[path = "../../../crates/taskboardd/src/apporigin/signature.rs"]
mod signature;

const USAGE: &str = "usage: taskboard-release keygen KEY | pubkey KEY | feed KEY FILE --version V --system S --arch A | verify FEED PUBLIC_KEY FILE | sign-app KEY EXECUTABLE | verify-app PUBLIC_KEY EXECUTABLE";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args.iter().map(String::as_str).collect::<Vec<_>>()) {
        Ok(out) => println!("{}", out.trim_end()),
        Err(e) => {
            eprintln!("taskboard-release: {e}");
            std::process::exit(1);
        }
    }
}

fn run(args: &[&str]) -> Result<String, String> {
    match args {
        ["keygen", key] => keygen(Path::new(key)),
        ["pubkey", key] => Ok(public(&load(Path::new(key))?)),
        ["feed", key, file, "--version", version, "--system", system, "--arch", arch] => {
            let key = load(Path::new(key))?;
            let file = Path::new(file);
            let (size, sha256) = signed::measure(file).map_err(|e| format!("{}: {e}", file.display()))?;
            let name = file.file_name().and_then(|n| n.to_str()).ok_or("the file has no name")?;
            let feed = Feed { version: version.to_string(), file: name.into(), size, sha256, system: system.to_string(), arch: arch.to_string() };
            feed.to_json(|message| key.sign(message).as_ref().to_vec())
        }
        ["verify", feed, key, file] => {
            let text = std::fs::read_to_string(feed).map_err(|e| format!("{feed}: {e}"))?;
            let feed = Feed::open(&text, key)?;
            feed.accept(Path::new(file))?;
            Ok(format!("{} is Taskboard {} for {} {}, signed by {key}", feed.file, feed.version, feed.system, feed.arch))
        }
        ["sign-app", key, app] => sign_app(&load(Path::new(key))?, Path::new(app)),
        ["verify-app", key, app] => {
            let key = signature::public_key(key).ok_or("the public key isn't an ed25519 one")?;
            let mut file = std::fs::File::open(app).map_err(|e| format!("{app}: {e}"))?;
            match signature::verify(&mut file, &key).map_err(|e| format!("{app}: {e}"))? {
                true => Ok(format!("{app} is signed with this key")),
                false => Err(format!("{app} isn't signed with this key")),
            }
        }
        _ => Err(USAGE.into()),
    }
}

fn sign_app(key: &Ed25519KeyPair, app: &Path) -> Result<String, String> {
    let say = |e: std::io::Error| format!("{}: {e}", app.display());
    let mut file = std::fs::OpenOptions::new().read(true).append(true).open(app).map_err(say)?;
    if signature::read(&mut file).is_some() {
        return Err(format!("{} is signed already", app.display()));
    }
    let bytes = std::fs::read(app).map_err(say)?;
    file.write_all(&signature::trailer(&bytes, key)).map_err(say)?;
    Ok(format!("signed {}", app.display()))
}

fn public(key: &Ed25519KeyPair) -> String {
    BASE64.encode(key.public_key().as_ref())
}

fn keygen(path: &Path) -> Result<String, String> {
    let key = Ed25519KeyPair::generate_pkcs8(&ring::rand::SystemRandom::new()).map_err(|_| "couldn't make a key")?;
    // create_new: a key that's there is never written over.
    let file = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(path);
    let mut file = file.map_err(|e| format!("{}: {e}", path.display()))?;
    writeln!(file, "{}", BASE64.encode(key.as_ref())).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(public(&load(path)?))
}

fn load(path: &Path) -> Result<Ed25519KeyPair, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let der = BASE64.decode(text.trim()).map_err(|_| "the secret key isn't base64")?;
    Ed25519KeyPair::from_pkcs8(&der).map_err(|_| "the secret key isn't an ed25519 one".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_key_signs_a_feed_only_it_verifies() {
        let dir = std::env::temp_dir().join(format!("taskboard-release-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = |name: &str| dir.join(name).to_str().unwrap().to_string();
        let (key, other, file, feed) = (path("a.key"), path("b.key"), path("Taskboard.AppImage"), path("feed.json"));

        let public = run(&["keygen", &key]).unwrap();
        let mode = std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(&key).unwrap().permissions());
        assert_eq!(mode & 0o777, 0o600);
        assert_eq!(run(&["pubkey", &key]).unwrap(), public);
        let secret = std::fs::read_to_string(&key).unwrap();
        assert!(run(&["keygen", &key]).is_err(), "a key that's there stays");
        assert_eq!(std::fs::read_to_string(&key).unwrap(), secret);

        std::fs::write(&file, "the app").unwrap();
        let signed = run(&["feed", &key, &file, "--version", "1.1.0", "--system", "linux", "--arch", "x86_64"]).unwrap();
        std::fs::write(&feed, signed).unwrap();
        assert!(run(&["verify", &feed, &public, &file]).is_ok());
        let other = run(&["keygen", &other]).unwrap();
        assert!(run(&["verify", &feed, &other, &file]).is_err());
        std::fs::write(&file, "the bad").unwrap();
        assert!(run(&["verify", &feed, &public, &file]).is_err());

        assert!(run(&["verify-app", &public, &file]).is_err(), "not signed yet");
        run(&["sign-app", &key, &file]).unwrap();
        assert!(run(&["verify-app", &public, &file]).is_ok());
        assert!(run(&["verify-app", &other, &file]).is_err());
        assert!(run(&["sign-app", &key, &file]).is_err(), "twice would break the first");
        assert!(run(&["verify-app", &public, &file]).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
