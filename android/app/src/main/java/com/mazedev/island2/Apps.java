package com.mazedev.island2;

import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.pm.ResolveInfo;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.drawable.Drawable;
import android.net.Uri;
import android.provider.MediaStore;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Set;

/** The shortcuts in the island, and app icons. */
final class Apps {
    static final int MAX = 10;
    /** Picture ids 1..10 belong to the shortcuts. */
    private static final int FIRST_PICTURE = 1;

    static List<String> chosen(Context c) {
        String saved = Prefs.store(c).getString("apps", null);
        if (saved != null) return saved.isEmpty() ? new ArrayList<>() : new ArrayList<>(Arrays.asList(saved.split(",")));
        // First start: the phone's own basics, plus Spotify when it's there.
        Set<String> found = new LinkedHashSet<>();
        PackageManager pm = c.getPackageManager();
        for (Intent i : new Intent[]{
                new Intent(Intent.ACTION_DIAL),
                new Intent(Intent.ACTION_SENDTO, Uri.parse("smsto:")),
                new Intent(Intent.ACTION_VIEW, Uri.parse("https://example.com")),
                new Intent(MediaStore.INTENT_ACTION_STILL_IMAGE_CAMERA)}) {
            ResolveInfo r = pm.resolveActivity(i, PackageManager.MATCH_DEFAULT_ONLY);
            if (r != null && pm.getLaunchIntentForPackage(r.activityInfo.packageName) != null) found.add(r.activityInfo.packageName);
        }
        if (pm.getLaunchIntentForPackage("com.spotify.music") != null) found.add("com.spotify.music");
        return new ArrayList<>(found);
    }

    static void choose(Context c, List<String> packages) {
        Prefs.store(c).edit().putString("apps", String.join(",", packages)).apply();
        send(c);
    }

    static void send(Context c) {
        List<String> apps = chosen(c);
        int n = Math.min(MAX, apps.size());
        wantIcons(c);
        double[] ids = new double[n];
        for (int i = 0; i < n; i++) ids[i] = FIRST_PICTURE + i;
        int size = Math.round(46 * c.getResources().getDisplayMetrics().density);
        Hub.WORK.execute(() -> {
            Bitmap[] icons = new Bitmap[n];
            for (int i = 0; i < n; i++) icons[i] = icon(c, apps.get(i), size);
            Hub.MAIN.post(() -> {
                for (int i = 0; i < n; i++) Hub.picture(FIRST_PICTURE + i, icons[i]);
                Hub.event(Native.APPS, "", ids);
            });
        });
    }

    static void wantIcons(Context c) {
        for (String app : chosen(c)) if (Site.is(app)) Web.wantIcon(c, Site.read(app).url);
    }

    static void open(Context c, int index) {
        List<String> apps = chosen(c);
        if (index < 0 || index >= apps.size()) return;
        String shortcut = apps.get(index);
        if (Site.is(shortcut)) start(c, new Intent(Intent.ACTION_VIEW, Uri.parse(Site.read(shortcut).url)));
        else openPackage(c, shortcut);
    }

    static void openPackage(Context c, String name) {
        Intent i = c.getPackageManager().getLaunchIntentForPackage(name);
        if (i != null) start(c, i);
    }

    static void start(Context c, Intent i) {
        try {
            c.startActivity(i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
        } catch (RuntimeException e) {
            // Uninstalled or missing on this phone. Nothing sensible to open.
        }
    }

    static List<ResolveInfo> installed(Context c) {
        PackageManager pm = c.getPackageManager();
        List<ResolveInfo> all = pm.queryIntentActivities(new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER), 0);
        all.removeIf(r -> r.activityInfo.packageName.equals(c.getPackageName()));
        return all;
    }

    /** Null when the app is gone. */
    static Bitmap icon(Context c, String name, int size) {
        if (Site.is(name)) {
            Site s = Site.read(name);
            return Site.icon(c, s.url, s.name, size);
        }
        try {
            return draw(c.getPackageManager().getApplicationIcon(name), size);
        } catch (PackageManager.NameNotFoundException e) {
            return null;
        }
    }

    static Bitmap draw(Drawable d, int size) {
        Bitmap b = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888);
        d.setBounds(0, 0, size, size);
        d.draw(new Canvas(b));
        return b;
    }

    /** Whether a picture is too dark to see on the island, like a black icon made for a light background. */
    static boolean dark(Bitmap b) {
        int[] px = new int[b.getWidth() * b.getHeight()];
        b.getPixels(px, 0, b.getWidth(), 0, 0, b.getWidth(), b.getHeight());
        long light = 0, seen = 0;
        for (int p : px) {
            int alpha = p >>> 24;
            light += (long) alpha * Math.max(p >> 16 & 255, Math.max(p >> 8 & 255, p & 255));
            seen += alpha;
        }
        return seen > 0 && light / seen < 80;
    }

    /** The same shape in white. */
    static Bitmap white(Bitmap b) {
        Bitmap out = Bitmap.createBitmap(b.getWidth(), b.getHeight(), Bitmap.Config.ARGB_8888);
        new Canvas(out).drawBitmap(b.extractAlpha(), 0, 0, WHITE);
        return out;
    }

    private static final Paint WHITE = new Paint();

    static {
        WHITE.setColor(0xFFFFFFFF);
    }

    static String label(Context c, String name) {
        if (Site.is(name)) return Site.read(name).name;
        PackageManager pm = c.getPackageManager();
        try {
            return pm.getApplicationLabel(pm.getApplicationInfo(name, 0)).toString();
        } catch (PackageManager.NameNotFoundException e) {
            return name;
        }
    }


    private Apps() {}
}
