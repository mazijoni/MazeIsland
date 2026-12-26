package com.mazedev.island2;

import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.Typeface;
import android.net.Uri;

import java.util.Locale;

/**
 * A website among the shortcuts, kept in the same list as the apps as {@code web:<address>|<name>}. Both parts are
 * encoded, so they can't contain the comma that separates shortcuts.
 */
final class Site {
    private static final String PREFIX = "web:";

    final String url, name;

    private Site(String url, String name) {
        this.url = url;
        this.name = name;
    }

    static boolean is(String shortcut) {
        return shortcut.startsWith(PREFIX);
    }

    static Site read(String shortcut) {
        String[] parts = shortcut.substring(PREFIX.length()).split("\\|", 2);
        String url = Uri.decode(parts[0]);
        return new Site(url, parts.length > 1 ? Uri.decode(parts[1]) : url);
    }

    /** Turns what someone typed ("vg.no") into a shortcut, or null when it isn't a web address. */
    static String shortcut(String typed, String name) {
        String url = typed.trim();
        if (!url.contains("://")) url = "https://" + url;
        Uri uri = Uri.parse(url);
        String scheme = String.valueOf(uri.getScheme()).toLowerCase(Locale.ROOT), host = uri.getHost();
        if (!scheme.equals("https") && !scheme.equals("http")) return null;
        if (host == null || url.contains(" ") || !(host.contains(".") || host.equals("localhost")) || host.startsWith(".") || host.endsWith(".")) {
            return null;
        }
        String shown = name.trim().isEmpty() ? host.replaceFirst("^www\\.", "") : name.trim();
        return PREFIX + Uri.encode(url) + "|" + Uri.encode(shown);
    }

    /** The first letter on a color of its own. Real site icons would need internet access, which the app doesn't have. */
    Bitmap icon(int size) {
        Bitmap b = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888);
        Canvas c = new Canvas(b);
        int hue = Math.floorMod(String.valueOf(Uri.parse(url).getHost()).hashCode() * 47, 360);
        Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
        p.setColor(Color.HSVToColor(new float[]{hue, 0.62f, 0.72f}));
        c.drawCircle(size / 2f, size / 2f, size / 2f, p);
        p.setColor(Color.WHITE);
        p.setTextAlign(Paint.Align.CENTER);
        p.setTypeface(Typeface.create(Typeface.DEFAULT, 600, false));
        p.setTextSize(size * 0.5f);
        String letter = name.isEmpty() ? "?" : name.substring(0, name.offsetByCodePoints(0, 1)).toUpperCase(Locale.getDefault());
        c.drawText(letter, size / 2f, size / 2f - (p.ascent() + p.descent()) / 2, p);
        return b;
    }
}
