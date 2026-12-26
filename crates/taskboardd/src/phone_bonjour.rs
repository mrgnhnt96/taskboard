//! Tells the local network where this Mac's phone listener is, over Bonjour (docs/PHONE-API.md,
//! "Bonjour"), through mDNSResponder, or on Windows its own DNS client. A phone that has the Mac paired uses it to find a new address;
//! it still trusts only the certificate it pinned.

use crate::phone_listen::{Ad, Advert};

pub const SERVICE: &str = "_taskboard._tcp";

/// What the TXT record says.
#[cfg(any(test, target_os = "macos", windows))]
fn entries(ad: &Advert) -> [(&'static str, String); 3] {
    [("v", "1".into()), ("mac", ad.mac.clone()), ("cert", ad.cert.clone())]
}

/// The TXT record: each `key=value` after its length.
#[cfg(any(test, target_os = "macos"))]
fn txt(ad: &Advert) -> Vec<u8> {
    let entries = entries(ad).map(|(k, v)| format!("{k}={v}"));
    entries.iter().flat_map(|e| std::iter::once(e.len() as u8).chain(e.bytes())).collect()
}

#[cfg(not(any(target_os = "macos", windows)))]
pub fn register(_: &Advert) -> Result<Box<dyn Ad>, String> {
    Err("only on a Mac or a PC".into())
}

#[cfg(windows)]
pub fn register(ad: &Advert) -> Result<Box<dyn Ad>, String> {
    pc::Live::new(ad).map(|l| Box::new(l) as Box<dyn Ad>)
}

#[cfg(target_os = "macos")]
pub fn register(ad: &Advert) -> Result<Box<dyn Ad>, String> {
    mac::Live::new(ad).map(|l| Box::new(l) as Box<dyn Ad>)
}

#[cfg(target_os = "macos")]
mod mac {
    use super::*;
    use std::ffi::{c_char, c_void, CString};
    use std::os::fd::RawFd;
    use std::sync::atomic::{AtomicI32, Ordering};

    type Ref = *mut c_void;
    type Reply = extern "C" fn(Ref, u32, i32, *const c_char, *const c_char, *const c_char, *mut c_void);

    // dns_sd.h, in libSystem.
    extern "C" {
        fn DNSServiceRegister(
            sd: *mut Ref,
            flags: u32,
            interface: u32,
            name: *const c_char,
            kind: *const c_char,
            domain: *const c_char,
            host: *const c_char,
            port: u16,
            txt_len: u16,
            txt: *const c_void,
            reply: Reply,
            context: *mut c_void,
        ) -> i32;
        fn DNSServiceRefSockFD(sd: Ref) -> RawFd;
        fn DNSServiceProcessResult(sd: Ref) -> i32;
        fn DNSServiceRefDeallocate(sd: Ref);
    }

    /// One registration, withdrawn on drop.
    pub struct Live {
        sd: Ref,
        /// The last error the callback was given; boxed so its address stays put.
        error: Box<AtomicI32>,
    }

    // SAFETY: the reference isn't tied to a thread, and `&mut self` keeps its calls apart.
    unsafe impl Send for Live {}

    extern "C" fn replied(_: Ref, _: u32, error: i32, _: *const c_char, _: *const c_char, _: *const c_char, context: *mut c_void) {
        // SAFETY: `context` is the `error` of the `Live` whose results are being processed.
        unsafe { &*(context as *const AtomicI32) }.store(error, Ordering::Relaxed);
    }

    impl Live {
        pub fn new(ad: &Advert) -> Result<Live, String> {
            let c = |s: &str| CString::new(s).map_err(|e| e.to_string());
            let (name, kind, domain, txt) = (c(&ad.mac)?, c(SERVICE)?, c("local.")?, txt(ad));
            let mut live = Live { sd: std::ptr::null_mut(), error: Box::new(AtomicI32::new(0)) };
            let context = &*live.error as *const AtomicI32 as *mut c_void;
            // SAFETY: the strings and record outlive the call, which copies them; the context lives as
            // long as the registration.
            let e = unsafe {
                DNSServiceRegister(
                    &mut live.sd,
                    0,
                    ad.index,
                    name.as_ptr(),
                    kind.as_ptr(),
                    domain.as_ptr(),
                    std::ptr::null(),
                    ad.port.to_be(),
                    txt.len() as u16,
                    txt.as_ptr().cast(),
                    replied,
                    context,
                )
            };
            if e == 0 { Ok(live) } else { Err(format!("registering failed ({e})")) }
        }
    }

    impl Ad for Live {
        fn fd(&self) -> RawFd {
            // SAFETY: a live registration.
            unsafe { DNSServiceRefSockFD(self.sd) }
        }

        fn check(&mut self) -> Result<(), String> {
            loop {
                let mut p = libc::pollfd { fd: self.fd(), events: libc::POLLIN, revents: 0 };
                // SAFETY: one live pollfd, no waiting.
                if unsafe { libc::poll(&mut p, 1, 0) } <= 0 {
                    break;
                }
                // SAFETY: a live registration with something to read, so this doesn't block.
                let e = unsafe { DNSServiceProcessResult(self.sd) };
                if e != 0 {
                    return Err(format!("the connection to it ended ({e})"));
                }
            }
            match self.error.load(Ordering::Relaxed) {
                0 => Ok(()),
                e => Err(format!("it refused ({e})")),
            }
        }
    }

    impl Drop for Live {
        fn drop(&mut self) {
            if !self.sd.is_null() {
                // SAFETY: deallocated once.
                unsafe { DNSServiceRefDeallocate(self.sd) }
            }
        }
    }
}

#[cfg(windows)]
mod pc {
    use super::*;
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicU32, Ordering};

    use windows_sys::Win32::Foundation::DNS_REQUEST_PENDING;
    use windows_sys::Win32::NetworkManagement::Dns::{
        DnsServiceConstructInstance, DnsServiceDeRegister, DnsServiceFreeInstance, DnsServiceRegister, DNS_QUERY_REQUEST_VERSION1, DNS_SERVICE_INSTANCE, DNS_SERVICE_REGISTER_REQUEST,
    };

    /// What Windows holds on to while it registers, and again while it withdraws.
    struct Asked {
        request: DNS_SERVICE_REGISTER_REQUEST,
        /// The last error the callback was given.
        error: AtomicU32,
    }

    /// One registration, withdrawn on drop. Withdrawing goes on after that, and Windows never says when
    /// it's done with the request, so the request is never freed: a few hundred bytes, each time the
    /// network changes.
    pub struct Live(&'static Asked);

    // SAFETY: Windows' calls aren't tied to a thread, the request doesn't change once it's made, and
    // `error` is atomic.
    unsafe impl Send for Live {}

    unsafe extern "system" fn replied(status: u32, asked: *const c_void, instance: *const DNS_SERVICE_INSTANCE) {
        // SAFETY: `asked` is a leaked `Asked`, and the instance a copy that's ours to free.
        unsafe {
            (*(asked as *const Asked)).error.store(status, Ordering::Relaxed);
            if !instance.is_null() {
                DnsServiceFreeInstance(instance);
            }
        }
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }

    impl Live {
        pub fn new(ad: &Advert) -> Result<Live, String> {
            let host = crate::phone_net::computer_name();
            if host.is_empty() {
                return Err("this PC has no name".into());
            }
            let (name, host) = (wide(&format!("{}.{SERVICE}.local", ad.mac)), wide(&format!("{host}.local")));
            let (keys, values): (Vec<_>, Vec<_>) = entries(ad).iter().map(|(k, v)| (wide(k), wide(v))).unzip();
            let each = |all: &[Vec<u16>]| all.iter().map(|s| s.as_ptr()).collect::<Vec<_>>();
            let (key_list, value_list) = (each(&keys), each(&values));
            // SAFETY: every string and list outlives the call, which copies them. Without addresses it
            // answers with the PC's own.
            let instance = unsafe {
                DnsServiceConstructInstance(name.as_ptr(), host.as_ptr(), std::ptr::null(), std::ptr::null(), ad.port, 0, 0, keys.len() as u32, key_list.as_ptr(), value_list.as_ptr())
            };
            if instance.is_null() {
                return Err(format!("describing it failed ({})", std::io::Error::last_os_error()));
            }
            let request = DNS_SERVICE_REGISTER_REQUEST {
                Version: DNS_QUERY_REQUEST_VERSION1,
                InterfaceIndex: ad.index,
                pServiceInstance: instance,
                pRegisterCompletionCallback: Some(replied),
                ..Default::default()
            };
            let asked = Box::into_raw(Box::new(Asked { request, error: AtomicU32::new(0) }));
            // SAFETY: a new allocation nothing else knows of yet, given itself as the callback's context.
            let e = unsafe {
                (*asked).request.pQueryContext = asked.cast();
                DnsServiceRegister(&raw const (*asked).request, std::ptr::null_mut())
            };
            if e == DNS_REQUEST_PENDING as u32 {
                // SAFETY: never freed from here on.
                return Ok(Live(unsafe { &*asked }));
            }
            // SAFETY: nothing was started, so both are still only ours.
            unsafe {
                DnsServiceFreeInstance(instance);
                drop(Box::from_raw(asked));
            }
            Err(format!("registering failed ({e})"))
        }
    }

    impl Ad for Live {
        fn check(&mut self) -> Result<(), String> {
            match self.0.error.load(Ordering::Relaxed) {
                0 => Ok(()),
                e => Err(format!("it refused ({e})")),
            }
        }
    }

    impl Drop for Live {
        fn drop(&mut self) {
            // SAFETY: the request it was registered with, which stays there.
            unsafe { DnsServiceDeRegister(&self.0.request, std::ptr::null_mut()) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_record_as_the_contract_has_it() {
        let ad = Advert { index: 1, port: 1, mac: "mac_1".into(), cert: "abc".into() };
        assert_eq!(txt(&ad), b"\x03v=1\x09mac=mac_1\x08cert=abc");
    }
}
