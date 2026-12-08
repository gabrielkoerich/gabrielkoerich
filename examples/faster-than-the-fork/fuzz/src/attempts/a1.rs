pub fn udivmod128(n: u128, d: u128) -> (u128, u128) {
    let (mut n_hi, mut n_lo) = ((n >> 64) as u64, n as u64);
    let (mut d_hi, mut d_lo) = ((d >> 64) as u64, d as u64);

    if d_hi == 0 {
        let Some(divisor) = core::num::NonZeroU64::new(d_lo) else {
            return (0, n);
        };

        if n_hi == 0 {
            return ((n_lo / divisor) as u128, (n_lo % divisor) as u128);
        }

        // A divisor under 2^32 keeps every partial remainder shifted by 32 bits inside a u64
        if d_lo <= u32::MAX as u64 {
            let mut q: u128 = 0;
            let mut r: u64 = 0;
            for word in [
                n_hi >> 32,
                n_hi & 0xFFFF_FFFF,
                n_lo >> 32,
                n_lo & 0xFFFF_FFFF,
            ] {
                let cur = (r << 32) | word;
                q = (q << 32) | (cur / divisor) as u128;
                r = cur % divisor;
            }
            return (q, r as u128);
        }
    }

    if d_hi > n_hi || (d_hi == n_hi && d_lo > n_lo) {
        return (0, n);
    }

    // Shift-subtract, starting with the divisor aligned under the dividend's top bit
    let clz = |hi: u64, lo: u64| {
        if hi != 0 {
            hi.leading_zeros()
        } else {
            64 + lo.leading_zeros()
        }
    };
    let shift = clz(d_hi, d_lo) - clz(n_hi, n_lo);
    for _ in 0..shift {
        d_hi = (d_hi << 1) | (d_lo >> 63);
        d_lo <<= 1;
    }

    let (mut q_hi, mut q_lo) = (0u64, 0u64);
    for _ in 0..=shift {
        q_hi = (q_hi << 1) | (q_lo >> 63);
        q_lo <<= 1;
        if n_hi > d_hi || (n_hi == d_hi && n_lo >= d_lo) {
            let (lo, borrow) = n_lo.overflowing_sub(d_lo);
            n_lo = lo;
            n_hi = n_hi - d_hi - borrow as u64;
            q_lo |= 1;
        }
        d_lo = (d_lo >> 1) | (d_hi << 63);
        d_hi >>= 1;
    }

    (
        ((q_hi as u128) << 64) | q_lo as u128,
        ((n_hi as u128) << 64) | n_lo as u128,
    )
}
