#![cfg_attr(target_os = "solana", no_std)]

// Upstream builds need the libcalls, platform-tools ships its own
#[cfg(target_arch = "bpf")]
use solana_compiler_builtins as _;

#[cfg(all(target_os = "solana", not(feature = "safe-panic")))]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    // The template's handler, a panic is undefined behavior
    unsafe { core::hint::unreachable_unchecked() }
}

#[cfg(all(target_os = "solana", feature = "safe-panic"))]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    // Stops the program through the abort syscall, 0xb6fc1a11 is murmur3("abort")
    let abort: unsafe extern "C" fn() -> ! = unsafe { core::mem::transmute(0xb6fc1a11_usize) };
    unsafe { abort() }
}

static TABLE: [u64; 4] = [10, 20, 30, 40];

fn u128_at(d: &[u8], at: usize) -> u128 {
    u128::from_le_bytes(d[at..at + 16].try_into().unwrap())
}

fn f64_at(d: &[u8], at: usize) -> f64 {
    f64::from_le_bytes(d[at..at + 8].try_into().unwrap())
}

#[cfg(target_os = "solana")]
#[unsafe(no_mangle)]
pub fn entrypoint(input: *mut u8) -> u64 {
    // With no accounts the input is the account count, the data length, then the data
    let len = unsafe { *(input.add(8) as *const u64) } as usize;
    let d = unsafe { core::slice::from_raw_parts(input.add(16), len) };
    run(d)
}

// The return value is the result, so a lookup of 20 shows up as Custom(20)
pub fn run(d: &[u8]) -> u64 {
    match d[0] {
        0 => TABLE[d[1] as usize],
        1 => (d[1] + d[2]) as u64,
        2 => (u128_at(d, 1).wrapping_mul(u128_at(d, 17)) != u128_at(d, 33)) as u64,
        3 => ((f64_at(d, 1) / f64_at(d, 9)).to_bits() != f64_at(d, 17).to_bits()) as u64,
        #[cfg(feature = "u128-div")]
        4 => (u128_at(d, 1) / u128_at(d, 17) != u128_at(d, 33)) as u64,
        _ => 99,
    }
}
