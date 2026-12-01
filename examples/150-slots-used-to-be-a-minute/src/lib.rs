use solana_clock::{Clock, Slot, UnixTimestamp};

// Written when a slot was 400ms, so both mean "one minute"
pub const COOLDOWN_SLOTS: Slot = 150;
pub const COOLDOWN_SECONDS: i64 = 60;

#[derive(Debug, PartialEq)]
pub enum CooldownError {
    TooSoon,
}

pub fn check_cooldown_slots(clock: &Clock, last_slot: Slot) -> Result<(), CooldownError> {
    if clock.slot.saturating_sub(last_slot) < COOLDOWN_SLOTS {
        return Err(CooldownError::TooSoon);
    }
    Ok(())
}

pub fn check_cooldown_seconds(
    clock: &Clock,
    last_timestamp: UnixTimestamp,
) -> Result<(), CooldownError> {
    if clock.unix_timestamp.saturating_sub(last_timestamp) < COOLDOWN_SECONDS {
        return Err(CooldownError::TooSoon);
    }
    Ok(())
}

/// The Clock a program would see `ms` milliseconds after slot 0 at a fixed slot time.
pub fn clock_at(ms: u64, ms_per_slot: u64) -> Clock {
    Clock {
        slot: ms / ms_per_slot,
        unix_timestamp: (ms / 1_000) as i64,
        ..Clock::default()
    }
}

/// Milliseconds after t = 0 until the first slot where a cooldown started at t = 0 passes.
pub fn opens_after(ms_per_slot: u64, check: impl Fn(&Clock) -> bool) -> u64 {
    (0..)
        .step_by(ms_per_slot as usize)
        .find(|&ms| check(&clock_at(ms, ms_per_slot)))
        .unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_cooldown_shrinks_with_the_slot() {
        let by_slots = |ms| opens_after(ms, |c| check_cooldown_slots(c, 0).is_ok());
        assert_eq!(by_slots(400), 60_000);
        assert_eq!(by_slots(250), 37_500);
        assert_eq!(by_slots(200), 30_000);
    }

    #[test]
    fn timestamp_cooldown_does_not() {
        for ms in [400, 350, 300, 250, 200] {
            let opened = opens_after(ms, |c| check_cooldown_seconds(c, 0).is_ok());
            assert!((60_000..60_000 + ms).contains(&opened));
        }
    }
}
