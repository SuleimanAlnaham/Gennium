//! Random bytes from the kernel, and SHA-256 from GLib.
use gtk4::glib;

/// Zero is success, as with NTSTATUS.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct NTSTATUS(pub i32);

impl NTSTATUS {
    pub fn is_ok(self) -> bool {
        self.0 >= 0
    }
}

#[derive(Clone, Copy)]
pub struct BCRYPT_FLAGS(pub u32);
pub const BCRYPT_USE_SYSTEM_PREFERRED_RNG: BCRYPT_FLAGS = BCRYPT_FLAGS(2);
#[derive(Clone, Copy)]
pub struct BCRYPT_ALG_HANDLE(pub usize);
pub const BCRYPT_SHA256_ALG_HANDLE: BCRYPT_ALG_HANDLE = BCRYPT_ALG_HANDLE(0x41);

pub unsafe fn BCryptGenRandom(_alg: Option<BCRYPT_ALG_HANDLE>, to: &mut [u8], _flags: BCRYPT_FLAGS) -> NTSTATUS {
    use std::io::Read;
    let ok = std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(to)).is_ok();
    NTSTATUS(if ok { 0 } else { -1 })
}

pub unsafe fn BCryptHash(_alg: BCRYPT_ALG_HANDLE, _secret: Option<&[u8]>, data: &[u8], out: &mut [u8]) -> NTSTATUS {
    let Some(mut c) = glib::Checksum::new(glib::ChecksumType::Sha256) else { return NTSTATUS(-1) };
    c.update(data);
    let d = c.digest();
    if d.len() != 32 || out.len() < 32 {
        return NTSTATUS(-1);
    }
    out[..32].copy_from_slice(&d);
    NTSTATUS(0)
}
