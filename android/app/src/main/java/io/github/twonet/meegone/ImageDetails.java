package io.github.twonet.meegone;

import android.content.Context;
import android.content.res.Resources;
import android.graphics.Bitmap;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.os.Handler;
import android.os.Looper;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.View;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;
import java.io.File;

/**
 * The image details screen (WALL-15, ADR 0031, ADR 0045). It slides over the home views in the
 * background colour: today's lock-screen image across the top, centre-cropped, 56 % of the
 * screen's height and at least 300 dp, fading into the background at its foot, with Back on a
 * disc over it; then its title in large light type, its attribution as the source provides it
 * (LEGAL-03), its date and region, the update status that Settings shows too (WALL-16), the
 * pills More info, Update now, Past week, Unpin while the image is pinned, and Settings
 * (WALL-17), and a note on what MeeGone does with the image. It scrolls, so nothing overlaps at
 * large text sizes (A11Y-04).
 *
 * <p>The Rust app decides what it shows; this view reads it again only when the frame's revision
 * changes. Every text is set as plain text: never as HTML, and with no links made clickable
 * (SEC-02). More info shows only while the image has a link and a browser can open it.
 */
final class ImageDetails extends Scroll {
    // The fields of nativeImageDetails, mirrored in src/android.rs: the title, the attribution,
    // the date, the region's tag, the image's file relative to the app's files folder, the
    // image's key, "1" while More info is offered, and "1" while the image is pinned.
    static final int FIELDS = 8;
    private static final int TITLE = 0;
    private static final int ATTRIBUTION = 1;
    private static final int DATE = 2;
    private static final int REGION = 3;
    private static final int PATH = 4;
    private static final int KEY = 5;
    private static final int MORE_INFO = 6;
    private static final int PINNED = 7;
    private static final String OFFERED = "1";

    /** The title, light, then the attribution, the details and the note (ADR 0045). */
    private static final float TITLE_SP = 24f;
    private static final float CREDIT_SP = 14f;
    private static final float META_SP = 13f;
    private static final float NOTE_SP = 12.5f;
    private static final int LIGHT = 300;
    /** The side margins (ADR 0045). */
    private static final float MARGIN_DP = 20f;
    private static final float GAP_DP = 8f;
    /** The image is this share of the screen's height, and never shorter than the least. */
    private static final float IMAGE_SHARE = 0.56f;
    private static final float MIN_IMAGE_DP = 300f;
    /** The fade into the background covers this share of the image, from its foot. */
    private static final float FADE_SHARE = 0.4f;
    /** The text starts this far up over the fade. */
    private static final float OVERLAP_DP = 30f;
    private static final float NOTE_CORNER_DP = 12f;
    /** How faint a pill that takes no input is drawn. */
    private static final float DISABLED_ALPHA = 0.38f;

    /** What the user did here. */
    interface Listener {
        /** More info was tapped (WALL-15). */
        void moreInfo();

        /** Update now was tapped (WALL-11). */
        void updateNow();

        /** Unpin was tapped: today's image comes back (WALL-17). */
        void unpin();

        /** Past week was tapped (WALL-17). */
        void pastImages();

        /** Settings was tapped. */
        void settings();
    }

    /** The folder MeeGone's files are in, which the image's path is relative to. */
    private final File files;
    private final Handler main = new Handler(Looper.getMainLooper());
    private final float density;
    private final Photo photo;
    private final ImageView image;
    private final View fade;
    private final SheetHeader header;
    private final LinearLayout body;
    private final TextView title;
    private final TextView attribution;
    private final TextView dateRegion;
    private final TextView updated;
    private final TextView problem;
    private final TextView moreInfo;
    private final TextView unpin;
    private final TextView updateNow;
    private final TextView pastImages;
    private final TextView settings;
    private final TextView note;
    private final GradientDrawable noteBox = new GradientDrawable();
    /** The image as of the last fill: its file and its key. */
    private String path = "";
    private String key = "";
    private Palette palette;

