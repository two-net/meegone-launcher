package io.github.twonet.meegone;

import android.content.Context;
import android.content.res.Resources;
import android.graphics.Bitmap;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.RippleDrawable;
import android.os.Handler;
import android.os.Looper;
import android.util.TypedValue;
import android.view.Gravity;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * The past week's images (WALL-17, ADR 0032, ADR 0045). It slides over the home views in the
 * background colour, over the image details screen or Settings, which open it, under Back and
 * its name: today's image and the six before it, each as a card in the surface colour with 14 dp
 * corners, its 150 dp preview, its title, its attribution as the source provides it (LEGAL-03)
 * and its date, and a Pin pill, or Unpin for the pinned one. An image the source doesn't offer
 * as a wallpaper has no preview, and says so instead (LEGAL-04). It scrolls, so nothing overlaps
 * at large text sizes (A11Y-04).
 *
 * <p>The Rust app decides what it shows; this view reads it again only when the frame's revision
 * changes. Every text is set as plain text: never as HTML, and with no links made clickable
 * (SEC-02). Each preview is a JPEG the Rust app checked, decoded on {@link ImageCard}'s thread no
 * larger than it shows, and kept by its image's id until the screen hides.
 */
final class PastImages extends Scroll {
    // The fields of nativePastImages, mirrored in src/android.rs: two for the screen, "1" while
    // the week is being read and the last problem, then IMAGE_FIELDS for each image.
    private static final int HEADER_FIELDS = 2;
    private static final int LOADING = 0;
    private static final int PROBLEM = 1;
    private static final int IMAGE_FIELDS = 7;
    private static final int ID = 0;
    private static final int TITLE = 1;
    private static final int ATTRIBUTION = 2;
    private static final int DATE = 3;
    private static final int CURRENT = 4;
    private static final int ACTION = 5;
    private static final int PREVIEW = 6;
    private static final String SET = "1";
    // What an image offers, as nativePastImages names it.
    private static final String PIN = "pin";
    private static final String PIN_LATER = "later";
    private static final String PINNING = "pinning";
    private static final String UNPIN = "unpin";
    private static final String UNPINNING = "unpinning";
    private static final String NOT_OFFERED = "not-offered";

    /** A card's title, semibold, and its other lines, as on Events' image card (ADR 0045). */
    private static final float IMAGE_TITLE_SP = 15f;
    private static final float DETAIL_SP = 12.5f;
    private static final int SEMIBOLD = 600;
    /** Body text (SRS 5.2). */
    private static final float BODY_SP = 15f;
    private static final float ROW_DP = 56f;
    /** The side margins (SRS 5.2). */
    private static final float MARGIN_DP = 16f;
    private static final float GAP_DP = 8f;
    /** A card's corners, the room around its text, and the gap below it (ADR 0045). */
    private static final float CORNER_DP = 14f;
    private static final float TEXT_SIDE_DP = 14f;
    private static final float CARD_GAP_DP = 12f;
    /** A preview's height, the card's whole width wide. */
    private static final float PREVIEW_DP = 150f;
    private static final int MEDIUM = 500;
    /** How faint a pill that takes no input is drawn. */
    private static final float DISABLED_ALPHA = 0.38f;

    /** What the user did here. */
    interface Listener {
        /** The preview of the image at {@code index} as read at {@code revision}, or null. */
        byte[] preview(int revision, int index);

        /** Pin was tapped on the image at {@code index} as read at {@code revision}. */
        void pin(int revision, int index);

        /** Unpin was tapped: today's image comes back (WALL-11). */
        void unpin();

        /** Try again was tapped, after a problem. */
        void tryAgain();
    }

    private final Listener listener;
    private final Handler main = new Handler(Looper.getMainLooper());
    private final float density;
    private final SheetHeader header;
    private final TextView loading;
    private final LinearLayout problemRow;
    private final TextView problem;
    private final TextView tryAgain;
    private final LinearLayout cards;
    /** The previews decoded so far, by their image's id, until the screen hides. */
    private final Map<String, Bitmap> previews = new HashMap<>();
    /** The ids whose previews are being decoded. */
    private final Set<String> decoding = new HashSet<>();
    /** The cards as of the last fill, in order. */
    private final List<Card> shown = new ArrayList<>();
    private int revision = -1;
    private Palette palette;
    private int foreground = -1;
    private int dim = -1;
    private int accent = -1;

