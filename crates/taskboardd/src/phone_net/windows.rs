//! The PC under the phones' listener: its name, its network addresses and word of their changes, from
//! Windows' IP helper.

use std::ffi::c_void;
use std::net::IpAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use windows_sys::Win32::Foundation::{ERROR_BUFFER_OVERFLOW, HANDLE};
use windows_sys::Win32::NetworkManagement::IpHelper::{
    CancelMibChangeNotify2, GetAdaptersAddresses, NotifyUnicastIpAddressChange, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST, IF_TYPE_ETHERNET_CSMACD,
    IF_TYPE_IEEE80211, IP_ADAPTER_ADDRESSES_LH, MIB_NOTIFICATION_TYPE, MIB_UNICASTIPADDRESS_ROW,
};
use windows_sys::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows_sys::Win32::Networking::WinSock::{IpDadStatePreferred, AF_INET, AF_INET6, AF_UNSPEC, SOCKADDR_IN, SOCKADDR_IN6, SOCKET_ADDRESS};
use windows_sys::Win32::System::SystemInformation::{ComputerNamePhysicalDnsHostname, GetComputerNameExW};

use crate::phone_listen::{Network, Poke};

/// The PC's name as Settings shows it, or nothing.
pub fn name() -> String {
    let mut buf = [0u16; 256];
    let mut len = buf.len() as u32;
    // SAFETY: writes at most `len` characters into the buffer, and its length back.
    let ok = unsafe { GetComputerNameExW(ComputerNamePhysicalDnsHostname, buf.as_mut_ptr(), &mut len) } != 0;
    if ok { String::from_utf16_lossy(&buf[..(len as usize).min(buf.len())]) } else { String::new() }
}

/// The addresses of the Ethernet and Wi-Fi adapters that are up. Loopback, tunnels and what VPNs and
/// Tailscale add are of other types: not the network the PC is on.
pub fn networks() -> Vec<Network> {
    let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
    let mut size = 16 * 1024u32;
    // An adapter added in between can make the size it asked for too small again.
    for _ in 0..4 {
        let mut buf = vec![0u64; (size as usize).div_ceil(8)];
        size = (buf.len() * 8) as u32;
        // SAFETY: the buffer is `size` bytes and aligned for the structures put in it.
        match unsafe { GetAdaptersAddresses(AF_UNSPEC as u32, flags, std::ptr::null(), buf.as_mut_ptr().cast(), &mut size) } {
            // SAFETY: it was just filled.
            0 => return unsafe { listed(&buf) },
            ERROR_BUFFER_OVERFLOW => {}
            _ => break,
        }
    }
    vec![]
}

/// # Safety
/// `buf` is one `GetAdaptersAddresses` filled.
unsafe fn listed(buf: &[u64]) -> Vec<Network> {
    let mut out = vec![];
    let mut next = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
    // SAFETY: `next` walks the list in `buf`, which outlives the loop; null ends it.
    while let Some(a) = unsafe { next.as_ref() } {
        next = a.Next;
        if a.OperStatus != IfOperStatusUp || !matches!(a.IfType, IF_TYPE_ETHERNET_CSMACD | IF_TYPE_IEEE80211) {
            continue;
        }
        // SAFETY: a wide C string in `buf`.
        let interface = unsafe { wide(a.FriendlyName) };
        // SAFETY: the union's other half only makes sure of its alignment.
        let v4_index = unsafe { a.Anonymous1.Anonymous.IfIndex };
        let mut each = a.FirstUnicastAddress;
        // SAFETY: a list in `buf` like the one above.
        while let Some(u) = unsafe { each.as_ref() } {
            each = u.Next;
            // One that isn't ready yet, or that another device has, can't be listened on.
            if u.DadState != IpDadStatePreferred {
                continue;
            }
            // SAFETY: a socket address in `buf`.
            let Some(ip) = (unsafe { address(&u.Address) }) else { continue };
            let index = if ip.is_ipv4() || a.Ipv6IfIndex == 0 { v4_index } else { a.Ipv6IfIndex };
            out.push(Network { interface: interface.clone(), index, ip });
        }
    }
    out
}

/// # Safety
/// `s` is null or a wide C string.
unsafe fn wide(s: *const u16) -> String {
    if s.is_null() {
        return String::new();
    }
    let mut n = 0;
    // SAFETY: the caller's word that a zero ends it.
    unsafe {
        while *s.add(n) != 0 {
            n += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(s, n))
    }
}

/// # Safety
/// `a` points at a socket address of its family's size, or at null.
unsafe fn address(a: &SOCKET_ADDRESS) -> Option<IpAddr> {
    // SAFETY: the caller's word.
    unsafe {
        match a.lpSockaddr.as_ref()?.sa_family {
            AF_INET => Some(IpAddr::from((*(a.lpSockaddr as *const SOCKADDR_IN)).sin_addr.S_un.S_addr.to_ne_bytes())),
            AF_INET6 => Some(IpAddr::from((*(a.lpSockaddr as *const SOCKADDR_IN6)).sin6_addr.u.Byte)),
            _ => None,
        }
    }
}

struct News {
    changed: AtomicBool,
    wake: Poke,
}

/// Word from Windows that an address came or went.
pub struct Routes {
    /// Null when Windows wouldn't give any.
    handle: HANDLE,
    /// Boxed so its address, which the callback has, stays put.
    news: Box<News>,
}

unsafe extern "system" fn address_changed(news: *const c_void, _: *const MIB_UNICASTIPADDRESS_ROW, _: MIB_NOTIFICATION_TYPE) {
    // SAFETY: the `news` of a live `Routes`: dropping one waits for its callbacks first.
    let news = unsafe { &*(news as *const News) };
    news.changed.store(true, Ordering::Release);
    news.wake.poke();
}

impl Routes {
    /// Pokes `wake` at each change.
    pub fn open(wake: &Poke) -> Routes {
        let news = Box::new(News { changed: AtomicBool::new(false), wake: wake.clone() });
        let mut handle: HANDLE = std::ptr::null_mut();
        // SAFETY: the context lives until the notice is cancelled, in `drop`.
        let e = unsafe { NotifyUnicastIpAddressChange(AF_UNSPEC, Some(address_changed), (&raw const *news).cast(), false, &mut handle) };
        Routes { handle: if e == 0 { handle } else { std::ptr::null_mut() }, news }
    }

    /// Whether an address changed since it was last asked.
    pub fn changed(&self) -> bool {
        self.news.changed.swap(false, Ordering::AcqRel)
    }

    /// Changes come in a burst, and an address takes a moment to be usable.
    pub fn settle(&self) {
        if self.changed() {
            std::thread::sleep(Duration::from_millis(500));
            self.changed();
            self.news.wake.wait(Duration::ZERO);
        }
    }
}

impl Drop for Routes {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            // SAFETY: a live notice, cancelled once. This returns when no callback is running.
            unsafe { CancelMibChangeNotify2(self.handle) };
        }
    }
}
