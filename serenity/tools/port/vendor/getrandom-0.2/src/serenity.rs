//! SerenityOS: `arc4random_buf` from LibC (the same backend as the 0.3 copy in `../getrandom`).
use crate::Error;
use core::mem::MaybeUninit;

unsafe extern "C" {
    fn arc4random_buf(buf: *mut core::ffi::c_void, len: usize);
}

pub fn getrandom_inner(dest: &mut [MaybeUninit<u8>]) -> Result<(), Error> {
    // SAFETY: `dest` is valid for writes of `dest.len()` bytes; `arc4random_buf` writes exactly that many and cannot fail.
    unsafe { arc4random_buf(dest.as_mut_ptr().cast(), dest.len()) };
    Ok(())
}
