//! Random bytes and SHA-256 from the system library.
use std::ffi::c_void;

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

extern "C" {
    fn arc4random_buf(to: *mut c_void, n: usize);
    fn CC_SHA256(data: *const c_void, len: u32, md: *mut u8) -> *mut u8;
}

pub unsafe fn BCryptGenRandom(_alg: Option<BCRYPT_ALG_HANDLE>, to: &mut [u8], _flags: BCRYPT_FLAGS) -> NTSTATUS {
    arc4random_buf(to.as_mut_ptr() as _, to.len());
    NTSTATUS(0)
}

pub unsafe fn BCryptHash(_alg: BCRYPT_ALG_HANDLE, _secret: Option<&[u8]>, data: &[u8], out: &mut [u8]) -> NTSTATUS {
    if out.len() < 32 || data.len() > u32::MAX as usize {
        return NTSTATUS(-1);
    }
    CC_SHA256(data.as_ptr() as _, data.len() as u32, out.as_mut_ptr());
    NTSTATUS(0)
}
