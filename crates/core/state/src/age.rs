//! How long ago something happened, as a card or a row says it: an app's last use in Recent
//! (REC-04) and a notification in Events (EVT-04). Each unit counts whole ones, and the label
//! moves on with the clock: [`Age::next_change_ms`] says when, so one tick a minute, at most,
//! keeps every shown age true (ADR 0046).

const MINUTE_MS: u64 = 60 * 1000;
const HOUR_MS: u64 = 60 * MINUTE_MS;
const DAY_MS: u64 = 24 * HOUR_MS;

/// How long ago, in whole units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Age {
    /// Under a minute ago, or a time the clock hasn't reached.
    #[default]
    JustNow,
    /// Under an hour ago.
    Minutes(u32),
    /// Under a day ago.
    Hours(u32),
    Days(u32),
}

impl Age {
    /// The age at `now_ms` of something at `at_ms`.
    pub fn between(at_ms: u64, now_ms: u64) -> Age {
        let ago = now_ms.saturating_sub(at_ms);
        let whole = |unit: u64| u32::try_from(ago / unit).unwrap_or(u32::MAX);
        if ago < MINUTE_MS {
            Age::JustNow
        } else if ago < HOUR_MS {
            Age::Minutes(whole(MINUTE_MS))
        } else if ago < DAY_MS {
            Age::Hours(whole(HOUR_MS))
        } else {
            Age::Days(whole(DAY_MS))
        }
    }

    /// How long after `now_ms` the age of something at `at_ms` says something else: at the
    /// next whole minute, hour or day it has been. Something the clock hasn't reached says
    /// "just now" until a minute after it.
    pub fn next_change_ms(at_ms: u64, now_ms: u64) -> u64 {
        let Some(ago) = now_ms.checked_sub(at_ms) else {
            return at_ms - now_ms + MINUTE_MS;
        };
        let unit = if ago < HOUR_MS {
            MINUTE_MS
        } else if ago < DAY_MS {
            HOUR_MS
        } else {
            DAY_MS
        };
        unit - ago % unit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_000 * DAY_MS;

    #[test]
    fn each_unit_counts_whole_ones() {
        // REC-04
        let at = |ago: u64| Age::between(NOW - ago, NOW);
        assert_eq!(at(0), Age::JustNow);
        assert_eq!(at(59_999), Age::JustNow);
        assert_eq!(at(MINUTE_MS), Age::Minutes(1));
        assert_eq!(at(HOUR_MS - 1), Age::Minutes(59));
        assert_eq!(at(HOUR_MS), Age::Hours(1));
        assert_eq!(at(DAY_MS - 1), Age::Hours(23));
        assert_eq!(at(DAY_MS), Age::Days(1));
        assert_eq!(at(3 * DAY_MS + HOUR_MS), Age::Days(3));
        // A clock set back: it hasn't happened yet.
        assert_eq!(Age::between(NOW + HOUR_MS, NOW), Age::JustNow);
    }

    #[test]
    fn the_next_change_is_when_the_label_says_something_else() {
        // ADR 0046
        let next = |ago: u64| Age::next_change_ms(NOW - ago, NOW);
        assert_eq!(next(0), MINUTE_MS);
        assert_eq!(next(59_000), 1_000);
        assert_eq!(next(5 * MINUTE_MS + 20_000), 40_000);
        assert_eq!(next(HOUR_MS), HOUR_MS);
        assert_eq!(next(2 * HOUR_MS + MINUTE_MS), HOUR_MS - MINUTE_MS);
        assert_eq!(next(DAY_MS + HOUR_MS), DAY_MS - HOUR_MS);
        assert_eq!(Age::next_change_ms(NOW + 5_000, NOW), 5_000 + MINUTE_MS);
        // Whatever the age, a tick at the next change finds a new label.
        for ago in [
            0,
            1,
            59_999,
            61_000,
            HOUR_MS - 1,
            HOUR_MS,
            7 * HOUR_MS + 3,
            DAY_MS + 5,
        ] {
            let at = NOW - ago;
            let later = NOW + next(ago);
            assert_ne!(Age::between(at, later), Age::between(at, NOW), "{ago}");
            assert_eq!(Age::between(at, later - 1), Age::between(at, NOW), "{ago}");
        }
    }
}
