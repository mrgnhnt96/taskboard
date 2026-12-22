//! Tells the local network where this Mac's phone listener is, over Bonjour (docs/PHONE-API.md,
//! "Bonjour"), through mDNSResponder. A phone that has the Mac paired uses it to find a new address;
//! it still trusts only the certificate it pinned.

use crate::phone_listen::{Ad, Advert};

pub const SERVICE: &str = "_taskboard._tcp";

/// The TXT record: each `key=value` after its length.
fn txt(ad: &Advert) -> Vec<u8> {
    let entries = ["v=1".to_string(), format!("mac={}", ad.mac), format!("cert={}", ad.cert)];
    entries.iter().flat_map(|e| std::iter::once(e.len() as u8).chain(e.bytes())).collect()
}

#[cfg(not(target_os = "macos"))]
pub fn register(_: &Advert) -> Result<Box<dyn Ad>, String> {
    Err("only on a Mac".into())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_record_as_the_contract_has_it() {
        let ad = Advert { index: 1, port: 1, mac: "mac_1".into(), cert: "abc".into() };
        assert_eq!(txt(&ad), b"\x03v=1\x09mac=mac_1\x08cert=abc");
    }
}
