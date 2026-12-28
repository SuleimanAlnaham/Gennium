//! The signatures of extension packages and of new versions, checked by GnuTLS, which every program for GTK that speaks
//! HTTPS already brings along.
use std::ffi::{c_int, c_uint, c_void};

#[repr(C)]
struct Datum {
    data: *const u8,
    size: c_uint,
}

#[link(name = "gnutls")]
unsafe extern "C" {
    fn gnutls_pubkey_init(key: *mut *mut c_void) -> c_int;
    fn gnutls_pubkey_deinit(key: *mut c_void);
    fn gnutls_pubkey_import(key: *mut c_void, data: *const Datum, format: c_int) -> c_int;
    fn gnutls_pubkey_verify_data2(key: *mut c_void, how: c_int, flags: c_uint, data: *const Datum, signature: *const Datum) -> c_int;
}
const DER: c_int = 0; // GNUTLS_X509_FMT_DER
const RSA_SHA256: c_int = 6; // GNUTLS_SIGN_RSA_SHA256
const ECDSA_SHA256: c_int = 14; // GNUTLS_SIGN_ECDSA_SHA256

/// The text that was signed, in the form `signed` takes it.
pub fn whole(data: Vec<u8>) -> Vec<u8> {
    data
}

/// `signature` over `data` was made with the private half of `key`. `curve`: an elliptic curve instead of RSA; both with
/// SHA-256.
pub fn signed(key: &[u8], signature: &[u8], data: &[u8], curve: bool) -> bool {
    let d = |b: &[u8]| Datum { data: b.as_ptr(), size: b.len() as c_uint };
    if key.is_empty() || signature.is_empty() {
        return false;
    }
    let mut k = std::ptr::null_mut();
    // SAFETY: the texts outlive the calls, and the key is given back.
    unsafe {
        if gnutls_pubkey_init(&mut k) != 0 {
            return false;
        }
        let good = gnutls_pubkey_import(k, &d(key), DER) == 0 && gnutls_pubkey_verify_data2(k, if curve { ECDSA_SHA256 } else { RSA_SHA256 }, 0, &d(data), &d(signature)) >= 0;
        gnutls_pubkey_deinit(k);
        good
    }
}
