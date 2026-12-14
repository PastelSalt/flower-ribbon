//! Memory hygiene wrappers and best-effort Win32 `VirtualLock` page locking.

use core::fmt;
use zeroize::Zeroize;

pub use secrecy::{ExposeSecret, SecretBox, SecretString};
pub use zeroize::Zeroizing;

/// Fixed-size key buffer backed by a stable heap allocation, zeroized on drop and
/// best-effort locked in RAM via Win32 `VirtualLock` on Windows.
pub struct LockedKey<const N: usize> {
    data: Box<[u8; N]>,
    locked: bool,
}

impl<const N: usize> LockedKey<N> {
    /// Allocates an all-zero `LockedKey<N>` and attempts to lock its memory page(s).
    #[must_use]
    pub fn new_zeroed() -> Self {
        let data = Box::new([0u8; N]);
        let locked = try_virtual_lock(data.as_ptr(), N);
        Self { data, locked }
    }

    /// Moves key material into a `LockedKey<N>` and wipes the caller's stack copy.
    #[must_use]
    pub fn from_bytes(mut bytes: [u8; N]) -> Self {
        let mut data = Box::new([0u8; N]);
        data.copy_from_slice(&bytes);
        bytes.zeroize();
        let locked = try_virtual_lock(data.as_ptr(), N);
        Self { data, locked }
    }

    /// Borrows the raw key bytes.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8; N] {
        &self.data
    }

    /// Mutably borrows the raw key bytes (useful for filling via CSPRNG or KDF).
    pub fn as_mut_bytes(&mut self) -> &mut [u8; N] {
        &mut self.data
    }

    /// Returns `true` if the OS accepted the `VirtualLock` request.
    #[must_use]
    pub const fn is_locked(&self) -> bool {
        self.locked
    }
}

impl<const N: usize> Drop for LockedKey<N> {
    fn drop(&mut self) {
        self.data.zeroize();
        if self.locked {
            try_virtual_unlock(self.data.as_ptr(), N);
        }
    }
}

impl<const N: usize> fmt::Debug for LockedKey<N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "LockedKey<{N}>([REDACTED])")
    }
}

#[cfg(windows)]
fn try_virtual_lock(ptr: *const u8, len: usize) -> bool {
    if len == 0 {
        return false;
    }
    // SAFETY: `ptr` points to a valid `Box<[u8; N]>` allocation of `len` bytes.
    unsafe { windows_sys::Win32::System::Memory::VirtualLock(ptr.cast(), len) != 0 }
}

#[cfg(windows)]
fn try_virtual_unlock(ptr: *const u8, len: usize) {
    if len == 0 {
        return;
    }
    // SAFETY: Matching unlock for the buffer previously locked by `try_virtual_lock`.
    unsafe {
        let _ = windows_sys::Win32::System::Memory::VirtualUnlock(ptr.cast(), len);
    }
}

#[cfg(not(windows))]
fn try_virtual_lock(_ptr: *const u8, _len: usize) -> bool {
    false
}

#[cfg(not(windows))]
fn try_virtual_unlock(_ptr: *const u8, _len: usize) {}

#[cfg(test)]
mod tests {
    use super::LockedKey;

    #[test]
    fn locked_key_redacts_debug_and_roundtrips_bytes() {
        let raw = [0xA5u8; 32];
        let key = LockedKey::from_bytes(raw);
        assert_eq!(key.as_bytes(), &[0xA5u8; 32]);
        assert_eq!(format!("{key:?}"), "LockedKey<32>([REDACTED])");
    }

    #[test]
    fn locked_key_new_zeroed_starts_zero() {
        let mut key = LockedKey::<16>::new_zeroed();
        assert_eq!(key.as_bytes(), &[0u8; 16]);
        key.as_mut_bytes().fill(0x11);
        assert_eq!(key.as_bytes(), &[0x11u8; 16]);
    }
}
