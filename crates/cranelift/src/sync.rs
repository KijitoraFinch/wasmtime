//! The one synchronization primitive this crate needs, available with or
//! without `std`.
//!
//! With the `std` feature this is `std::sync::Mutex`. Without it, a minimal
//! spin lock with the same `lock().unwrap()` shape is used instead: the
//! critical sections in this crate only push to and pop from a `Vec`.

#[cfg(feature = "std")]
pub use std::sync::Mutex;

#[cfg(not(feature = "std"))]
pub use self::spin::Mutex;

#[cfg(not(feature = "std"))]
mod spin {
    use core::cell::UnsafeCell;
    use core::convert::Infallible;
    use core::ops::{Deref, DerefMut};
    use core::sync::atomic::{AtomicBool, Ordering};

    pub struct Mutex<T> {
        locked: AtomicBool,
        value: UnsafeCell<T>,
    }

    // SAFETY: access to `value` is serialized through `locked`.
    unsafe impl<T: Send> Send for Mutex<T> {}
    unsafe impl<T: Send> Sync for Mutex<T> {}

    impl<T: Default> Default for Mutex<T> {
        fn default() -> Self {
            Mutex {
                locked: AtomicBool::new(false),
                value: UnsafeCell::new(T::default()),
            }
        }
    }

    impl<T> Mutex<T> {
        /// Acquires the lock, spinning until it is available.
        ///
        /// Returns a `Result` only to mirror `std::sync::Mutex::lock`; this
        /// lock has no poisoning and never fails.
        pub fn lock(&self) -> Result<MutexGuard<'_, T>, Infallible> {
            while self
                .locked
                .compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed)
                .is_err()
            {
                core::hint::spin_loop();
            }
            Ok(MutexGuard { mutex: self })
        }
    }

    pub struct MutexGuard<'a, T> {
        mutex: &'a Mutex<T>,
    }

    impl<T> Deref for MutexGuard<'_, T> {
        type Target = T;
        fn deref(&self) -> &T {
            // SAFETY: the guard's existence means the lock is held.
            unsafe { &*self.mutex.value.get() }
        }
    }

    impl<T> DerefMut for MutexGuard<'_, T> {
        fn deref_mut(&mut self) -> &mut T {
            // SAFETY: the guard's existence means the lock is held.
            unsafe { &mut *self.mutex.value.get() }
        }
    }

    impl<T> Drop for MutexGuard<'_, T> {
        fn drop(&mut self) {
            self.mutex.locked.store(false, Ordering::Release);
        }
    }
}
