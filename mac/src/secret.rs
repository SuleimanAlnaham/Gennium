//! Encryption for the Google refresh token, and the signatures of extension packages.
//! The key is random and lives in the Keychain of the user, so a copy of the
//! data folder alone does not open it. DPAPI does the same on Windows.
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_core_foundation::{CFDictionary, CFRetained, CFString, CFType};
use objc2_foundation::*;
use std::ffi::c_void;

#[link(name = "Security", kind = "framework")]
unsafe extern "C" {
    static kSecClass: &'static CFString;
    static kSecClassGenericPassword: &'static CFString;
    static kSecAttrService: &'static CFString;
    static kSecAttrAccount: &'static CFString;
    static kSecValueData: &'static CFString;
    static kSecReturnData: &'static CFString;
    fn SecItemAdd(what: &CFDictionary, out: *mut *mut CFType) -> i32;
    fn SecItemCopyMatching(what: &CFDictionary, out: *mut *mut CFType) -> i32;
    static kSecAttrKeyType: &'static CFString;
    static kSecAttrKeyTypeRSA: &'static CFString;
    static kSecAttrKeyTypeECSECPrimeRandom: &'static CFString;
    static kSecAttrKeyClass: &'static CFString;
    static kSecAttrKeyClassPublic: &'static CFString;
    static kSecKeyAlgorithmRSASignatureMessagePKCS1v15SHA256: &'static CFString;
    static kSecKeyAlgorithmECDSASignatureMessageX962SHA256: &'static CFString;
    fn SecKeyCreateWithData(key: &NSData, about: &CFDictionary, e: *mut *mut CFType) -> *mut CFType;
    fn SecKeyVerifySignature(key: &CFType, how: &CFString, data: &NSData, signature: &NSData, e: *mut *mut CFType) -> u8;
}
unsafe extern "C" {
    fn arc4random_buf(to: *mut c_void, n: usize);
    #[allow(clippy::too_many_arguments)]
    fn CCCrypt(op: u32, alg: u32, options: u32, key: *const u8, key_len: usize, iv: *const u8, data: *const u8, len: usize, out: *mut u8, room: usize, moved: *mut usize) -> i32;
    fn CCHmac(alg: u32, key: *const u8, key_len: usize, data: *const u8, len: usize, out: *mut u8);
}

const HEAD: &[u8] = b"mdf1";

fn random<const N: usize>() -> [u8; N] {
    let mut b = [0; N];
    // SAFETY: the buffer is `N` bytes long.
    unsafe { arc4random_buf(b.as_mut_ptr() as _, N) };
    b
}

fn ask(extra: &[(&CFString, &AnyObject)]) -> Retained<NSDictionary<NSString, AnyObject>> {
    let ns = |s: &'static CFString| -> &'static NSString { unsafe { &*(s as *const CFString as *const NSString) } };
    // SAFETY: constants of the framework.
    unsafe {
        let (service, account) = (ns_string!("Gennium"), ns_string!("kunci-data"));
        let mut keys = vec![ns(kSecClass), ns(kSecAttrService), ns(kSecAttrAccount)];
        let mut values: Vec<&AnyObject> = vec![ns(kSecClassGenericPassword), service, account];
        for (k, v) in extra {
            keys.push(&*(*k as *const CFString as *const NSString));
            values.push(v);
        }
        NSDictionary::from_slices(&keys, &values)
    }
}

fn cf(d: &NSDictionary<NSString, AnyObject>) -> &CFDictionary {
    unsafe { &*(d as *const _ as *const CFDictionary) }
}

/// 32 bytes for encrypting and 32 for the seal. Made on first use.
fn key() -> Option<[u8; 64]> {
    let mut out: *mut CFType = std::ptr::null_mut();
    // SAFETY: the dictionaries hold what the functions ask for; what they return belongs to us.
    unsafe {
        let find = ask(&[(kSecReturnData, &NSNumber::new_bool(true))]);
        if SecItemCopyMatching(cf(&find), &mut out) == 0 && !out.is_null() {
            let d = CFRetained::from_raw(std::ptr::NonNull::new(out)?);
            return (*(&*d as *const CFType as *const NSData)).to_vec().try_into().ok();
        }
        let new: [u8; 64] = random();
        let data = NSData::with_bytes(&new);
        (SecItemAdd(cf(&ask(&[(kSecValueData, &data)])), std::ptr::null_mut()) == 0).then_some(new)
    }
}

/// AES-256 in CBC mode with padding.
fn aes(encrypt: bool, key: &[u8], iv: &[u8], data: &[u8]) -> Option<Vec<u8>> {
    let (mut out, mut n) = (vec![0; data.len() + 16], 0);
    // SAFETY: 32 bytes of key, 16 of vector, and room for one more block.
    let r = unsafe { CCCrypt(!encrypt as u32, 0, 1, key.as_ptr(), 32, iv.as_ptr(), data.as_ptr(), data.len(), out.as_mut_ptr(), out.len(), &mut n) };
    out.truncate(n);
    (r == 0).then_some(out)
}

