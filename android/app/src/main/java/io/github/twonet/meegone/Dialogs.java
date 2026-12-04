package io.github.twonet.meegone;

import android.app.AlertDialog;
import android.content.Context;
import android.content.res.ColorStateList;
import android.graphics.drawable.GradientDrawable;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.Window;
import android.view.WindowManager;
import android.widget.Button;
import android.widget.CheckedTextView;
import android.widget.EditText;
import android.widget.ListView;
import android.widget.TextView;

/**
 * MeeGone's dialogs: the folder's rename, the region, the licences and Reset launcher's
 * question. Each is laid out by the device's light or dark dialog theme, matched to MeeGone's,
 * and drawn in MeeGone's own colours (THEME-03): a card with 24 dp corners in the surface
 * colour, at most 330 dp wide (ADR 0045), its title, message, list and field in the text
 * colour, and its buttons in the accent, each at least 48 dp tall (A11Y-02). Every pairing is
 * then one of the tokens' that the Rust app's tests hold to their contrast, whatever the
 * device's dialogs look like (A11Y-03, ADR 0038). The card sits in the middle of the screen, as
 * in the design reference, even where the device's dialogs sit at its foot. The scrim behind it
 * is the home views' own, which fades as the frame says, and its card grows in as it says
 * (ANIM-27).
 */
final class Dialogs {
    private static final float CORNER_DP = 24f;
    /** The widest the card gets, and how far it stays from the screen's sides at least. */
    private static final float MAX_WIDTH_DP = 330f;
    private static final float SIDE_DP = 28f;

    private Dialogs() {}

    /** A dialog in the device's light or dark dialog theme, as {@code light} says. */
    static AlertDialog.Builder builder(Context context, boolean light) {
        return new AlertDialog.Builder(context, light
                ? android.R.style.Theme_DeviceDefault_Light_Dialog_Alert
                : android.R.style.Theme_DeviceDefault_Dialog_Alert);
    }

    /**
     * Shows {@code dialog}. Its card's motion is MeeGone's own, from the frame, so the system's
     * window animation is off (ANIM-27); with animations removed it appears and goes at once
     * (A11Y-07, ADR 0039).
     */
    static void show(AlertDialog dialog) {
        Window window = dialog.getWindow();
        if (window != null) {
            window.setWindowAnimations(0);
            // MeeGone draws the scrim behind it.
            window.clearFlags(WindowManager.LayoutParams.FLAG_DIM_BEHIND);
            window.setGravity(Gravity.CENTER);
        }
        dialog.show();
    }

    /**
     * Draws {@code dialog}, already shown, in the theme's colours, with the focus ring in the
     * accent (A11Y-06).
     */
    static void colour(AlertDialog dialog, Palette palette) {
        Window window = dialog.getWindow();
        if (window == null || palette == null) {
            return;
        }
        int surface = palette.surface;
        int foreground = palette.foreground;
        int dim = palette.dim;
        int accent = palette.accent;
        float density = dialog.getContext().getResources().getDisplayMetrics().density;
        GradientDrawable card = new GradientDrawable();
        card.setColor(surface);
        card.setCornerRadius(CORNER_DP * density);
        window.setBackgroundDrawable(card);
        window.setDimAmount(0f);
        int screen = dialog.getContext().getResources().getDisplayMetrics().widthPixels;
        int width = Math.min(Math.round(MAX_WIDTH_DP * density),
                screen - 2 * Math.round(SIDE_DP * density));
        window.setLayout(width, ViewGroup.LayoutParams.WRAP_CONTENT);
        // Some devices' themes move it to the foot as it shows.
        window.setGravity(Gravity.CENTER);
        View decor = window.getDecorView();
        if (decor instanceof ViewGroup) {
            FocusRing.attach((ViewGroup) decor).colour(accent, surface);
        }
        int titleId = dialog.getContext().getResources()
                .getIdentifier("alertTitle", "id", "android");
        if (titleId != 0) {
            View title = window.findViewById(titleId);
            if (title instanceof TextView) {
                ((TextView) title).setTextColor(foreground);
            }
        }
        View message = window.findViewById(android.R.id.message);
        if (message instanceof TextView) {
            ((TextView) message).setTextColor(foreground);
        }
        for (int which : new int[] {
            AlertDialog.BUTTON_POSITIVE, AlertDialog.BUTTON_NEGATIVE, AlertDialog.BUTTON_NEUTRAL,
        }) {
            Button button = dialog.getButton(which);
            if (button != null) {
                button.setTextColor(accent);
                button.setBackground(SettingsRows.ripple(foreground));
                // Some devices' dialog buttons are shorter (A11Y-02).
                button.setMinHeight(A11y.targetPx(button));
                button.setMinimumHeight(A11y.targetPx(button));
                button.setMinWidth(A11y.targetPx(button));
                button.setMinimumWidth(A11y.targetPx(button));
            }
        }
        ListView list = dialog.getListView();
        if (list != null) {
            list.setSelector(SettingsRows.ripple(foreground));
            for (int i = 0; i < list.getChildCount(); i++) {
                colourItem(list.getChildAt(i), foreground, dim, accent);
            }
            // Rows the list adds as it scrolls.
            list.setOnHierarchyChangeListener(new ViewGroup.OnHierarchyChangeListener() {
                @Override
                public void onChildViewAdded(View parent, View child) {
                    colourItem(child, foreground, dim, accent);
                }

                @Override
                public void onChildViewRemoved(View parent, View child) {}
            });
            Themed.scrolling(list, dim);
        }
    }

    /** One text of the dialog's own, such as the licences, in the text colour. */
    static void colourText(TextView text, int foreground) {
        text.setTextColor(foreground);
    }

    /** A field in the dialog: its text, its hint in the secondary colour, and the accent. */
    static void colourField(EditText field, int foreground, int dim, int accent) {
        field.setTextColor(foreground);
        field.setHintTextColor(dim);
        field.setBackgroundTintList(ColorStateList.valueOf(accent));
        Themed.textField(field, accent);
    }

    /** A choice in a list: its text, and its radio button in the accent when chosen. */
    private static void colourItem(View item, int foreground, int dim, int accent) {
        if (item instanceof TextView) {
            ((TextView) item).setTextColor(foreground);
        }
        if (item instanceof CheckedTextView) {
            int[][] states = {{android.R.attr.state_checked}, {}};
            ((CheckedTextView) item).setCheckMarkTintList(
                    new ColorStateList(states, new int[] {accent, dim}));
        }
    }
}
