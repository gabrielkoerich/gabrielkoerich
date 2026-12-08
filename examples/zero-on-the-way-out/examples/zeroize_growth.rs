use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use zeroize::Zeroizing;

const SECRET: &[u8] = b"correct horse battery staple, and a few more bytes to force growth";

static ARMED: AtomicBool = AtomicBool::new(false);
static FREED_WITH_SECRET: AtomicUsize = AtomicUsize::new(0);

struct Watch;

// No realloc override, so every growth is alloc, copy, dealloc and the old block passes through here
unsafe impl GlobalAlloc for Watch {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // Armed only around the secret's Vec, whose blocks are full when they grow, so every byte is initialized
        if ARMED.load(Ordering::Relaxed) {
            let bytes = unsafe { std::slice::from_raw_parts(ptr, layout.size()) };
            if bytes.starts_with(b"correct ") {
                FREED_WITH_SECRET.fetch_add(1, Ordering::Relaxed);
            }
        }

        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static GLOBAL: Watch = Watch;

fn main() {
    ARMED.store(true, Ordering::Relaxed);
    let mut s = Zeroizing::new(Vec::new());
    for &b in SECRET {
        s.push(b);
    }
    let (len, cap) = (s.len(), s.capacity());
    drop(s);
    ARMED.store(false, Ordering::Relaxed);

    println!("len {len} capacity {cap}");
    println!("blocks freed still holding the secret: {}", FREED_WITH_SECRET.load(Ordering::Relaxed));
}