fn stamp(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut out = [0; 32];
    // SAFETY: SHA-256 writes 32 bytes.
    unsafe { CCHmac(2, key.as_ptr(), key.len(), data.as_ptr(), data.len(), out.as_mut_ptr()) };
    out
}

fn seal(key: &[u8; 64], data: &[u8]) -> Option<Vec<u8>> {
    let iv: [u8; 16] = random();
    let mut out = [HEAD, &iv, &aes(true, &key[..32], &iv, data)?].concat();
    out.extend(stamp(&key[32..], &out));
    Some(out)
}

fn unseal(key: &[u8; 64], data: &[u8]) -> Option<Vec<u8>> {
    let (body, tag) = data.split_at_checked(data.len().checked_sub(32)?)?;
    let same = stamp(&key[32..], body).iter().zip(tag).fold(0, |d, (a, b)| d | a ^ b) == 0;
    let rest = body.strip_prefix(HEAD).filter(|r| same && r.len() >= 32)?;
    aes(false, &key[..32], &rest[..16], &rest[16..])
}

/// Encrypt data so that only this user on this Mac can open it.
pub fn protect(data: &[u8]) -> Option<Vec<u8>> {
    seal(&key()?, data)
}

/// Open data encrypted by `protect`.
pub fn unprotect(data: &[u8]) -> Option<Vec<u8>> {
    unseal(&key()?, data)
}

/// The key itself out of a "SubjectPublicKeyInfo": a sequence of the kind of key, and a string of bits.
fn bare(key: &[u8]) -> Option<&[u8]> {
    /// What an item holds, and what follows it.
    fn item(b: &[u8], tag: u8) -> Option<(&[u8], &[u8])> {
        let (t, b) = b.split_first()?;
        let (l, b) = b.split_first()?;
        let (size, b) = match l & 0x7f {
            n if *l < 0x80 => (n as usize, b),
            n @ 1..=4 => {
                let (l, b) = b.split_at_checked(n as usize)?;
                (l.iter().fold(0, |n, x| n << 8 | *x as usize), b)
            }
            _ => return None,
        };
        (*t == tag).then(|| b.split_at_checked(size)).flatten()
    }
    let (_, bits) = item(item(key, 0x30)?.0, 0x30)?;
    item(bits, 3)?.0.strip_prefix(&[0])
}

/// The text that was signed, in the form `signed` takes it.
pub fn whole(data: Vec<u8>) -> Retained<NSData> {
    NSData::from_vec(data)
}

/// `signature` over `data` was made with the private half of `key`. `curve`: an elliptic curve instead of RSA; both with
/// SHA-256.
pub fn signed(key: &[u8], signature: &[u8], data: &NSData, curve: bool) -> bool {
    let ns = |s: &'static CFString| -> &'static NSString { unsafe { &*(s as *const CFString as *const NSString) } };
    let Some(key) = bare(key) else { return false };
    // SAFETY: the dictionary holds what the function asks for; the key it returns belongs to us.
    unsafe {
        let (kind, how) = match curve {
            true => (kSecAttrKeyTypeECSECPrimeRandom, kSecKeyAlgorithmECDSASignatureMessageX962SHA256),
            false => (kSecAttrKeyTypeRSA, kSecKeyAlgorithmRSASignatureMessagePKCS1v15SHA256),
        };
        let about: Retained<NSDictionary<NSString, NSString>> = NSDictionary::from_slices(&[ns(kSecAttrKeyType), ns(kSecAttrKeyClass)], &[ns(kind), ns(kSecAttrKeyClassPublic)]);
        let key = SecKeyCreateWithData(&NSData::with_bytes(key), &*(&*about as *const _ as *const CFDictionary), std::ptr::null_mut());
        let Some(key) = std::ptr::NonNull::new(key) else { return false };
        let key = CFRetained::from_raw(key);
        SecKeyVerifySignature(&key, how, data, &NSData::with_bytes(signature), std::ptr::null_mut()) != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kunci_polos() {
        assert_eq!(bare(&[0x30, 9, 0x30, 2, 5, 0, 3, 3, 0, 7, 8]), Some(&[7u8, 8][..]));
        for bad in [&[][..], &[0x30], &[0x30, 0x84, 255, 255, 255, 255], &[0x30, 0x80], &[0x30, 9, 0x30, 2, 5, 0, 3, 200, 0], &[0x31, 0]] {
            assert!(bare(bad).is_none() && !signed(bad, b"", &NSData::new(), false));
        }
    }

    /// Without the Keychain, so that the test asks for nothing.
    #[test]
    fn kunci_dan_segel() {
        let k: [u8; 64] = random();
        for t in [&b""[..], b"rahasia", &[7; 1000]] {
            let s = seal(&k, t).unwrap();
            assert_eq!(unseal(&k, &s).as_deref(), Some(t));
            assert_ne!(s, seal(&k, t).unwrap());
            let mut bad = s.clone();
            bad[25] ^= 1;
            assert!(unseal(&k, &bad).is_none() && unseal(&random(), &s).is_none() && unseal(&k, &s[..20]).is_none());
        }
    }
}
