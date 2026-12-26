package com.mazedev.island2;

import android.content.Context;
import android.graphics.Path;
import android.graphics.Rect;
import android.graphics.RectF;
import android.os.Build;
import android.view.DisplayCutout;
import android.view.WindowManager;
import android.view.WindowMetrics;

/** Lines the island up with the camera, using the outline Android has of the hole in the screen. */
final class Fit {
    /** Once, for a new install. Never touches a position someone picked. */
    static void first(Context c, WindowManager windows) {
        if (!Prefs.store(c).contains("offset_x") && !Prefs.store(c).contains("offset_y")) toCamera(c, windows);
    }

    /** False when the phone has no camera hole, or says nothing about it. */
    static boolean toCamera(Context c, WindowManager windows) {
        float density = c.getResources().getDisplayMetrics().density;
        WindowMetrics metrics = windows.getMaximumWindowMetrics();
        Rect screen = metrics.getBounds();
        DisplayCutout cutout = metrics.getWindowInsets().getDisplayCutout();
        if (cutout == null || screen.width() > screen.height()) return false;
        RectF hole = new RectF(cutout.getBoundingRectTop());
        if (Build.VERSION.SDK_INT >= 31) {
            // The exact outline. The rectangle above usually reaches up to the edge of the screen.
            Path path = cutout.getCutoutPath();
            RectF exact = new RectF();
            if (path != null) path.computeBounds(exact, true);
            if (!exact.isEmpty() && exact.top < screen.height() / 4f && exact.bottom < screen.height() / 4f) hole = exact;
        }
        float size = Math.min(hole.width(), hole.height()) / density;
        // Wider than a coin is a notch, not a hole.
        if (hole.isEmpty() || size < 8 || hole.width() / density > 70) return false;
        size = hole.width() / density <= 48 ? hole.width() / density : size;
        float x = hole.centerX() / density - screen.width() / density / 2;
        float y = hole.bottom / density - size / 2;
        // A hair larger, so no ring of screen shows around the camera.
        set(c, "hole", size + 2);
        set(c, "offset_x", x);
        set(c, "offset_y", Math.max(0, y - value(c, "height") / 2));
        return true;
    }

    private static void set(Context c, String key, float value) {
        for (Prefs.Spec s : Prefs.specs()) {
            if (s.key.equals(key)) Prefs.set(c, s, Math.min(s.max, Math.max(s.min, value)));
        }
    }

    private static float value(Context c, String key) {
        for (Prefs.Spec s : Prefs.specs()) if (s.key.equals(key)) return Prefs.get(c, s);
        return 0;
    }

    private Fit() {}
}
