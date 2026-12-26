//! The Mac under the phones' listener: its name, network addresses, the macOS firewall, and word of
//! network changes. On Windows, the PC; on Linux, the computer.

#[cfg(unix)]
use std::ffi::CStr;
use std::io::{Error, ErrorKind};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream, UdpSocket};
#[cfg(unix)]
use std::os::fd::{AsRawFd, OwnedFd, RawFd};
use std::path::{Path, PathBuf};
use std::time::Duration;

#[cfg(unix)]
use crate::phone_listen::Poke;
use crate::phone_listen::{Ad, Advert, Machine, Network};

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::{name as computer_name, Routes};

/// What this computer is called where its owner reads it: at the start of a sentence, and in one.
pub const THIS_MAC: &str = if cfg!(windows) {
    "This PC"
} else if cfg!(target_os = "linux") {
    "This computer"
} else {
    "This Mac"
};
pub const HERE: &str = if cfg!(windows) {
    "this PC"
} else if cfg!(target_os = "linux") {
    "this computer"
} else {
    "this Mac"
};

/// A message about this Mac, which says PC on one, and computer on Linux.
pub fn here(text: &str) -> String {
    if cfg!(target_os = "macos") {
        return text.into();
    }
    let kind = HERE.trim_start_matches("this ");
    text.replace("This Mac", THIS_MAC).replace("this Mac", HERE).replace("your Mac", &format!("your {kind}")).replace("the Mac", &format!("the {kind}"))
}

/// Apple's own tool for the application firewall. Reading takes no admin rights.
#[cfg(unix)]
const FIREWALL: &str = "/usr/libexec/ApplicationFirewall/socketfilterfw";

/// The command inside the Mac app, which puts nothing on the PATH by itself.
#[cfg(unix)]
const TAILSCALE: &str = "/Applications/Tailscale.app/Contents/MacOS/Tailscale";
#[cfg(windows)]
const TAILSCALE: &str = r"C:\Program Files\Tailscale\tailscale.exe";

/// The real Mac.
pub struct ThisMac;

/// The interface is the computer's own Wi-Fi or Ethernet, not one a virtual machine added.
pub fn is_own(interface: &str) -> bool {
    if cfg!(windows) {
        let name = interface.to_lowercase();
        return !["vethernet", "virtualbox", "vmware"].iter().any(|v| name.contains(v));
    }
    // Linux's names: `enp3s0` and `wlp2s0`, or the kernel's own `eth0` and `wlan0`.
    interface.starts_with("en") || cfg!(target_os = "linux") && (interface.starts_with("wl") || interface.starts_with("eth"))
}

/// A command's output, or nothing when it failed or took too long.
#[cfg(unix)]
fn output(program: &str, args: &[&str]) -> String {
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    crate::proc::run(Path::new(program), &args, None, 5.0).ok().filter(|o| o.code == Some(0)).map(|o| o.stdout.trim().to_string()).unwrap_or_default()
}

impl Machine for ThisMac {
    fn name(&self) -> String {
        #[cfg(target_os = "linux")]
        let name = crate::machine::linux_name();
        #[cfg(all(unix, not(target_os = "linux")))]
        let name = output("/usr/sbin/scutil", &["--get", "ComputerName"]);
        #[cfg(windows)]
        let name = computer_name();
        if name.is_empty() { THIS_MAC.into() } else { name }
    }

    #[cfg(windows)]
    fn networks(&self) -> Vec<Network> {
        windows::networks()
    }

    #[cfg(unix)]
    fn networks(&self) -> Vec<Network> {
        let mut out = vec![];
        let mut first: *mut libc::ifaddrs = std::ptr::null_mut();
        // SAFETY: getifaddrs fills `first` with a list that stays valid until freeifaddrs.
        if unsafe { libc::getifaddrs(&mut first) } != 0 {
            return out;
        }
        let mut next = first;
        // SAFETY: `next` walks that list; null ends it.
        while let Some(a) = unsafe { next.as_ref() } {
            next = a.ifa_next;
            let flags = a.ifa_flags as i32;
            let up = flags & libc::IFF_UP != 0 && flags & libc::IFF_RUNNING != 0;
            // A tunnel (a VPN, Tailscale) isn't the network the Mac is on.
            if !up || flags & (libc::IFF_LOOPBACK | libc::IFF_POINTOPOINT) != 0 {
                continue;
            }
            // SAFETY: the address is null or a sockaddr of its family's size, and the name a C string.
            let (ip, name) = unsafe {
                let Some(family) = a.ifa_addr.as_ref().map(|s| s.sa_family as i32) else { continue };
                let ip: IpAddr = match family {
                    libc::AF_INET => u32::from_be((*(a.ifa_addr as *const libc::sockaddr_in)).sin_addr.s_addr).to_be_bytes().into(),
                    libc::AF_INET6 => (*(a.ifa_addr as *const libc::sockaddr_in6)).sin6_addr.s6_addr.into(),
                    _ => continue,
                };
                (ip, CStr::from_ptr(a.ifa_name))
            };
            // SAFETY: `name` is a C string.
            let index = unsafe { libc::if_nametoindex(name.as_ptr()) };
            out.push(Network { interface: name.to_string_lossy().into(), index, ip });
        }
        // SAFETY: the list getifaddrs gave, freed once.
        unsafe { libc::freeifaddrs(first) };
        out
    }

    fn main_address(&self) -> Option<IpAddr> {
        // Connecting a UDP socket only picks the route; nothing is sent. The address is a documentation one.
        let s = UdpSocket::bind("0.0.0.0:0").ok()?;
        s.connect("192.0.2.1:9").ok()?;
        s.local_addr().ok().map(|a| a.ip())
    }

