package io.github.twonet.meegone;

import android.content.res.Resources;

/**
 * A folder's name as it shows (FOLD-03, FOLD-07): the one the user gave it, or else its apps'
 * shared category, such as "Games", or else "Folder", in the user's language (L10N-01). Only
 * the user's name is saved, so the others follow the language and the folder's apps.
 */
final class FolderNames {
    /** No category, as Android's {@code ApplicationInfo.CATEGORY_UNDEFINED}. */
    static final int NONE = -1;

    /** The category names, by Android's {@code ApplicationInfo.CATEGORY_*} number from 0. */
    private static final int[] CATEGORIES = {
        R.string.folder_category_game,
        R.string.folder_category_audio,
        R.string.folder_category_video,
        R.string.folder_category_image,
        R.string.folder_category_social,
        R.string.folder_category_news,
        R.string.folder_category_maps,
        R.string.folder_category_productivity,
        R.string.folder_category_accessibility,
    };

    private FolderNames() {}

    /** The name a folder named {@code name}, "" for none, of {@code category} shows. */
    static String of(Resources res, String name, int category) {
        if (name != null && !name.isEmpty()) {
            return name;
        }
        return category >= 0 && category < CATEGORIES.length
                ? res.getString(CATEGORIES[category])
                : res.getString(R.string.folder);
    }
}
