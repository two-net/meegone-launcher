package io.github.twonet.meegone;

import android.content.res.Resources;

/**
 * How long ago something happened, as a Recent card (REC-04) and an Events row (EVT-04) say it:
 * "Just now", "5 min ago", "2 h ago" or "3 d ago", and in words for screen readers (A11Y-01).
 * The Rust app counts the age, as a unit and a count, and moves it on with the clock
 * (ADR 0046); this only words it, in the device's language and digits (L10N-01).
 */
final class Ages {
    /** The units, as the Rust app's {@code Age} sends them. */
    static final int JUST_NOW = 0;
    static final int MINUTES = 1;
    static final int HOURS = 2;
    static final int DAYS = 3;

    private Ages() {}

    /** {@code count} of {@code unit} ago, in short or, for screen readers, in words. */
    static String ago(Resources res, int unit, int count, boolean spoken) {
        int plural;
        switch (unit) {
            case MINUTES:
                plural = spoken ? R.plurals.recent_minutes_ago_spoken : R.plurals.recent_minutes_ago;
                break;
            case HOURS:
                plural = spoken ? R.plurals.recent_hours_ago_spoken : R.plurals.recent_hours_ago;
                break;
            case DAYS:
                plural = spoken ? R.plurals.recent_days_ago_spoken : R.plurals.recent_days_ago;
                break;
            default:
                return res.getString(R.string.recent_just_now);
        }
        return res.getQuantityString(plural, count, count);
    }
}