    ImageDetails(Context context, Listener listener, Runnable goBack) {
        super(context);
        files = context.getFilesDir();
        density = getResources().getDisplayMetrics().density;
        // Touches on it stay there.
        setClickable(true);
        A11y.notAButton(this);
        setFillViewport(true);
        setAccessibilityPaneTitle(getResources().getString(R.string.image_of_the_day));

        LinearLayout content = new LinearLayout(context);
        content.setOrientation(LinearLayout.VERTICAL);
        content.setPadding(0, 0, 0, dp(MARGIN_DP * 2));

        // The image, its fade into the background, and Back over it, first for screen readers.
        FrameLayout hero = new FrameLayout(context);
        photo = new Photo(context);
        image = new ImageView(context);
        image.setScaleType(ImageView.ScaleType.CENTER_CROP);
        photo.addView(image, new FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT));
        fade = new View(context);
        fade.setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
        photo.addView(fade, new FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT, 0, Gravity.BOTTOM));
        hero.addView(photo, new FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.WRAP_CONTENT));
        header = new SheetHeader(context, 0, true, goBack);
        hero.addView(header, new FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.WRAP_CONTENT,
                Gravity.TOP));
        content.addView(hero, matchWidth());

        // Over the fade's foot, above the image.
        body = new LinearLayout(context);
        body.setOrientation(LinearLayout.VERTICAL);
        int margin = dp(MARGIN_DP);
        body.setPadding(margin, 0, margin, 0);
        LinearLayout.LayoutParams bodyParams = matchWidth();
        bodyParams.topMargin = -dp(OVERLAP_DP);
        content.addView(body, bodyParams);
        body.setTranslationZ(1f);

        title = text(context, body, TITLE_SP, 0);
        title.setTypeface(Typeface.create(Typeface.DEFAULT, LIGHT, false));
        title.setAccessibilityHeading(true);
        // LEGAL-03: in full, never cut short.
        attribution = text(context, body, CREDIT_SP, dp(4));
        dateRegion = text(context, body, META_SP, dp(GAP_DP));
        // WALL-16: as Settings says it.
        updated = text(context, body, META_SP, dp(2));
        problem = text(context, body, META_SP, dp(2));
        problem.setVisibility(GONE);

        PillFlow actions = new PillFlow(context);
        moreInfo = pill(context, actions, R.string.image_more_info);
        moreInfo.setOnClickListener(view -> listener.moreInfo());
        moreInfo.setVisibility(GONE);
        updateNow = pill(context, actions, R.string.image_update_now);
        updateNow.setOnClickListener(view -> listener.updateNow());
        pastImages = pill(context, actions, R.string.image_past_week);
        pastImages.setOnClickListener(view -> listener.pastImages());
        unpin = pill(context, actions, R.string.image_unpin);
        unpin.setOnClickListener(view -> listener.unpin());
        unpin.setVisibility(GONE);
        settings = pill(context, actions, R.string.image_open_settings);
        settings.setOnClickListener(view -> listener.settings());
        LinearLayout.LayoutParams actionsParams = matchWidth();
        actionsParams.topMargin = dp(12);
        body.addView(actions, actionsParams);

        note = text(context, body, NOTE_SP, dp(12));
        note.setText(R.string.image_details_note);
        int noteSide = dp(14);
        note.setPadding(noteSide, dp(12), noteSide, dp(12));
        noteBox.setCornerRadius(dp(NOTE_CORNER_DP));
        note.setBackground(noteBox);

        addView(content, new LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT));
    }

    /** A line of text, {@code top} below the one before. */
    private TextView text(Context context, LinearLayout parent, float sp, int top) {
        TextView text = new TextView(context);
        text.setTextSize(TypedValue.COMPLEX_UNIT_SP, sp);
        // SEC-02: what the feed sent is only ever text.
        text.setLinksClickable(false);
        LinearLayout.LayoutParams params = matchWidth();
        params.topMargin = top;
        parent.addView(text, params);
        return text;
    }

    /** A pill that does something when tapped (A11Y-02), at the end of {@code parent}. */
    private static TextView pill(Context context, PillFlow parent, int label) {
        TextView pill = Pills.make(context, label, Pills.NORMAL);
        parent.addView(pill);
        return pill;
    }

    /** The screen's top, inside the safe area, which Back keeps clear of. */
    void setTopInset(int top) {
        header.setPadding(header.getPaddingLeft(), top + dp(4), header.getPaddingRight(),
                header.getPaddingBottom());
    }

    /** Shows the screen from the top, as it opens. */
    void opened() {
        scrollTo(0, 0);
    }

    /**
     * Lets the decoded image go once the screen hides (PERF-07, ADR 0041). The next {@link
     * #fill} decodes it again.
     */
    void closed() {
        path = "";
        key = "";
        image.setImageDrawable(null);
    }

    /** Shows the image and its details, in {@link #FIELDS} fields. */
    void fill(String[] fields) {
        if (fields == null || fields.length < FIELDS) {
            return;
        }
        title.setText(fields[TITLE]);
        attribution.setText(fields[ATTRIBUTION]);
        String line = dateAndRegion(getResources(), fields[DATE], regionName(fields[REGION]));
        dateRegion.setText(line);
        dateRegion.setVisibility(line.isEmpty() ? GONE : VISIBLE);
        moreInfo.setVisibility(OFFERED.equals(fields[MORE_INFO]) ? VISIBLE : GONE);
        unpin.setVisibility(OFFERED.equals(fields[PINNED]) ? VISIBLE : GONE);
        if (!fields[KEY].equals(key)) {
            path = fields[PATH];
            key = fields[KEY];
            decode();
        }
    }

    /**
     * Shows the status line, in {@link ImageSettings#STATUS_FIELDS} fields, as Settings does, or
     * hides it with null (WALL-16).
     */
    void showStatus(String[] status) {
        boolean shown = status != null && status.length >= ImageSettings.STATUS_FIELDS;
        Resources res = getResources();
        updated.setText(shown ? ImageSettings.updatedLine(res, status) : null);
        updated.setVisibility(shown ? VISIBLE : GONE);
        // While pinned, that is what the line says, in place of the checks (WALL-17).
        String line = !shown
                ? null
                : ImageSettings.pinned(status)
                        ? res.getString(R.string.image_pinned)
                        : ImageSettings.problemLine(res, status);
        problem.setText(line);
        problem.setVisibility(line != null ? VISIBLE : GONE);
    }

    /**
     * Update now as the frame gives it, {@code ImageSettings.UPDATE_NOW_*}, or negative while it
     * isn't offered (WALL-11).
     */
    void showUpdateNow(int update) {
        updateNow.setVisibility(update >= 0 ? VISIBLE : GONE);
        boolean running = update == ImageSettings.UPDATE_NOW_RUNNING;
        updateNow.setText(running ? R.string.image_updating : R.string.image_update_now);
        // Unpin is Update now too (WALL-17).
        for (TextView pill : new TextView[] {updateNow, unpin}) {
            if (pill.isEnabled() == running) {
                pill.setEnabled(!running);
                pill.setAlpha(running ? DISABLED_ALPHA : 1f);
            }
        }
    }

    /** The theme's colours (THEME-03). */
    void colour(Palette palette) {
        if (palette == null || palette.equals(this.palette)) {
            return;
        }
        this.palette = palette;
        setBackgroundColor(palette.background);
        Themed.scrolling(this, palette.dim);
        header.colour(palette);
        // From clear to the background, at the image's foot.
        fade.setBackground(new GradientDrawable(GradientDrawable.Orientation.TOP_BOTTOM,
                new int[] {palette.background & 0x00FFFFFF, palette.background}));
        title.setTextColor(palette.foreground);
        attribution.setTextColor(palette.dim);
        dateRegion.setTextColor(palette.dim);
        updated.setTextColor(palette.dim);
        problem.setTextColor(palette.foreground);
        Pills.colour(moreInfo, Pills.FILLED, palette);
        for (TextView pill : new TextView[] {updateNow, pastImages, unpin, settings}) {
            Pills.colour(pill, Pills.GHOST, palette);
        }
        noteBox.setColor(palette.surface);
        note.setTextColor(palette.dim);
    }

    /** "15 November · English (United Kingdom)", or whichever of the two there is. */
    private static String dateAndRegion(Resources res, String date, String region) {
        if (date.isEmpty() || region.isEmpty()) {
            return date.isEmpty() ? region : date;
        }
        return res.getString(R.string.image_date_region, date, region);
    }

    /**
     * The feed region's tag, such as {@code en-GB}, named in the device's language as it is
     * after the date (L10N-04).
     */
    private static String regionName(String tag) {
        return Regions.nameInSentence(tag);
    }

    /** Decodes the image as large as its box is now, behind the scenes. */
    private void decode() {
        String askedPath = path;
        String askedKey = key;
        int width = photo.getWidth();
        int height = photo.getHeight();
        if (width <= 0 || height <= 0) {
            // Not laid out yet: as wide as the screen.
            width = Math.max(1, getResources().getDisplayMetrics().widthPixels);
            height = photo.heightFor(width);
        }
        int boxWidth = width;
        int boxHeight = height;
        ImageCard.DECODER.execute(() -> {
            Bitmap bitmap = ImageCard.decode(new File(files, askedPath), boxWidth, boxHeight);
            main.post(() -> decoded(askedKey, bitmap));
        });
    }

    private void decoded(String askedKey, Bitmap bitmap) {
        if (!askedKey.equals(key)) {
            // Another image came meanwhile; its own decode follows.
            return;
        }
        // A file that is missing or isn't an image leaves no empty band, and the text starts
        // below Back.
        image.setImageBitmap(bitmap);
        photo.setVisibility(bitmap != null ? VISIBLE : GONE);
        LinearLayout.LayoutParams bodyParams = (LinearLayout.LayoutParams) body.getLayoutParams();
        int overlap = bitmap != null ? -dp(OVERLAP_DP) : 0;
        if (bodyParams.topMargin != overlap) {
            bodyParams.topMargin = overlap;
            body.setLayoutParams(bodyParams);
        }
    }

    private int dp(float value) {
        return Math.round(value * density);
    }

    private static LinearLayout.LayoutParams matchWidth() {
        return new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
    }

    /**
     * The image's box: {@link #IMAGE_SHARE} of the screen's height, and at least {@link
     * #MIN_IMAGE_DP}, its foot fading into the background. The title and the attribution say
     * what it shows, so screen readers skip it. When its size changes, as on rotation, the image
     * is decoded again for it.
     */
    private final class Photo extends FrameLayout {
        Photo(Context context) {
            super(context);
            setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS);
        }

        int heightFor(int width) {
            int screen = getResources().getDisplayMetrics().heightPixels;
            return Math.max(dp(MIN_IMAGE_DP), Math.round(screen * IMAGE_SHARE));
        }

        @Override
        protected void onMeasure(int widthMeasureSpec, int heightMeasureSpec) {
            int width = MeasureSpec.getSize(widthMeasureSpec);
            int height = heightFor(width);
            FrameLayout.LayoutParams fadeParams = (FrameLayout.LayoutParams) fade.getLayoutParams();
            int fadeHeight = Math.round(height * FADE_SHARE);
            if (fadeParams.height != fadeHeight) {
                fadeParams.height = fadeHeight;
            }
            super.onMeasure(MeasureSpec.makeMeasureSpec(width, MeasureSpec.EXACTLY),
                    MeasureSpec.makeMeasureSpec(height, MeasureSpec.EXACTLY));
        }

        @Override
        protected void onSizeChanged(int width, int height, int oldWidth, int oldHeight) {
            super.onSizeChanged(width, height, oldWidth, oldHeight);
            if (!key.isEmpty() && oldWidth > 0 && (width != oldWidth || height != oldHeight)) {
                decode();
            }
        }
    }
}
