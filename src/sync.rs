//! Sync types that optionally use loom

#[cfg(not(all(test, loom)))]
pub use std::sync::atomic;

#[cfg(all(test, loom))]
pub use loom::sync::atomic;

pub(crate) mod cell {
    #[cfg(all(test, loom))]
    pub(crate) use loom::cell::UnsafeCell;

    #[cfg(not(all(test, loom)))]
    pub(crate) struct UnsafeCell<T>(std::cell::UnsafeCell<T>);

    #[cfg(not(all(test, loom)))]
    impl<T> UnsafeCell<T> {
        pub(crate) fn new(data: T) -> UnsafeCell<T> {
            UnsafeCell(std::cell::UnsafeCell::new(data))
        }

        pub(crate) fn with<F, R>(&self, f: F) -> R
        where
            F: FnOnce(*const T) -> R,
        {
            f(self.0.get())
        }

        pub(crate) fn with_mut<F, R>(&self, f: F) -> R
        where
            F: FnOnce(*mut T) -> R,
        {
            f(self.0.get())
        }

        pub(crate) fn into_inner(self) -> T {
            self.0.into_inner()
        }
    }
}
