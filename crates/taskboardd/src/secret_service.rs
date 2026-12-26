//! The accounts' tokens on Linux: items in the Secret Service (`org.freedesktop.secrets` on the session
//! bus), which GNOME Keyring, KWallet and KeePassXC provide. Each is in the default keyring, found by
//! its `service` attribute, with the account in `account` (what `secret-tool` calls them too).
//! `accounts.rs` keeps them in the login Keychain on macOS and in Credential Manager on Windows, under
//! the same names.
//!
//! With no such service there is nowhere safe to keep a token: saving one fails and says what to
//! install. It is never written to a file instead. A locked keyring asks the owner to unlock it, in
//! its own window; after they turn that down, reads fail for a while rather than ask again each time.

use std::collections::HashMap;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use zbus::blocking::{connection::Builder, Connection, Proxy};
use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value};

const BUS: &str = "org.freedesktop.secrets";
const TIMEOUT: Duration = Duration::from_secs(10);
/// How long the owner has to answer the keyring's own window.
const PROMPT_TIMEOUT: Duration = Duration::from_secs(120);
/// How long reads leave a keyring alone that the owner didn't unlock.
const LEAVE_LOCKED: Duration = Duration::from_secs(600);

static TURNED_DOWN: Mutex<Option<Instant>> = Mutex::new(None);

/// A secret on the wire: session, parameters (none in a plain session), value, content type.
type Secret = (OwnedObjectPath, Vec<u8>, Vec<u8>, String);

enum Error {
    /// Nothing provides the Secret Service, or there's no session bus to find it on.
    Missing(String),
    /// The owner closed the keyring's window, or didn't answer it.
    Locked,
    Bus(zbus::Error),
}

impl From<zbus::Error> for Error {
    fn from(e: zbus::Error) -> Error {
        let missing = match &e {
            zbus::Error::MethodError(name, ..) => {
                ["org.freedesktop.DBus.Error.ServiceUnknown", "org.freedesktop.DBus.Error.NameHasNoOwner"].contains(&name.as_str())
                    || name.as_str().starts_with("org.freedesktop.DBus.Error.Spawn")
            }
            zbus::Error::FDO(f) => matches!(**f, zbus::fdo::Error::ServiceUnknown(_) | zbus::fdo::Error::NameHasNoOwner(_)),
            _ => false,
        };
        if missing {
            Error::Missing(e.to_string())
        } else {
            Error::Bus(e)
        }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Missing(why) => {
                write!(f, "There's no keyring to keep tokens in: install and unlock one, such as GNOME Keyring, KWallet or KeePassXC, then try again ({why})")
            }
            Error::Locked => write!(f, "The keyring is locked: unlock it, then try again"),
            Error::Bus(e) => write!(f, "The keyring didn't answer: {e}"),
        }
    }
}

type R<T> = Result<T, Error>;

/// The item's account and secret, None when there's no such item, or no keyring at all to have one.
pub fn read(service: &str) -> Result<Option<(String, String)>, String> {
    if TURNED_DOWN.lock().is_some_and(|at| at.elapsed() < LEAVE_LOCKED) {
        return Err(Error::Locked.to_string());
    }
    match Keyring::open().and_then(|k| k.read(service)) {
        Ok(found) => Ok(found),
        Err(Error::Missing(_)) => Ok(None),
        Err(e) => {
            if matches!(e, Error::Locked) {
                *TURNED_DOWN.lock() = Some(Instant::now());
            }
            Err(e.to_string())
        }
    }
}

/// Saves `secret` under `service`, in place of one already there.
pub fn set(service: &str, account: &str, secret: &str) -> Result<(), String> {
    Keyring::open().and_then(|k| k.set(service, account, secret)).map_err(|e| e.to_string())?;
    *TURNED_DOWN.lock() = None;
    Ok(())
}

pub fn delete(service: &str) {
    let _ = Keyring::open().and_then(|k| k.delete(&k.items(service)?));
}

struct Keyring {
    bus: Connection,
    session: OwnedObjectPath,
}

impl Keyring {
    fn open() -> R<Keyring> {
        let bus = Builder::session().and_then(|b| b.method_timeout(TIMEOUT).build()).map_err(|e| Error::Missing(format!("no session bus: {e}")))?;
        let (_, session): (OwnedValue, OwnedObjectPath) = secrets(&bus)?.call("OpenSession", &("plain", Value::from("")))?;
        Ok(Keyring { bus, session })
    }

    fn read(&self, service: &str) -> R<Option<(String, String)>> {
        let Some(item) = self.items(service)?.into_iter().next() else { return Ok(None) };
        let item = self.proxy(&item, "org.freedesktop.Secret.Item")?;
        let (_, _, value, _): Secret = item.call("GetSecret", &(&self.session,))?;
        let mut attributes: HashMap<String, String> = item.get_property("Attributes")?;
        let secret = String::from_utf8_lossy(&value).trim().to_string();
        Ok((!secret.is_empty()).then(|| (attributes.remove("account").unwrap_or_default(), secret)))
    }

