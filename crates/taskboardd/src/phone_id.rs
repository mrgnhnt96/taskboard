//! Who this Mac is to its phones: the Mac id and the one self-signed certificate its phone listener
//! serves, made once and kept in the data folder. Phones save both when they pair, so losing either
//! makes both again and every phone has to pair again.

use std::path::PathBuf;
use std::sync::Arc;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::ServerConfig;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::phone_net::THIS_MAC;
use crate::app::App;
use crate::phone_sign::{b64, fresh_id};

/// The file, beside the app's token: the folder is this user's alone and the hooks keep agents out of it.
const FILE: &str = "phone-identity";
const MAC_PREFIX: &str = "mac_";

pub struct Identity {
    pub mac: String,
    /// The SHA-256 of the certificate, base64url: what the phones pin.
    pub fingerprint: String,
    pub tls: Arc<ServerConfig>,
}

#[derive(Serialize, Deserialize)]
struct Saved {
    mac: String,
    /// DER, base64.
    cert: String,
    /// PKCS#8, base64.
    key: String,
}

pub fn path(app: &App) -> PathBuf {
    app.cfg.data.join(crate::apptoken::DIR).join(FILE)
}

/// The saved identity, or a new one when there's none or it can't be used. A file that's there but
/// can't be read is an error instead: it may be fine a moment later, and a new one unpairs every phone.
pub fn load(app: &App) -> Result<Identity, String> {
    let path = path(app);
    match std::fs::read_to_string(&path) {
        Ok(text) => match serde_json::from_str::<Saved>(&text).map_err(|e| e.to_string()).and_then(|s| open(&s)) {
            Ok(id) => return Ok(id),
            Err(e) => app.info(format!("phones: this Mac's phone identity can't be used ({e}); making a new one, so phones have to pair again")),
        },
        Err(e) if e.kind() == std::io::ErrorKind::InvalidData => app.info("phones: this Mac's phone identity isn't text; making a new one, so phones have to pair again"),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("{THIS_MAC}'s certificate for phones can't be read: {e}.")),
    }
    let saved = make().map_err(|e| format!("{THIS_MAC}'s certificate for phones can't be made: {e}."))?;
    let id = open(&saved).map_err(|e| format!("{THIS_MAC}'s certificate for phones can't be made: {e}."))?;
    // The phones first: one left behind would look paired and never get in.
    crate::phones::forget_all(app).map_err(|e| e.message)?;
    let text = serde_json::to_string(&saved).map_err(|e| e.to_string())?;
    crate::apptoken::write(&path, &text).map_err(|e| format!("{THIS_MAC}'s certificate for phones can't be saved: {e}."))?;
    app.info(format!("phones: made this Mac's phone identity, {}", id.mac));
    Ok(id)
}

fn make() -> Result<Saved, rcgen::Error> {
    let key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256)?;
    let mut params = rcgen::CertificateParams::new(vec![])?;
    params.distinguished_name = rcgen::DistinguishedName::new();
    params.distinguished_name.push(rcgen::DnType::CommonName, "Taskboard");
    // Phones compare the bytes and never the dates, so the certificate doesn't run out.
    params.not_before = rcgen::date_time_ymd(2020, 1, 1);
    params.not_after = rcgen::date_time_ymd(2120, 1, 1);
    let cert = params.self_signed(&key)?;
    Ok(Saved { mac: fresh_id(MAC_PREFIX), cert: STANDARD.encode(cert.der()), key: STANDARD.encode(key.serialize_der()) })
}

fn open(s: &Saved) -> Result<Identity, String> {
    let tail = s.mac.strip_prefix(MAC_PREFIX).unwrap_or("");
    if tail.len() != 12 || !tail.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err("no Mac id".into());
    }
    let cert = STANDARD.decode(&s.cert).map_err(|_| "no certificate")?;
    let key = STANDARD.decode(&s.key).map_err(|_| "no key")?;
    let fingerprint = b64(&Sha256::digest(&cert));
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    // Checks that the key is the certificate's, too.
    let mut tls = ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])
        .and_then(|b| b.with_no_client_auth().with_single_cert(vec![CertificateDer::from(cert)], PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key))))
        .map_err(|e| e.to_string())?;
    tls.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(Identity { mac: s.mac.clone(), fingerprint, tls: Arc::new(tls) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::p;

    fn board() -> (Arc<App>, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        (App::for_tests(Config::for_tests(dir.path())), dir)
    }

    fn paired(app: &App) -> i64 {
        app.db.count("SELECT COUNT(*) FROM phones", p![]).unwrap()
    }

    fn pair_one(app: &App) {
        app.db.x("INSERT INTO phones(id, name, request_key, request_key_type, face_key, face_key_type, alerts, paired_at) VALUES ('ph_1', 'a', 'r', 'software', 'f', 'software', '{}', '')", p![]).unwrap();
    }

    #[test]
    fn made_once_and_kept_for_this_user_only() {
        let (app, _d) = board();
        let first = load(&app).unwrap();
        pair_one(&app);
        let again = load(&app).unwrap();
        assert_eq!((&first.mac, &first.fingerprint), (&again.mac, &again.fingerprint));
        assert_eq!(first.fingerprint.len(), 43);
        assert_eq!(paired(&app), 1);
        #[cfg(unix)]
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(path(&app)).unwrap().permissions()) & 0o777, 0o600);
    }

    #[test]
    fn a_lost_or_broken_identity_is_made_again_without_the_phones() {
        let (app, _d) = board();
        let first = load(&app).unwrap();
        let other: Saved = serde_json::from_value(serde_json::to_value(make().unwrap()).unwrap()).unwrap();
        let mut mixed: Saved = serde_json::from_str(&std::fs::read_to_string(path(&app)).unwrap()).unwrap();
        mixed.key = other.key;
        for broken in [None, Some("not json".to_string()), Some(serde_json::to_string(&mixed).unwrap())] {
            pair_one(&app);
            match &broken {
                Some(text) => std::fs::write(path(&app), text).unwrap(),
                None => std::fs::remove_file(path(&app)).unwrap(),
            }
            let next = load(&app).unwrap();
            assert_ne!(next.mac, first.mac, "{broken:?}");
            assert_ne!(next.fingerprint, first.fingerprint, "{broken:?}");
            assert_eq!(paired(&app), 0, "{broken:?}");
        }
    }

    #[test]
    fn an_identity_that_cant_be_read_unpairs_nobody() {
        let (app, _d) = board();
        std::fs::create_dir_all(path(&app)).unwrap();
        pair_one(&app);
        assert!(load(&app).err().unwrap().contains("can't be read"));
        assert_eq!(paired(&app), 1);
    }
}
