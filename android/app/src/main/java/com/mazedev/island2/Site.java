package com.mazedev.island2;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.BitmapShader;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Matrix;
import android.graphics.Paint;
import android.graphics.RectF;
import android.graphics.Shader;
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

    /** Turns what someone typed ("vg.no") into an address, or null when it isn't one. */
    static String address(String typed) {
        String url = typed.trim();
        if (!url.contains("://")) url = "https://" + url;
        Uri uri = Uri.parse(url);
        String scheme = String.valueOf(uri.getScheme()).toLowerCase(Locale.ROOT), host = uri.getHost();
        if (!scheme.equals("https") && !scheme.equals("http")) return null;
        if (host == null || url.contains(" ") || !(host.contains(".") || host.equals("localhost")) || host.startsWith(".") || host.endsWith(".")) {
            return null;
        }
        return url;
    }

    /** The same, as a shortcut. Without a name it's called what the address is. */
    static String shortcut(String typed, String name) {
        String url = address(typed);
        if (url == null) return null;
        String shown = name.trim().isEmpty() ? String.valueOf(Uri.parse(url).getHost()).replaceFirst("^www\\.", "") : name.trim();
        return PREFIX + Uri.encode(url) + "|" + Uri.encode(shown);
    }

    /** The site's own icon as a circle, or a letter until there is one. */
    static Bitmap icon(Context context, String url, String name, int size) {
        Bitmap own = Web.icon(context, url);
        return own == null ? letter(url, name, size) : round(own, size);
    }

    private static Bitmap round(Bitmap own, int size) {
        Bitmap b = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888);
        Canvas c = new Canvas(b);
        Paint p = new Paint(Paint.ANTI_ALIAS_FLAG | Paint.FILTER_BITMAP_FLAG);
        int w = own.getWidth(), h = own.getHeight(), seen = 0, light = 0, clear = 0;
        for (int y = 0; y < 16; y++) {
            for (int x = 0; x < 16; x++) {
                int px = own.getPixel(w * x / 16 + w / 32, h * y / 16 + h / 32);
                if (Color.alpha(px) < 128) {
                    clear++;
                } else {
                    seen++;
                    if (Color.luminance(px) > 0.8f) light++;
                }
            }
        }
        RectF all = new RectF(0, 0, size, size);
        // An icon that fills its square is cut round. One with a shape of its own is put on a plate it stands out from.
        boolean fills = clear == 0 && w >= 48;
        if (fills) {
            BitmapShader shader = new BitmapShader(own, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP);
            Matrix m = new Matrix();
            float scale = size / (float) Math.min(w, h);
            m.setScale(scale, scale);
            m.postTranslate((size - w * scale) / 2, (size - h * scale) / 2);
            shader.setLocalMatrix(m);
            p.setShader(shader);
            c.drawOval(all, p);
            return b;
        }
        p.setColor(clear > 0 && light > seen * 0.8 ? 0xFF2B2B2E : Color.WHITE);
        c.drawOval(all, p);
        float box = size * (clear > 0 ? 0.66f : 0.6f), scale = box / Math.max(w, h);
        RectF at = new RectF((size - w * scale) / 2, (size - h * scale) / 2, (size + w * scale) / 2, (size + h * scale) / 2);
        c.drawBitmap(own, null, at, p);
        return b;
    }

    /** The first letter on a color of its own. */
    private static Bitmap letter(String url, String name, int size) {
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