    /// The service replaces only an item with the very same attributes, so one saved for another
    /// account is removed once the new one is in.
    fn set(&self, service: &str, account: &str, secret: &str) -> R<()> {
        let before = self.items(service)?;
        let collection = self.collection()?;
        self.unlock(vec![collection.clone()])?;
        let attributes = HashMap::from([("service".to_string(), service.to_string()), ("account".to_string(), account.to_string())]);
        let props: HashMap<&str, Value<'_>> =
            HashMap::from([("org.freedesktop.Secret.Item.Label", Value::from(service.to_string())), ("org.freedesktop.Secret.Item.Attributes", Value::from(attributes))]);
        let secret: (&ObjectPath<'_>, &[u8], &[u8], &str) = (&self.session, &[], secret.as_bytes(), "text/plain");
        let (made, prompt): (OwnedObjectPath, OwnedObjectPath) = self.proxy(&collection, "org.freedesktop.Secret.Collection")?.call("CreateItem", &(props, secret, true))?;
        let made = self.answered(&prompt, made)?;
        self.delete(&before.into_iter().filter(|i| *i != made).collect::<Vec<_>>())
    }

    fn delete(&self, items: &[OwnedObjectPath]) -> R<()> {
        for item in items {
            let prompt: OwnedObjectPath = self.proxy(item, "org.freedesktop.Secret.Item")?.call("Delete", &())?;
            self.answer(&prompt)?;
        }
        Ok(())
    }

    /// The items saved under `service`, unlocked.
    fn items(&self, service: &str) -> R<Vec<OwnedObjectPath>> {
        let (mut open, locked): (Vec<OwnedObjectPath>, Vec<OwnedObjectPath>) = secrets(&self.bus)?.call("SearchItems", &(HashMap::from([("service", service)]),))?;
        if !locked.is_empty() {
            self.unlock(locked.clone())?;
            open.extend(locked);
        }
        Ok(open)
    }

    /// The default keyring, made when there is none (the service asks the owner for a password).
    fn collection(&self) -> R<OwnedObjectPath> {
        let s = secrets(&self.bus)?;
        let c: OwnedObjectPath = s.call("ReadAlias", &("default",))?;
        if c.as_str() != "/" {
            return Ok(c);
        }
        let props: HashMap<&str, Value<'_>> = HashMap::from([("org.freedesktop.Secret.Collection.Label", Value::from("Default"))]);
        let (made, prompt): (OwnedObjectPath, OwnedObjectPath) = s.call("CreateCollection", &(props, "default"))?;
        self.answered(&prompt, made)
    }

    fn unlock(&self, objects: Vec<OwnedObjectPath>) -> R<()> {
        let (_, prompt): (Vec<OwnedObjectPath>, OwnedObjectPath) = secrets(&self.bus)?.call("Unlock", &(objects,))?;
        self.answer(&prompt).map(drop)
    }

    /// What a call made: `made`, or, when it needed a prompt first, the prompt's result.
    fn answered(&self, prompt: &OwnedObjectPath, made: OwnedObjectPath) -> R<OwnedObjectPath> {
        match self.answer(prompt)? {
            Some(v) => OwnedObjectPath::try_from(v).map_err(|e| Error::Bus(e.into())),
            None => Ok(made),
        }
    }

    /// Shows a prompt the service returned (`/`: none needed) and waits for the owner; its result.
    fn answer(&self, prompt: &OwnedObjectPath) -> R<Option<OwnedValue>> {
        if prompt.as_str() == "/" {
            return Ok(None);
        }
        let p = self.proxy(prompt, "org.freedesktop.Secret.Prompt")?;
        let mut done = p.receive_signal("Completed")?;
        let (tx, rx) = mpsc::channel();
        // Ends with the signal, which `Dismiss` brings about too.
        let _ = std::thread::Builder::new().name("keyring-prompt".into()).spawn(move || {
            let _ = tx.send(done.next().and_then(|m| m.body().deserialize::<(bool, OwnedValue)>().ok()));
        });
        p.call::<_, _, ()>("Prompt", &("",))?;
        match rx.recv_timeout(PROMPT_TIMEOUT) {
            Ok(Some((false, result))) => Ok(Some(result)),
            Ok(_) => Err(Error::Locked),
            Err(_) => {
                let _ = p.call::<_, _, ()>("Dismiss", &());
                Err(Error::Locked)
            }
        }
    }

    fn proxy<'a>(&'a self, path: &'a OwnedObjectPath, interface: &'static str) -> R<Proxy<'a>> {
        Ok(Proxy::new(&self.bus, BUS, path, interface)?)
    }
}

fn secrets(bus: &Connection) -> R<Proxy<'_>> {
    Ok(Proxy::new(bus, BUS, "/org/freedesktop/secrets", "org.freedesktop.Secret.Service")?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_keyring_says_what_to_install() {
        let e = Error::Missing("x".into()).to_string();
        assert!(e.contains("no keyring") && e.contains("GNOME Keyring"), "{e}");
    }

    /// Needs an unlocked keyring on the session bus: `TASKBOARD_TEST_KEYRING=1` (the Linux workflow
    /// starts GNOME Keyring for it).
    #[test]
    fn a_token_round_trips_through_the_keyring() {
        if std::env::var_os("TASKBOARD_TEST_KEYRING").is_none() {
            return;
        }
        let service = format!("com.mrgnhnt.taskboard.test.{}", std::process::id());
        assert_eq!(read(&service).unwrap(), None);
        set(&service, "ada", "one").unwrap();
        assert_eq!(read(&service).unwrap(), Some(("ada".into(), "one".into())));
        set(&service, "ada", "two").unwrap();
        set(&service, "grace", "three").unwrap();
        assert_eq!(read(&service).unwrap(), Some(("grace".into(), "three".into())), "replaced, whoever it was for");
        delete(&service);
        assert_eq!(read(&service).unwrap(), None);
    }
}
