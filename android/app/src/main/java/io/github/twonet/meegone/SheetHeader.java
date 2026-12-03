package io.github.twonet.meegone;

import android.content.Context;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.InsetDrawable;
import android.graphics.drawable.RippleDrawable;
import android.util.TypedValue;
import android.view.Gravity;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

/**
 * The top of a screen that slides over the home views (ADR 0045): Back, 48 dp each way
 * (A11Y-02), which does what the system's Back does, then the screen's name, 22 sp light, a
 * heading for screen readers. Over an image, Back sits on a disc in the surface colour, so it
 * is seen whatever the image (A11Y-03).
 */
final class SheetHeader extends LinearLayout {
    private static final int LIGHT = 300;
    private final ImageView back;
    private final TextView title;
    private final boolean overImage;
    private Palette palette;

    SheetHeader(Context context, int title, boolean overImage, Runnable goBack) {
        super(context);
        this.overImage = overImage;
        setOrientation(HORIZONTAL);
        setGravity(Gravity.CENTER_VERTICAL);
        float density = getResources().getDisplayMetrics().density;
        setPaddingRelative(Math.round(8 * density), Math.round(4 * density),
                Math.round(16 * density), Math.round(6 * density));
        back = new ImageView(context);
        back.setContentDescription(getResources().getString(R.string.navigate_back));
        back.setScaleType(ImageView.ScaleType.CENTER);
        back.setOnClickListener(view -> goBack.run());
        int target = A11y.targetPx(this);
        addView(back, new LayoutParams(target, target));
        this.title = new TextView(context);
        if (title != 0) {
            this.title.setText(title);
        }
        this.title.setTextSize(TypedValue.COMPLEX_UNIT_SP, 22);
        this.title.setTypeface(Typeface.create(Typeface.DEFAULT, LIGHT, false));
        this.title.setAccessibilityHeading(true);
        this.title.setPaddingRelative(Math.round(4 * density), 0, 0, 0);
        addView(this.title, new LayoutParams(0, LayoutParams.WRAP_CONTENT, 1f));
    }

    /** The screen's name. */
    TextView title() {
        return title;
    }

    /** Back, which takes a keyboard's focus first. */
    ImageView back() {
        return back;
    }

    /** Draws it in the theme's colours (THEME-03). */
    void colour(Palette palette) {
        if (palette.equals(this.palette)) {
            return;
        }
        this.palette = palette;
        title.setTextColor(palette.foreground);
        back.setImageDrawable(Glyphs.tinted(getContext(), R.drawable.glyph_back,
                palette.foreground));
        GradientDrawable disc = new GradientDrawable();
        disc.setShape(GradientDrawable.OVAL);
        disc.setColor(palette.surface);
        float density = getResources().getDisplayMetrics().density;
        int inset = Math.round(4 * density);
        back.setBackground(new RippleDrawable(SettingsRows.pressed(palette.foreground),
                overImage ? new InsetDrawable(disc, inset) : null,
                new InsetDrawable(oval(), inset)));
        if (overImage) {
            palette.lift(back, 2f);
        }
    }

    /** The ripple's mask, which only shapes it and is never drawn. */
    private static GradientDrawable oval() {
        GradientDrawable oval = new GradientDrawable();
        oval.setShape(GradientDrawable.OVAL);
        oval.setColor(Color.WHITE);
        return oval;
    }
}
