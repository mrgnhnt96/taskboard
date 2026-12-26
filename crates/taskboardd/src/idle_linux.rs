//! How long the owner has given no input on Linux, over D-Bus: GNOME's own count where there is one
//! (Mutter's idle monitor), else logind's idle hint, which the desktop sets once its session goes
//! idle. Neither (a plain container, a desktop that sets no hint) is unknown.

use std::time::{Duration, Instant};

use parking_lot::Mutex;
use zbus::blocking::{connection::Builder, Connection, Proxy};
use zbus::zvariant::OwnedObjectPath;

const TIMEOUT: Duration = Duration::from_secs(2);
/// The clock looks every 2 s; being away is counted in minutes, so the desktop is asked less often.
const EVERY: Duration = Duration::from_secs(20);

#[derive(Default)]
struct Asked {
    at: Option<Instant>,
    session: Option<Connection>,
    system: Option<Connection>,
}

static ASKED: Mutex<Asked> = Mutex::new(Asked { at: None, session: None, system: None });

/// Seconds since the last keyboard or mouse input. None when nothing here knows, and between two asks.
pub fn secs() -> Option<f64> {
    let mut asked = ASKED.lock();
    if asked.at.is_some_and(|t| t.elapsed() < EVERY) {
        return None;
    }
    asked.at = Some(Instant::now());
    ask(&mut asked.session, true, mutter).or_else(|| ask(&mut asked.system, false, logind))
}

/// `f` on the connection kept in `kept`, made anew when there's none or the last ask failed.
fn ask(kept: &mut Option<Connection>, session: bool, f: impl Fn(&Connection) -> zbus::Result<f64>) -> Option<f64> {
    if kept.is_none() {
        let bus = if session { Builder::session() } else { Builder::system() };
        *kept = bus.and_then(|b| b.method_timeout(TIMEOUT).build()).ok();
    }
    let got = f(kept.as_ref()?).ok();
    if got.is_none() {
        *kept = None;
    }
    got
}

fn mutter(bus: &Connection) -> zbus::Result<f64> {
    let p = Proxy::new(bus, "org.gnome.Mutter.IdleMonitor", "/org/gnome/Mutter/IdleMonitor/Core", "org.gnome.Mutter.IdleMonitor")?;
    let ms: u64 = p.call("GetIdletime", &())?;
    Ok(ms as f64 / 1000.0)
}

fn logind(bus: &Connection) -> zbus::Result<f64> {
    let manager = Proxy::new(bus, "org.freedesktop.login1", "/org/freedesktop/login1", "org.freedesktop.login1.Manager")?;
    // SAFETY: getuid has no preconditions and can't fail.
    let path: OwnedObjectPath = manager.call("GetUser", &(unsafe { libc::getuid() },))?;
    let user = Proxy::new(bus, "org.freedesktop.login1", path, "org.freedesktop.login1.User")?;
    Ok(hinted(user.get_property("IdleHint")?, user.get_property("IdleSinceHint")?, crate::util::now_ts()))
}

/// Seconds idle by logind's hint: since `since_us` (microseconds since 1970) while `idle`, else none.
fn hinted(idle: bool, since_us: u64, now: f64) -> f64 {
    if !idle || since_us == 0 {
        return 0.0;
    }
    (now - since_us as f64 / 1_000_000.0).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logind_counts_only_while_its_hint_is_set() {
        assert_eq!(hinted(true, 1_000_000_000, 1_600.0), 600.0);
        assert_eq!(hinted(false, 1_000_000_000, 1_600.0), 0.0, "the time it last changed, back in use");
        assert_eq!(hinted(true, 0, 1_600.0), 0.0);
        assert_eq!(hinted(true, 2_000_000_000, 1_600.0), 0.0, "the clock moved back");
    }
}
