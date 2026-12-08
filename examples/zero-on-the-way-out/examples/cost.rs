use secret_alloc::SecretAlloc;
use std::alloc::Global;
use std::hint::black_box;
use std::time::Instant;

const N: u32 = 100_000;

fn main() {
    let t = Instant::now();
    for i in 0..N {
        black_box(Box::new_in([i as u8; 32], Global));
    }
    let global = t.elapsed();

    let t = Instant::now();
    for i in 0..N {
        black_box(Box::new_in([i as u8; 32], SecretAlloc));
    }
    let secret = t.elapsed();

    println!("Global:      {:>8.1} ns per 32 byte box", global.as_nanos() as f64 / N as f64);
    println!("SecretAlloc: {:>8.1} ns per 32 byte box", secret.as_nanos() as f64 / N as f64);
}
