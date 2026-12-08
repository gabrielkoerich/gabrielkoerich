// Each attempt's udivmod128, compiled for the host so it can run against native u128
#[path = "attempts/a1.rs"]
mod a1;
#[path = "attempts/a2.rs"]
mod a2;
#[path = "attempts/a3.rs"]
mod a3;
#[path = "attempts/a4.rs"]
mod a4;
#[path = "attempts/a5.rs"]
mod a5;
#[path = "attempts/a6.rs"]
mod a6;

type Divide = fn(u128, u128) -> (u128, u128);

const ATTEMPTS: [(&str, Divide); 6] = [
    ("1 shift-subtract", a1::udivmod128),
    ("2 divlu", a2::udivmod128),
    ("3 divlu-fast", a3::udivmod128),
    ("4 hybrid", a4::udivmod128),
    ("5 estimate", a5::udivmod128),
    ("6 estimate-lazy-clz", a6::udivmod128),
];

const EDGES: [u128; 16] = [
    1,
    2,
    3,
    7,
    10,
    (1 << 32) - 1,
    1 << 32,
    (1 << 32) + 1,
    1_000_000_000_000_000_000,
    u64::MAX as u128,
    1 << 64,
    (1 << 64) + 1,
    (1 << 63) + 1,
    u128::MAX / 3,
    u128::MAX - 1,
    u128::MAX,
];

/// Every edge pair, then random pairs that mix divisor widths so every branch sees inputs
fn inputs(random: u64) -> impl Iterator<Item = (u128, u128)> {
    let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut next = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    let edges = EDGES.iter().flat_map(|&n| EDGES.iter().map(move |&d| (n, d)));
    let random = (0..random).map(move |i| {
        let n = ((next() as u128) << 64) | next() as u128;
        let d = match i % 4 {
            0 => (next() >> (next() % 64)) as u128,
            1 => next() as u128,
            2 => (((next() >> (next() % 64)) as u128) << 64) | next() as u128,
            _ => n >> (next() % 128),
        };
        let n = if i % 7 == 0 { n >> (next() % 128) } else { n };
        (n, d)
    });
    edges.chain(random).filter(|&(_, d)| d != 0)
}

fn main() {
    let random: u64 = std::env::args().nth(1).map_or(20_000_000, |s| s.parse().unwrap());
    let mut failed = false;
    for (name, divide) in ATTEMPTS {
        let mut checked = 0u64;
        let mut wrong = 0u64;
        for (n, d) in inputs(random) {
            checked += 1;
            if divide(n, d) != (n / d, n % d) {
                if wrong == 0 {
                    println!("{name}: first mismatch n={n} d={d}");
                }
                wrong += 1;
            }
        }
        println!("{name}: {checked} divisions, {wrong} wrong");
        failed |= wrong > 0;
    }
    std::process::exit(failed as i32);
}
