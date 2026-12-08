use secret_alloc::SecretAlloc;

// Run with `ulimit -l 0` to watch mlock fail
fn main() {
    let mut v: Vec<u8, SecretAlloc> = Vec::new_in(SecretAlloc);
    match v.try_reserve(32) {
        Ok(()) => println!("locked {} bytes", v.capacity()),
        Err(e) => println!("try_reserve: {e}"),
    }
}
