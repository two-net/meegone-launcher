package io.github.twonet.meegone;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.drawable.Drawable;
import android.widget.ImageView;

/**
 * An app's icon in a view of its own, such as an Events row's or a hidden app's. Every view
 * shares an app's drawable (APPS-09), and the grid, folders and Recent set its bounds and filter
 * as they draw it, so this sets them again each time it draws: the whole view inside its
 * padding, unfiltered. An {@link ImageView} sets them only when laid out, so it would draw the
 * icon wherever the last view to draw it left it.
 */
final class IconView extends ImageView {
    IconView(Context context) {
        super(context);
        setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
    }

    @Override
    protected void onDraw(Canvas canvas) {
        Drawable icon = getDrawable();
        if (icon == null) {
            return;
        }
        icon.setBounds(getPaddingLeft(), getPaddingTop(), getWidth() - getPaddingRight(),
                getHeight() - getPaddingBottom());
        icon.setColorFilter(null);
        icon.draw(canvas);
    }
}
