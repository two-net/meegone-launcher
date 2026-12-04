package io.github.twonet.meegone;

/**
 * The theme's colours as the last frame gave them (THEME-03): SRS 5.3's and those ADR 0045
 * adds. Every colour the host draws comes from here, or from the frame, so each pairing is one
 * of those the Rust app's tests hold to their contrast (A11Y-03). It is immutable: a new one is
 * made when any colour changes, so a view tells by {@link #equals} whether to colour itself
 * again.
 */
final class Palette {
    final int background;
    final int surface;
    /** A raised surface on a surface: ghost pills, a focused field, the Region list. */
    final int surface2;
    final int foreground;
    final int dim;
    final int divider;
    final int accent;
    /** Text and glyphs on the accent, such as a filled pill's label. */
    final int onAccent;
    /** What removes or uninstalls: the ✕'s disc and a menu's Uninstall. */
    final int danger;
    /** The ✕ on its disc. */
    final int onDanger;
    /** A switch's track while it is off. */
    final int switchOff;
    /** The shadow under what floats over the page, with its alpha. */
    final int shadow;
    /** The ring around an icon on a Recent card, with its alpha. */
    final int iconRing;
    /** The scrim's opacity, 0 to 255. */
    final int scrim;

    Palette(int background, int surface, int surface2, int foreground, int dim, int divider,
            int accent, int onAccent, int danger, int onDanger, int switchOff, int shadow,
            int iconRing, int scrim) {
        this.background = background;
        this.surface = surface;
        this.surface2 = surface2;
        this.foreground = foreground;
        this.dim = dim;
        this.divider = divider;
        this.accent = accent;
        this.onAccent = onAccent;
        this.danger = danger;
        this.onDanger = onDanger;
        this.switchOff = switchOff;
        this.shadow = shadow;
        this.iconRing = iconRing;
        this.scrim = scrim;
    }

    private int[] all() {
        return new int[] {
            background, surface, surface2, foreground, dim, divider, accent, onAccent, danger,
            onDanger, switchOff, shadow, iconRing, scrim,
        };
    }

    @Override
    public boolean equals(Object other) {
        return other instanceof Palette
                && java.util.Arrays.equals(all(), ((Palette) other).all());
    }

    @Override
    public int hashCode() {
        return java.util.Arrays.hashCode(all());
    }

    /**
     * Lifts {@code view} over the page with the theme's shadow (SRS 5.2, ADR 0045): a menu, a
     * dialog's card, a pill at the foot of the views, the banner or an open folder.
     */
    void lift(android.view.View view, float elevationDp) {
        view.setElevation(elevationDp * view.getResources().getDisplayMetrics().density);
        view.setOutlineAmbientShadowColor(shadow);
        view.setOutlineSpotShadowColor(shadow);
    }
}
