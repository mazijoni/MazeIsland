package com.mazedev.island2;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.net.Uri;
import android.os.SystemClock;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.function.Consumer;

/**
 * The app's only use of the internet: the icon and title of websites someone added, asked from the site itself and kept
 * on the phone. No search engine or icon service gets to know about them.
 */
final class Web {
    private static final int PAGE_LIMIT = 600_000, ICON_LIMIT = 2_000_000, SIZE = 192;
    private static final long RETRY_MS = 10 * 60_000;
    private static final ExecutorService NET = Executors.newSingleThreadExecutor(r -> new Thread(r, "web"));
    private static final Map<String, Long> tried = new HashMap<>();
    /** Screens that show icons, told when a new one arrives. */
    static final Set<Runnable> listeners = new LinkedHashSet<>();

    /** Fetches the icon unless it's already here. Call as often as you like. */
    static void wantIcon(Context c, String url) {
        if (!file(c, url).exists()) fetch(c, url, title -> {});
    }

    /** Fetches both. The title is empty when the site couldn't be reached. */
    static void fetch(Context context, String url, Consumer<String> done) {
        Context c = context.getApplicationContext();
        Long last = tried.get(url);
        if (last != null && SystemClock.elapsedRealtime() - last < RETRY_MS) return;
        tried.put(url, SystemClock.elapsedRealtime());
        NET.execute(() -> {
            String title = "";
            boolean icon = file(c, url).exists();
            // Android refuses unencrypted connections, and nearly every site has the secure one.
            String secure = url.replaceFirst("^(?i)http://", "https://");
            List<String> places = new ArrayList<>();
            try {
                URL base = new URL(secure);
                try {
                    HttpURLConnection page = open(base);
                    if (page.getResponseCode() == 200 && String.valueOf(page.getContentType()).toLowerCase(Locale.ROOT).contains("html")) {
                        base = page.getURL();
                        String[] found = Native.page(new String(read(page, PAGE_LIMIT, true), charset(page.getContentType()))).split("\n");
                        title = found[0];
                        for (int i = 1; i < found.length; i++) places.add(new URL(base, found[i].trim()).toString());
                    }
                    page.disconnect();
                } catch (IOException e) {
                    // Offline, or the site doesn't like us. The usual places may still work.
                }
                places.add(new URL(base, "/apple-touch-icon.png").toString());
                places.add(new URL(base, "/favicon.ico").toString());
            } catch (IOException e) {
                // Not an address this can do anything with.
            }
            if (!icon) icon = saveBest(places, file(c, url));
            boolean gotIcon = icon;
            String gotTitle = title;
            Hub.MAIN.post(() -> {
                // With an icon it won't be asked again anyway. Without one, wait before bothering the site again.
                if (gotIcon) tried.remove(url);
                done.accept(gotTitle);
                if (!gotIcon) return;
                Apps.send(c);
                Notes.get(c).send();
                for (Runnable r : new ArrayList<>(listeners)) r.run();
            });
        });
    }

    private static boolean saveBest(List<String> places, File to) {
        Bitmap best = null;
        for (String place : places) {
            if (!place.startsWith("https://")) continue;
            try {
                HttpURLConnection c = open(new URL(place));
                byte[] data = c.getResponseCode() == 200 ? read(c, ICON_LIMIT, false) : new byte[0];
                c.disconnect();
                Bitmap b = decode(data);
                if (b != null && (best == null || b.getWidth() > best.getWidth())) best = b;
                if (best != null && best.getWidth() >= 96) break;
            } catch (IOException e) {
                // Try the next place.
            }
        }
        if (best == null) return false;
        File part = new File(to.getPath() + ".part");
        to.getParentFile().mkdirs();
        try (FileOutputStream out = new FileOutputStream(part)) {
            best.compress(Bitmap.CompressFormat.PNG, 100, out);
        } catch (IOException e) {
            return false;
        }
        return part.renameTo(to);
    }

    /** Reads the size first, so a huge picture can't fill the memory. */
    private static Bitmap decode(byte[] data) {
        BitmapFactory.Options o = new BitmapFactory.Options();
        o.inJustDecodeBounds = true;
        BitmapFactory.decodeByteArray(data, 0, data.length, o);
        if (o.outWidth < 12 || o.outHeight < 12) return null;
        o.inSampleSize = Math.max(1, Integer.highestOneBit(Math.min(o.outWidth, o.outHeight) / SIZE));
        o.inJustDecodeBounds = false;
        Bitmap b = BitmapFactory.decodeByteArray(data, 0, data.length, o);
        if (b == null || Math.max(b.getWidth(), b.getHeight()) <= 2 * SIZE) return b;
        float scale = SIZE / (float) Math.max(b.getWidth(), b.getHeight());
        return Bitmap.createScaledBitmap(b, Math.max(1, Math.round(b.getWidth() * scale)), Math.max(1, Math.round(b.getHeight() * scale)), true);
    }

    private static HttpURLConnection open(URL url) throws IOException {
        if (!(url.openConnection() instanceof HttpURLConnection)) throw new IOException("not a web address");
        HttpURLConnection c = (HttpURLConnection) url.openConnection();
        c.setConnectTimeout(8000);
        c.setReadTimeout(8000);
        c.setRequestProperty("User-Agent", "Mozilla/5.0 (Android; Mobile) MazeIsland/2");
        c.setRequestProperty("Accept", "text/html,image/png,image/*;q=0.9,*/*;q=0.5");
        return c;
    }

    /** A page may be cut off at the limit, since what matters is at the top. Half a picture is worth nothing. */
    private static byte[] read(HttpURLConnection c, int limit, boolean cut) throws IOException {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        byte[] buffer = new byte[16384];
        try (InputStream in = c.getInputStream()) {
            for (int n; (n = in.read(buffer)) > 0; ) {
                out.write(buffer, 0, n);
                if (out.size() >= limit) {
                    if (cut) break;
                    throw new IOException("too big");
                }
            }
        }
        return out.toByteArray();
    }

    private static Charset charset(String type) {
        int i = type.toLowerCase(Locale.ROOT).indexOf("charset=");
        try {
            return i < 0 ? StandardCharsets.UTF_8 : Charset.forName(type.substring(i + 8).split(";")[0].replace("\"", "").trim());
        } catch (IllegalArgumentException e) {
            return StandardCharsets.UTF_8;
        }
    }

    /** One icon per site, whatever the page. */
    private static File file(Context c, String url) {
        String host = String.valueOf(Uri.parse(url).getHost()).toLowerCase(Locale.ROOT).replaceAll("[^a-z0-9.-]", "_");
        return new File(new File(c.getFilesDir(), "icons"), host + ".png");
    }

    /** Null until it's fetched. */
    static Bitmap icon(Context c, String url) {
        File f = file(c, url);
        return f.exists() ? BitmapFactory.decodeFile(f.getPath()) : null;
    }

    private Web() {}
}
