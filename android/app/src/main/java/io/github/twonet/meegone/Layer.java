package io.github.twonet.meegone;

import android.content.Context;
import android.view.MotionEvent;
import android.widget.FrameLayout;

/**
 * Something that comes and goes over the home views on its frame slots (ADR 0045): a menu, a
 * screen that slides over them, a pill at their foot, a brief message or the banner. It is
 * drawn while it shows or is still leaving. While it leaves, touches go to what is under it and
 * screen readers and a keyboard skip it, as it has already gone (ANIM-03).
 */
class Layer extends FrameLayout {
    private boolean leaving;
    private boolean drawn;

    Layer(Context context) {
        super(context);
    }

    /**
     * Shows it while {@code shown}, or while it is still leaving at {@code progress}, from 0 gone
     * to 10 000 in. Returns whether it is drawn.
     */
    boolean present(int progress, boolean shown) {
        boolean nowDrawn = shown || progress > 0;
        boolean nowLeaving = nowDrawn && !shown;
        if (nowDrawn != drawn) {
            drawn = nowDrawn;
            setVisibility(drawn ? VISIBLE : GONE);
        }
        if (nowLeaving != leaving) {
            leaving = nowLeaving;
            setImportantForAccessibility(leaving
                    ? IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS
                    : IMPORTANT_FOR_ACCESSIBILITY_AUTO);
            setDescendantFocusability(leaving ? FOCUS_BLOCK_DESCENDANTS : FOCUS_AFTER_DESCENDANTS);
        }
        return drawn;
    }

    /** Whether it is leaving: drawn, but gone for touches, screen readers and a keyboard. */
    boolean leaving() {
        return leaving;
    }

    /** How far it has come in, 0 to 1, as its opacity. An overshoot stays opaque. */
    static float opacity(int progress) {
        return Math.max(0f, Math.min(1f, progress / 10_000f));
    }

    @Override
    public boolean dispatchTouchEvent(MotionEvent event) {
        return !leaving && super.dispatchTouchEvent(event);
    }
}
