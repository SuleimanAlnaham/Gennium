//! The signatures of extension packages and of new versions.
use objc2::rc::Retained;
use objc2_core_foundation::{CFDictionary, CFRetained, CFString, CFType};
use objc2_foundation::*;

#[link(name = "Security", kind = "framework")]
unsafe extern "C" {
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
}
