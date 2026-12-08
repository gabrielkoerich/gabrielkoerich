use std::alloc::{AllocError, Allocator, Layout};
use std::fmt;
use std::ptr::{self, NonNull};
use std::sync::atomic::{Ordering, compiler_fence};

/// Gives every allocation its own locked pages and wipes them on free.
#[derive(Clone, Copy, Default)]
pub struct SecretAlloc;

fn page_size() -> usize {
    unsafe { libc::sysconf(libc::_SC_PAGESIZE) as usize }
}

// Whole pages per allocation, because mlock is per page and munlock does not count
fn mapped_len(size: usize) -> usize {
    size.next_multiple_of(page_size())
}

unsafe impl Allocator for SecretAlloc {
    fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        if layout.size() == 0 {
            let dangling = ptr::without_provenance_mut::<u8>(layout.align());
            return Ok(NonNull::slice_from_raw_parts(NonNull::new(dangling).unwrap(), 0));
        }

        if layout.align() > page_size() {
            return Err(AllocError);
        }

        let len = mapped_len(layout.size());
        unsafe {
            let p = libc::mmap(
                ptr::null_mut(),
                len,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_PRIVATE | libc::MAP_ANON,
                -1,
                0,
            );
            if p == libc::MAP_FAILED {
                return Err(AllocError);
            }

            if libc::mlock(p, len) != 0 {
                libc::munmap(p, len);
                return Err(AllocError);
            }

            Ok(NonNull::slice_from_raw_parts(NonNull::new_unchecked(p.cast()), len))
        }
    }

    unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: Layout) {
        if layout.size() == 0 {
            return;
        }

        let len = mapped_len(layout.size());
        #[cfg(test)]
        hook::record_before(ptr, layout.size());
        unsafe {
            for i in 0..len {
                ptr.as_ptr().add(i).write_volatile(0);
            }
            compiler_fence(Ordering::SeqCst);
            #[cfg(test)]
            hook::record_after(ptr, len);
            libc::munlock(ptr.as_ptr().cast(), len);
            libc::munmap(ptr.as_ptr().cast(), len);
        }
    }
}

/// Bytes that live in locked pages, are wiped on drop and never print.
pub struct Secret(Vec<u8, SecretAlloc>);

impl Secret {
    pub fn new() -> Self {
        Self(Vec::new_in(SecretAlloc))
    }

    pub fn push(&mut self, byte: u8) {
        self.0.push(byte);
    }

    pub fn expose(&self) -> &[u8] {
        &self.0
    }
}

impl Default for Secret {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret([REDACTED])")
    }
}

#[cfg(test)]
mod hook {
    use std::cell::RefCell;
    use std::ptr::NonNull;

    thread_local! {
        pub static BEFORE: RefCell<Vec<Vec<u8>>> = const { RefCell::new(Vec::new()) };
        pub static AFTER: RefCell<Vec<Vec<u8>>> = const { RefCell::new(Vec::new()) };
    }

    // Runs inside deallocate, so the block belongs to the allocator again, and mmap gave it initialized
    pub fn record_before(ptr: NonNull<u8>, len: usize) {
        let bytes = unsafe { std::slice::from_raw_parts(ptr.as_ptr(), len) }.to_vec();
        BEFORE.with_borrow_mut(|v| v.push(bytes));
    }

    pub fn record_after(ptr: NonNull<u8>, len: usize) {
        let bytes = unsafe { std::slice::from_raw_parts(ptr.as_ptr(), len) }.to_vec();
        AFTER.with_borrow_mut(|v| v.push(bytes));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &[u8] = b"correct horse battery staple, and a few more bytes to force growth";

    #[test]
    fn every_freed_block_is_zeroed() {
        let mut s = Secret::new();
        for &b in SECRET {
            s.push(b);
        }
        assert_eq!(s.expose(), SECRET);
        drop(s);

        let before = hook::BEFORE.take();
        let after = hook::AFTER.take();
        println!("blocks freed: {}", before.len());
        for (i, b) in before.iter().enumerate() {
            println!("block {i}: {} bytes, starts with {:?}", b.len(), String::from_utf8_lossy(&b[..b.len().min(12)]));
        }

        assert!(before.len() > 1, "growth should free old blocks too");
        assert!(before.iter().all(|b| SECRET.starts_with(&b[..b.len().min(SECRET.len())])));
        assert!(after.iter().all(|b| b.iter().all(|&x| x == 0)));
    }

    #[test]
    fn debug_does_not_print_bytes() {
        let mut s = Secret::new();
        s.push(b'x');
        assert_eq!(format!("{s:?}"), "Secret([REDACTED])");
        assert_eq!(format!("{:?}", s.0), "[120]");
        let boxed = secrecy::SecretBox::new(Box::new(vec![b'x']));
        assert_eq!(format!("{boxed:?}"), "SecretBox<alloc::vec::Vec<u8>>([REDACTED])");
    }

    #[test]
    fn box_and_vec_work_on_stable() {
        let b = Box::new_in([7u8; 32], SecretAlloc);
        assert_eq!(b[31], 7);
        let v: Vec<u64, SecretAlloc> = Vec::with_capacity_in(4, SecretAlloc);
        assert!(v.capacity() >= 4);
    }
}
