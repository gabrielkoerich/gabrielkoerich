/// Leading zeros by binary search, the VM has no instruction for it and LLVM's expansion is longer
#[inline(always)]
fn clz64(mut x: u64) -> u32 {
    if x == 0 {
        return 64;
    }
    let mut n = 0;
    if x >> 32 == 0 {
        n += 32;
        x <<= 32;
    }
    if x >> 48 == 0 {
        n += 16;
        x <<= 16;
    }
    if x >> 56 == 0 {
        n += 8;
        x <<= 8;
    }
    if x >> 60 == 0 {
        n += 4;
        x <<= 4;
    }
    if x >> 62 == 0 {
        n += 2;
        x <<= 2;
    }
    if x >> 63 == 0 {
        n += 1;
    }
    n
}

/// 128-by-64 division in 32-bit digits for a normalized `v` (top bit set) and `un32 < v`
#[inline(always)]
fn divlu_norm(un32: u64, un10: u64, v: u64) -> (u64, u64) {
    const B: u64 = 1 << 32;
    const MASK: u64 = B - 1;

    let (vn1, vn0) = (v >> 32, v & MASK);
    let (un1, un0) = (un10 >> 32, un10 & MASK);

    let mut q1 = un32 / vn1;
    let mut rhat = un32 - q1 * vn1;
    while q1 >= B || q1 * vn0 > (rhat << 32) + un1 {
        q1 -= 1;
        rhat += vn1;
        if rhat >= B {
            break;
        }
    }

    let un21 = (un32 << 32).wrapping_add(un1).wrapping_sub(q1.wrapping_mul(v));
    let mut q0 = un21 / vn1;
    let mut rhat = un21 - q0 * vn1;
    while q0 >= B || q0 * vn0 > (rhat << 32) + un0 {
        q0 -= 1;
        rhat += vn1;
        if rhat >= B {
            break;
        }
    }

    let r = (un21 << 32).wrapping_add(un0).wrapping_sub(q0.wrapping_mul(v));
    ((q1 << 32) | q0, r)
}

/// Full 64x64 product as (hi, lo) from 32-bit halves
#[inline(always)]
fn mul64(a: u64, b: u64) -> (u64, u64) {
    const MASK: u64 = (1 << 32) - 1;
    let (a1, a0, b1, b0) = (a >> 32, a & MASK, b >> 32, b & MASK);
    let p00 = a0 * b0;
    let p01 = a0 * b1;
    let p10 = a1 * b0;
    let p11 = a1 * b1;
    let mid = (p00 >> 32) + (p01 & MASK) + (p10 & MASK);
    (p11 + (p01 >> 32) + (p10 >> 32) + (mid >> 32), (mid << 32) | (p00 & MASK))
}

pub fn udivmod128(n: u128, d: u128) -> (u128, u128) {
    let (n_hi, n_lo) = ((n >> 64) as u64, n as u64);
    let (d_hi, d_lo) = ((d >> 64) as u64, d as u64);

    if d_hi == 0 {
        if d_lo == 0 {
            return (0, n);
        }
        if n_hi == 0 {
            return ((n_lo / d_lo) as u128, (n_lo % d_lo) as u128);
        }

        // Under 2^32 every partial remainder shifted by 32 bits still fits a u64
        if d_lo >> 32 == 0 {
            let mut q: u128 = 0;
            let mut r: u64 = 0;
            for word in [n_hi >> 32, n_hi & 0xFFFF_FFFF, n_lo >> 32, n_lo & 0xFFFF_FFFF] {
                let cur = (r << 32) | word;
                q = (q << 32) | (cur / d_lo) as u128;
                r = cur % d_lo;
            }
            return (q, r as u128);
        }

        let (q_hi, r_hi) = (n_hi / d_lo, n_hi % d_lo);
        let s = clz64(d_lo);
        let v = d_lo << s;
        let un32 = if s == 0 { r_hi } else { (r_hi << s) | (n_lo >> (64 - s)) };
        let (q_lo, r) = divlu_norm(un32, n_lo << s, v);
        return (((q_hi as u128) << 64) | q_lo as u128, (r >> s) as u128);
    }

    if d_hi > n_hi || (d_hi == n_hi && d_lo > n_lo) {
        return (0, n);
    }

    let s = clz64(d_hi);

    // With 32 quotient bits or fewer one native division of the top 64 bits lands at most a few
    // units low, the shift test equals s - clz64(n_hi) < 32 without counting zeros on large quotients
    if s < 32 || n_hi >> (95 - s) == 0 {
        let k = clz64(n_hi);
        let (nt, dt) = if k == 0 {
            (n_hi, d_hi)
        } else {
            ((n_hi << k) | (n_lo >> (64 - k)), (d_hi << k) | (d_lo >> (64 - k)))
        };
        let mut q = if dt == u64::MAX { 0 } else { nt / (dt + 1) };
        let (p_hi, p_lo) = mul64(q, d_lo);
        let p_hi = p_hi + q * d_hi;
        let (mut r_lo, borrow) = n_lo.overflowing_sub(p_lo);
        let mut r_hi = n_hi - p_hi - borrow as u64;
        while r_hi > d_hi || (r_hi == d_hi && r_lo >= d_lo) {
            q += 1;
            let (lo, borrow) = r_lo.overflowing_sub(d_lo);
            r_lo = lo;
            r_hi = r_hi - d_hi - borrow as u64;
        }
        return (q as u128, ((r_hi as u128) << 64) | r_lo as u128);
    }

    // The quotient fits in 64 bits, estimate it from the top 64 bits of the normalized divisor
    let v1 = if s == 0 { d_hi } else { (d_hi << s) | (d_lo >> (64 - s)) };
    let (q1, _) = divlu_norm(n_hi >> 1, (n_lo >> 1) | (n_hi << 63), v1);
    let mut q = (q1 >> (63 - s)).saturating_sub(1);

    let (p_hi, p_lo) = mul64(q, d_lo);
    let p_hi = p_hi + q * d_hi;
    let (mut r_lo, borrow) = n_lo.overflowing_sub(p_lo);
    let mut r_hi = n_hi - p_hi - borrow as u64;
    if r_hi > d_hi || (r_hi == d_hi && r_lo >= d_lo) {
        q += 1;
        let (lo, borrow) = r_lo.overflowing_sub(d_lo);
        r_lo = lo;
        r_hi = r_hi - d_hi - borrow as u64;
    }

    (q as u128, ((r_hi as u128) << 64) | r_lo as u128)
}
