package io.github.twonet.meegone;

import android.os.Build;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.inputmethod.InputMethodManager;

/** Raises and lowers the on-screen keyboard for a field MeeGone draws (SRCH-01, FOLD-03). */
final class Keyboards {
    private Keyboards() {}

    /** Raises the keyboard for {@code field}, once it has the focus. */
    static void show(View field) {
        if (!field.hasFocus()) {
            return;
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            WindowInsetsController controller = field.getWindowInsetsController();
            if (controller != null) {
                controller.show(WindowInsets.Type.ime());
                return;
            }
        }
        InputMethodManager keyboards =
                field.getContext().getSystemService(InputMethodManager.class);
        if (keyboards != null) {
            keyboards.showSoftInput(field, InputMethodManager.SHOW_IMPLICIT);
        }
    }

    /** Lowers the keyboard {@code field} raised, if it is up. */
    static void hide(View field) {
        InputMethodManager keyboards =
                field.getContext().getSystemService(InputMethodManager.class);
        if (keyboards != null) {
            keyboards.hideSoftInputFromWindow(field.getWindowToken(), 0);
        }
    }
}