    fn bind(&self, at: SocketAddr) -> std::io::Result<TcpListener> {
        // An app listening on every address doesn't stop this one from being bound, and would lose its
        // connections here to us.
        if at.port() != 0 && TcpStream::connect_timeout(&at, Duration::from_millis(300)).is_ok() {
            return Err(Error::from(ErrorKind::AddrInUse));
        }
        // Windows keeps ranges of ports back (for Hyper-V, say) and refuses them this way.
        TcpListener::bind(at).map_err(|e| if cfg!(windows) && e.kind() == ErrorKind::PermissionDenied { ErrorKind::AddrInUse.into() } else { e })
    }

    /// Windows asks the owner itself when the daemon first listens, and has no quick way to say what
    /// they answered.
    #[cfg(windows)]
    fn blocked(&self) -> bool {
        false
    }

    #[cfg(unix)]
    fn blocked(&self) -> bool {
        let global = output(FIREWALL, &["--getglobalstate"]);
        if !global.contains("State = 1") && !global.contains("State = 2") {
            return false;
        }
        let me = std::env::current_exe().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
        firewall_blocks(&global, &output(FIREWALL, &["--getblockall"]), &output(FIREWALL, &["--getappblocked", &me]))
    }

    fn advertise(&self, ad: &Advert) -> Result<Box<dyn Ad>, String> {
        crate::phone_bonjour::register(ad)
    }

    fn tailscale(&self) -> Option<PathBuf> {
        let app = Path::new(TAILSCALE);
        if app.is_file() { Some(app.into()) } else { crate::proc::which("tailscale") }
    }
}

/// Reads the firewall tool's answers. What it doesn't say clearly isn't taken for a block.
#[cfg(unix)]
fn firewall_blocks(global: &str, all: &str, app: &str) -> bool {
    if global.contains("State = 0") {
        return false;
    }
    let all = all.to_lowercase();
    let everything = global.contains("State = 2") || (all.contains("enabled") || all.contains("block all state = 1")) && !all.contains("disabled");
    everything || app.to_lowercase().lines().any(|l| l.contains("blocked") && !l.contains("not blocked"))
}

/// The kernel's messages about interfaces and addresses.
#[cfg(unix)]
pub struct Routes(Option<OwnedFd>);

#[cfg(unix)]
impl Routes {
    #[cfg(target_os = "macos")]
    pub fn open(_: &Poke) -> Routes {
        use std::os::fd::FromRawFd;
        // SAFETY: a new socket, owned by the OwnedFd from here on.
        unsafe {
            let fd = libc::socket(libc::PF_ROUTE, libc::SOCK_RAW, 0);
            if fd < 0 {
                return Routes(None);
            }
            libc::fcntl(fd, libc::F_SETFL, libc::O_NONBLOCK);
            libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC);
            Routes(Some(OwnedFd::from_raw_fd(fd)))
        }
    }

    #[cfg(not(target_os = "macos"))]
    pub fn open(_: &Poke) -> Routes {
        Routes(None)
    }

    /// -1, which `poll` skips, without a socket.
    pub fn fd(&self) -> RawFd {
        self.0.as_ref().map_or(-1, |f| f.as_raw_fd())
    }

    /// Reads what's waiting: whether an interface or an address changed.
    pub fn changed(&self) -> bool {
        // RTM_NEWADDR, RTM_DELADDR and RTM_IFINFO; the rest is about single routes, and constant.
        const OURS: [u8; 3] = [0xc, 0xd, 0xe];
        let Some(fd) = &self.0 else { return false };
        let (mut buf, mut ours) = ([0u8; 2048], false);
        loop {
            // SAFETY: reads at most the buffer's length into it.
            let n = unsafe { libc::recv(fd.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len(), 0) };
            if n < 0 {
                match Error::last_os_error().kind() {
                    ErrorKind::Interrupted => continue,
                    ErrorKind::WouldBlock => return ours,
                    // Messages were lost: one may have been ours.
                    _ => return true,
                }
            }
            if n < 4 {
                return ours;
            }
            ours |= OURS.contains(&buf[3]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn the_firewalls_answers() {
        let on = "Firewall is enabled. (State = 1)";
        let open = "Firewall has block all state set to disabled.";
        let fine = "Incoming connection to the application is permitted ";
        assert!(!firewall_blocks("Firewall is disabled. (State = 0)", "", "is blocked"));
        assert!(!firewall_blocks(on, open, fine));
        assert!(!firewall_blocks(on, open, "The application is not part of the firewall"));
        assert!(!firewall_blocks(on, "", ""));
        assert!(firewall_blocks(on, open, "Incoming connection to the application is blocked"));
        assert!(firewall_blocks(on, "Firewall has block all state set to enabled.", fine));
        assert!(firewall_blocks("Firewall is blocking all non-essential incoming connections. (State = 2)", open, fine));
    }

    #[test]
    fn a_port_another_app_has_on_every_address_is_taken() {
        let other = TcpListener::bind("0.0.0.0:0").unwrap();
        let port = other.local_addr().unwrap().port();
        let got = ThisMac.bind(SocketAddr::from(([127, 0, 0, 1], port)));
        assert_eq!(got.unwrap_err().kind(), ErrorKind::AddrInUse);
    }

    #[test]
    fn no_loopback_or_tunnel_among_the_networks() {
        for n in ThisMac.networks() {
            assert!(!n.ip.is_loopback() && !n.interface.starts_with("utun") && n.index > 0, "{n:?}");
        }
    }
}