    PastImages(Context context, Listener listener, Runnable goBack) {
        super(context);
        this.listener = listener;
        density = getResources().getDisplayMetrics().density;
        // Touches on it stay there.
        setClickable(true);
        A11y.notAButton(this);
        setFillViewport(true);
        setAccessibilityPaneTitle(getResources().getString(R.string.image_past_week));

        LinearLayout content = new LinearLayout(context);
        content.setOrientation(LinearLayout.VERTICAL);
        content.setPadding(0, 0, 0, dp(MARGIN_DP));

        header = new SheetHeader(context, R.string.image_past_week, false, goBack);
        content.addView(header, matchWidth());
        loading = text(context, content, BODY_SP, dp(GAP_DP));
        loading.setText(R.string.image_past_loading);
        loading.setVisibility(GONE);

        problem = new TextView(context);
        problem.setTextSize(TypedValue.COMPLEX_UNIT_SP, BODY_SP);
        tryAgain = new TextView(context);
        tryAgain.setText(R.string.image_try_again);
        tryAgain.setOnClickListener(view -> listener.tryAgain());
        problemRow = withButton(context, problem, tryAgain);
        problemRow.setVisibility(GONE);
        content.addView(problemRow, matchWidth());

        cards = new LinearLayout(context);
        cards.setOrientation(LinearLayout.VERTICAL);
        int margin = dp(MARGIN_DP);
        cards.setPadding(margin, 0, margin, 0);
        content.addView(cards, matchWidth());

        addView(content, new LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT));
    }

    /** Shows the screen from the top, as it opens. */
    void opened() {
        scrollTo(0, 0);
    }

    /** Lets the decoded previews go once the screen hides (PERF-07). */
    void closed() {
        previews.clear();
        cards.removeAllViews();
        shown.clear();
        revision = -1;
    }

    /** Shows the past week as read at {@code revision}. */
    void fill(int revision, String[] fields) {
        if (fields == null || fields.length < HEADER_FIELDS) {
            return;
        }
        this.revision = revision;
        Resources res = getResources();
        int count = (fields.length - HEADER_FIELDS) / IMAGE_FIELDS;
        boolean busy = SET.equals(fields[LOADING]);
        // Loading shows only while there is nothing yet to look at.
        loading.setVisibility(busy && count == 0 ? VISIBLE : GONE);
        String why = Problems.text(res, fields[PROBLEM]);
        problem.setText(why == null ? null : res.getString(R.string.image_last_problem, why));
        problemRow.setVisibility(why == null ? GONE : VISIBLE);
        tryAgain.setEnabled(!busy);
        tryAgain.setTextColor(busy ? dim : accent);

        cards.removeAllViews();
        shown.clear();
        for (int index = 0; index < count; index++) {
            int at = HEADER_FIELDS + index * IMAGE_FIELDS;
            String[] image = new String[IMAGE_FIELDS];
            System.arraycopy(fields, at, image, 0, IMAGE_FIELDS);
            Card card = new Card(getContext(), index, image);
            shown.add(card);
            LinearLayout.LayoutParams cardParams = matchWidth();
            cardParams.bottomMargin = dp(CARD_GAP_DP);
            cards.addView(card, cardParams);
            if (SET.equals(image[PREVIEW])) {
                Bitmap preview = previews.get(image[ID]);
                if (preview != null) {
                    card.showPreview(preview);
                } else {
                    decode(index, image[ID]);
                }
            }
        }
    }

    /** Decodes the preview of the image at {@code index}, as large as its box, behind the scenes. */
    private void decode(int index, String id) {
        if (decoding.contains(id)) {
            return;
        }
        byte[] jpeg = listener.preview(revision, index);
        if (jpeg == null) {
            return;
        }
        decoding.add(id);
        int width = cards.getWidth() - cards.getPaddingLeft() - cards.getPaddingRight();
        if (width <= 0) {
            // Not laid out yet: as wide as the screen, less the side margins.
            width = Math.max(1, getResources().getDisplayMetrics().widthPixels - 2 * dp(MARGIN_DP));
        }
        int boxWidth = width;
        int boxHeight = previewHeight(width);
        ImageCard.DECODER.execute(() -> {
            Bitmap bitmap = ImageCard.decode(jpeg, boxWidth, boxHeight);
            main.post(() -> decoded(id, bitmap));
        });
    }

    private void decoded(String id, Bitmap bitmap) {
        decoding.remove(id);
        if (bitmap == null || revision < 0) {
            // Unreadable, or the screen hid meanwhile.
            return;
        }
        previews.put(id, bitmap);
        for (Card card : shown) {
            if (card.id.equals(id)) {
                card.showPreview(bitmap);
            }
        }
    }

    /** The theme's colours (THEME-03). */
    void colour(Palette palette) {
        if (palette == null || palette.equals(this.palette)) {
            return;
        }
        this.palette = palette;
        foreground = palette.foreground;
        dim = palette.dim;
        accent = palette.accent;
        setBackgroundColor(palette.background);
        Themed.scrolling(this, dim);
        header.colour(palette);
        loading.setTextColor(dim);
        problem.setTextColor(foreground);
        tryAgain.setTextColor(tryAgain.isEnabled() ? accent : dim);
        tryAgain.setBackground(ripple());
        for (Card card : shown) {
            card.colour();
        }
    }

    private RippleDrawable ripple() {
        return SettingsRows.ripple(foreground);
    }

    /** A preview's height for {@code width}: {@link #PREVIEW_DP}, or less if it is narrower. */
    private int previewHeight(int width) {
        return Math.max(1, Math.min(width, dp(PREVIEW_DP)));
    }

    /** A line of text at the side margins, {@code top} below the one before. */
    private TextView text(Context context, LinearLayout parent, float sp, int top) {
        TextView text = new TextView(context);
        text.setTextSize(TypedValue.COMPLEX_UNIT_SP, sp);
        // SEC-02: what the feed sent is only ever text.
        text.setLinksClickable(false);
        LinearLayout.LayoutParams params = matchWidth();
        int margin = dp(MARGIN_DP);
        params.setMargins(margin, top, margin, 0);
        parent.addView(text, params);
        return text;
    }

    /** A message with a button at its end, such as Try again. */
    private LinearLayout withButton(Context context, TextView text, TextView button) {
        LinearLayout row = new LinearLayout(context);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setMinimumHeight(dp(ROW_DP));
        int margin = dp(MARGIN_DP);
        // The button ends the row, on the right or, right to left, on the left (L10N-02).
        row.setPaddingRelative(margin, 0, 0, 0);
        row.addView(text, new LinearLayout.LayoutParams(0, LayoutParams.WRAP_CONTENT, 1f));
        button.setTextSize(TypedValue.COMPLEX_UNIT_SP, BODY_SP + 1);
        button.setTypeface(Typeface.create(Typeface.DEFAULT, MEDIUM, false));
        button.setGravity(Gravity.CENTER);
        button.setMinHeight(dp(A11y.TARGET_DP));
        button.setMinWidth(dp(A11y.TARGET_DP));
        button.setPadding(margin, 0, margin, 0);
        row.addView(button, new LinearLayout.LayoutParams(
                LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT));
        return row;
    }

    private int dp(float value) {
        return Math.round(value * density);
    }

    private static LinearLayout.LayoutParams matchWidth() {
        return new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
    }

    /**
     * One of the week's images, a card: its preview across the top, its title, attribution and
     * date, then what it offers as a pill, or why it offers nothing.
     */
    private final class Card extends LinearLayout {
        final String id;
        private final String action;
        private final GradientDrawable plate = new GradientDrawable();
        private final FrameLayout box;
        private final ImageView preview;
        private final TextView name;
        private final TextView attribution;
        private final TextView date;
        private final TextView row;
        /** Why it offers nothing, in place of the pill, or null (LEGAL-04). */
        private TextView why;

        Card(Context context, int index, String[] image) {
            super(context);
            setOrientation(VERTICAL);
            plate.setCornerRadius(dp(CORNER_DP));
            setBackground(plate);
            // The preview keeps to the corners.
            setClipToOutline(true);
            id = image[ID];
            action = image[ACTION];
            Resources res = getResources();
            int side = dp(TEXT_SIDE_DP);

            box = new FrameLayout(context) {
                @Override
                protected void onMeasure(int widthMeasureSpec, int heightMeasureSpec) {
                    int width = MeasureSpec.getSize(widthMeasureSpec);
                    super.onMeasure(MeasureSpec.makeMeasureSpec(width, MeasureSpec.EXACTLY),
                            MeasureSpec.makeMeasureSpec(previewHeight(width), MeasureSpec.EXACTLY));
                }
            };
            // The title says what it shows, so screen readers skip it.
            box.setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS);
            preview = new ImageView(context);
            preview.setScaleType(ImageView.ScaleType.CENTER_CROP);
            box.addView(preview, new FrameLayout.LayoutParams(
                    FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT));
            // Until its preview is decoded, or if it has none, it takes no room.
            box.setVisibility(GONE);
            addView(box, matchWidth());

            name = line(context, IMAGE_TITLE_SP, dp(12), side);
            name.setTypeface(Typeface.create(Typeface.DEFAULT, SEMIBOLD, false));
            name.setText(image[TITLE]);
            // LEGAL-03: in full, never cut short.
            attribution = line(context, DETAIL_SP, dp(2), side);
            attribution.setText(image[ATTRIBUTION]);
            date = line(context, DETAIL_SP, dp(2), side);
            String when = image[DATE];
            if (SET.equals(image[CURRENT])) {
                String here = res.getString(R.string.image_on_lock_screen);
                when = when.isEmpty()
                        ? here
                        : res.getString(R.string.image_date_on_lock_screen, when);
            }
            date.setText(when);
            date.setVisibility(when.isEmpty() ? GONE : VISIBLE);

            row = Pills.make(context, 0, Pills.SMALL);
            switch (action) {
                case PIN:
                case PIN_LATER:
                    row.setText(R.string.image_pin);
                    // A11Y-01: "Pin Step into the great outdoors", not just "Pin".
                    row.setContentDescription(res.getString(R.string.image_pin_named, image[TITLE]));
                    row.setOnClickListener(view -> listener.pin(revision, index));
                    break;
                case PINNING:
                    row.setText(R.string.image_pinning);
                    break;
                case UNPIN:
                    row.setText(R.string.image_unpin);
                    row.setContentDescription(
                            res.getString(R.string.image_unpin_named, image[TITLE]));
                    row.setOnClickListener(view -> listener.unpin());
                    break;
                case UNPINNING:
                    row.setText(R.string.image_unpinning);
                    break;
                case NOT_OFFERED:
                default:
                    break;
            }
            row.setEnabled(PIN.equals(action) || UNPIN.equals(action));
            LinearLayout.LayoutParams rowParams = new LinearLayout.LayoutParams(
                    LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT);
            rowParams.setMarginStart(side - dp(4));
            rowParams.topMargin = dp(4);
            rowParams.bottomMargin = dp(6);
            addView(row, rowParams);
            if (!isOffer(action)) {
                // Not a button: it only says why there is none (LEGAL-04).
                row.setVisibility(GONE);
                why = line(context, DETAIL_SP, dp(8), side);
                why.setText(R.string.image_not_offered);
                ((LinearLayout.LayoutParams) why.getLayoutParams()).bottomMargin = side;
            }
            colour();
        }

        /** Whether {@code action} is one this card shows as a pill, busy or not. */
        private boolean isOffer(String action) {
            return PIN.equals(action) || PIN_LATER.equals(action) || PINNING.equals(action)
                    || UNPIN.equals(action) || UNPINNING.equals(action);
        }

        /** A line of the card's text, {@code top} below the one before, {@code side} in. */
        private TextView line(Context context, float sp, int top, int side) {
            TextView line = new TextView(context);
            line.setTextSize(TypedValue.COMPLEX_UNIT_SP, sp);
            // SEC-02: what the feed sent is only ever text.
            line.setLinksClickable(false);
            LinearLayout.LayoutParams params = matchWidth();
            params.setMargins(side, top, side, 0);
            addView(line, params);
            return line;
        }

        void showPreview(Bitmap bitmap) {
            preview.setImageBitmap(bitmap);
            box.setVisibility(VISIBLE);
        }

        void colour() {
            if (palette == null) {
                return;
            }
            plate.setColor(palette.surface);
            name.setTextColor(palette.foreground);
            attribution.setTextColor(palette.dim);
            date.setTextColor(palette.dim);
            if (why != null) {
                why.setTextColor(palette.dim);
            }
            boolean button = PIN.equals(action) || UNPIN.equals(action);
            // Pin is what the card is for; Unpin, as elsewhere, is a ghost pill.
            Pills.colour(row, UNPIN.equals(action) || UNPINNING.equals(action)
                    ? Pills.GHOST
                    : Pills.FILLED, palette);
            row.setAlpha(button ? 1f : DISABLED_ALPHA);
            if (row.isClickable() != button) {
                row.setClickable(button);
            }
        }
    }
}
