package io.github.twonet.meegone;

import android.content.Context;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.RippleDrawable;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.MotionEvent;
import android.view.accessibility.AccessibilityManager;
import android.widget.LinearLayout;
import android.widget.TextView;

/**
 * A brief message at the foot of the home views (ANIM-28, ADR 0045), in place of the system's
 * toasts, which can't take MeeGone's theme or offer an action: the background's colour on the
 * text colour, rising in and sinking away. It holds for the time the Rust app gives, or longer
 * where the accessibility settings ask, and a new message takes the place of one still showing.
 *
 * <p>It may offer one action, such as Undo after Sort A–Z (APPS-14): then it is a keyboard's
 * and screen readers' stop, and it holds longer. Without one, touches go through it.
 */
final class InAppToast extends Layer {
    /** What the home views do as it comes and goes. */
    interface Listener {
        /** It shows, or it went: its motion follows. */
        void shown(boolean shown);

        /** How long it holds at least, in ms: longer with an action. */
        long hold(boolean withAction);

        /** Its text, which screen readers read as it shows (A11Y-08). */
        void announce(CharSequence text);
    }

    private static final int MEDIUM = 500;
    private static final int SEMIBOLD = 600;
    private final Listener listener;
    private final LinearLayout card;
    private final GradientDrawable shape = new GradientDrawable();
    private final TextView message;
    private final TextView action;
    private final Runnable timeUp = this::timeUp;
    private Runnable onAction;
    private Runnable onGone;
    private boolean showing;
    private Palette palette;

    InAppToast(Context context, Listener listener) {
        super(context);
        this.listener = listener;
        float density = getResources().getDisplayMetrics().density;
        card = new LinearLayout(context);
        card.setOrientation(LinearLayout.HORIZONTAL);
        card.setGravity(Gravity.CENTER_VERTICAL);
        shape.setCornerRadius(20 * density);
        card.setBackground(shape);
        card.setPaddingRelative(Math.round(16 * density), Math.round(10 * density),
                Math.round(16 * density), Math.round(10 * density));
        message = new TextView(context);
        message.setTextSize(TypedValue.COMPLEX_UNIT_SP, 14);
        message.setTypeface(Typeface.create(Typeface.DEFAULT, MEDIUM, false));
        message.setGravity(Gravity.CENTER);
        // Screen readers hear it through the home views' status as it shows.
        message.setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
        card.addView(message, new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT,
                1f));
        action = new TextView(context);
        action.setTextSize(TypedValue.COMPLEX_UNIT_SP, 14);
        action.setTypeface(Typeface.create(Typeface.DEFAULT, SEMIBOLD, false));
        action.setGravity(Gravity.CENTER);
        action.setMinHeight(A11y.targetPx(this));
        action.setMinWidth(A11y.targetPx(this));
        action.setPaddingRelative(Math.round(12 * density), 0, Math.round(4 * density), 0);
        action.setVisibility(GONE);
        action.setOnClickListener(view -> acted());
        LinearLayout.LayoutParams actionParams = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        // The action's target reaches past the card's padding, as far as 48 dp needs.
        actionParams.topMargin = -Math.round(10 * density);
        actionParams.bottomMargin = -Math.round(10 * density);
        card.addView(action, actionParams);
        addView(card, new LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT,
                Gravity.CENTER_HORIZONTAL));
        setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
        setVisibility(GONE);
    }

    /** Shows {@code text}; nothing for null. */
    void show(CharSequence text) {
        show(text, null, null, null);
    }

    /**
     * Shows {@code text}, with {@code actionLabel} that does {@code acted} unless it is null.
     * {@code gone} runs when it goes without its action, unless it is null, such as when Undo
     * is no longer offered.
     */
    void show(CharSequence text, CharSequence actionLabel, Runnable acted, Runnable gone) {
        if (text == null) {
            return;
        }
        // The message it replaces goes without its action.
        Runnable replaced = onGone;
        onGone = null;
        if (replaced != null) {
            replaced.run();
        }
        message.setText(text);
        onAction = actionLabel != null ? acted : null;
        onGone = gone;
        action.setText(actionLabel);
        action.setVisibility(actionLabel != null ? VISIBLE : GONE);
        // With an action it is a stop for a keyboard and screen readers (A11Y-06).
        setImportantForAccessibility(actionLabel != null
                ? IMPORTANT_FOR_ACCESSIBILITY_AUTO
                : IMPORTANT_FOR_ACCESSIBILITY_NO);
        listener.announce(actionLabel != null
                ? getResources().getString(R.string.message_with_action, text, actionLabel)
                : text);
        removeCallbacks(timeUp);
        postDelayed(timeUp, hold(actionLabel != null));
        if (!showing) {
            showing = true;
            listener.shown(true);
        }
    }

    /** It goes at once, such as when MeeGone leaves the screen. */
    void dismiss() {
        removeCallbacks(timeUp);
        timeUp();
    }

    /**
     * The time it holds: the Rust app's, or longer where the accessibility settings ask for more
     * time to read or to act (WCAG 2.2.1).
     */
    private long hold(boolean withAction) {
        long hold = listener.hold(withAction);
        AccessibilityManager access = getContext().getSystemService(AccessibilityManager.class);
        if (access == null) {
            return hold;
        }
        int flags = AccessibilityManager.FLAG_CONTENT_TEXT
                | (withAction ? AccessibilityManager.FLAG_CONTENT_CONTROLS : 0);
        return Math.max(hold, access.getRecommendedTimeoutMillis((int) hold, flags));
    }

    private void acted() {
        Runnable acted = onAction;
        onAction = null;
        onGone = null;
        removeCallbacks(timeUp);
        timeUp();
        if (acted != null) {
            acted.run();
        }
    }

    private void timeUp() {
        if (!showing) {
            return;
        }
        showing = false;
        onAction = null;
        Runnable gone = onGone;
        onGone = null;
        listener.shown(false);
        if (gone != null) {
            gone.run();
        }
    }

    /** Draws it in the theme's colours: the inverted pairing, with its action in the same. */
    void colour(Palette palette) {
        if (palette.equals(this.palette)) {
            return;
        }
        this.palette = palette;
        shape.setColor(palette.foreground);
        message.setTextColor(palette.background);
        action.setTextColor(palette.background);
        action.setBackground(new RippleDrawable(SettingsRows.pressed(palette.background), null,
                null));
        palette.lift(card, 6f);
    }

    /**
     * Rises in and sinks away as the frame says: {@code progress} from 0 to 10 000 and past it
     * where it overshoots, {@code riseCentiDp} how far below its place it starts.
     */
    void present(int progress, boolean shown, int riseCentiDp) {
        if (!present(progress, shown)) {
            return;
        }
        float density = getResources().getDisplayMetrics().density;
        setAlpha(opacity(progress));
        setTranslationY((1f - progress / 10_000f) * riseCentiDp / 100f * density);
    }

    @Override
    public boolean dispatchTouchEvent(MotionEvent event) {
        // Without an action, touches go to what is under it.
        return onAction != null && super.dispatchTouchEvent(event);
    }
}
