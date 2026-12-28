package com.mazedev.island2;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.net.Uri;
import android.os.SystemClock;
import android.util.Log;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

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
 * Everything the app asks the internet: the icon and title of websites someone added and the name and cover of playlists,
 * from the site itself and kept on the phone. {@link Facts} asks for the weather and {@link Lyrics} for a song's words. No search engine or icon service gets to know about them.
 */
final class Web {
    private static final int PAGE_LIMIT = 1_500_000, PICTURE_LIMIT = 3_000_000, SIZE = 192, GOOD = 96;
    private static final long RETRY_MS = 5 * 60_000;
    /** Browsers all start like this, and many sites send a phone's icons only to something that looks like one. */
    private static final String AGENT = "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Mobile Safari/537.36 MazeIsland/2";
    /** Some sites give phones only a tiny icon, and have the good one on their page for computers. */
    private static final String COMPUTER = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36 MazeIsland/2";
    static final ExecutorService NET = Executors.newFixedThreadPool(3, r -> new Thread(r, "web"));
    private static final Map<String, Long> tried = new HashMap<>();
    /** Screens that show icons, told when a new one arrives. */
    static final Set<Runnable> listeners = new LinkedHashSet<>();

    static final class Response {
        int code;
        String type = "";
        URL url;
        byte[] data = {};

        boolean ok() {
            return code == 200;
        }

        String text() {
            int i = type.toLowerCase(Locale.ROOT).indexOf("charset=");
            Charset c = StandardCharsets.UTF_8;
            try {
                if (i >= 0) c = Charset.forName(type.substring(i + 8).split(";")[0].replace("\"", "").trim());
            } catch (IllegalArgumentException e) {
                // An unknown name: nearly everything is UTF-8.
            }
            return new String(data, c);
        }
    }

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
            File to = file(c, url);
            String title = "";
            Bitmap best = null;
            boolean had = to.exists();
            try {
                String home = secure(url);
                // The address itself, then the front page: a deep link may need a login the front page doesn't.
                Set<String> starts = new LinkedHashSet<>();
                starts.add(home);
                URL front = new URL(home);
                starts.add("https://" + front.getAuthority() + "/");
                if (!front.getHost().startsWith("www.")) starts.add("https://www." + front.getAuthority() + "/");
                List<String[]> tries = new ArrayList<>();
                for (String start : starts) tries.add(new String[]{start, AGENT});
                for (String start : starts) tries.add(new String[]{start, COMPUTER});
                for (String[] one : tries) {
                    String start = one[0];
                    boolean enough = best != null && (best.getWidth() >= GOOD || one[1].equals(AGENT));
                    if (had && !title.isEmpty()) break;
                    if (enough) continue;
                    Set<String> places = new LinkedHashSet<>();
                    URL base = new URL(start);
                    Response page = get(start, PAGE_LIMIT, true, one[1]);
                    // Pages that say "not found" or "log in" usually still name their icons.
                    if (page.data.length > 0 && page.type.toLowerCase(Locale.ROOT).contains("html")) {
                        base = page.url;
                        String html = page.text();
                        String[] says = Native.page(html).split("\n");
                        if (title.isEmpty() && page.ok()) title = says[0];
                        for (int i = 1; i < says.length; i++) add(places, base, says[i]);
                        String manifest = Native.link(html, "manifest");
                        if (!had && !manifest.isEmpty()) addManifest(places, base, manifest);
                    }
                    if (had) continue;
                    for (String usual : new String[]{"/apple-touch-icon.png", "/favicon.ico", "/favicon.svg", "/favicon.png",
                            "/apple-touch-icon-precomposed.png"}) {
                        add(places, base, usual);
                    }
                    Bitmap found = best(places);
                    if (found != null && (best == null || found.getWidth() > best.getWidth())) best = found;
                }
            } catch (IOException e) {
                // Not an address this can do anything with.
            }
            boolean gotIcon = had || best != null && save(best, to);
            Log.i("MazeIsland", "icon for " + key(url) + ": " + (had ? "had it" : best == null ? "none" : best.getWidth() + " px"));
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

    private static void add(Set<String> places, URL base, String place) {
        try {
            places.add(secure(new URL(base, place.trim()).toString()));
        } catch (IOException e) {
            // A broken address in the page.
        }
    }

    /** Web apps list their large icons in a file of their own. */
    private static void addManifest(Set<String> places, URL base, String place) {
        try {
            URL at = new URL(base, place);
            JSONArray icons = new JSONObject(get(secure(at.toString()), PAGE_LIMIT, false).text()).optJSONArray("icons");
            for (int i = 0; icons != null && i < Math.min(12, icons.length()); i++) {
                JSONObject icon = icons.getJSONObject(i);
                // "Maskable" ones have wide borders meant to be cut off, "monochrome" ones no colour.
                String purpose = icon.optString("purpose", "any");
                if (purpose.contains("any")) add(places, at, icon.optString("src"));
            }
        } catch (IOException | JSONException e) {
            // No manifest after all.
        }
    }

    private static Bitmap best(Set<String> places) {
        Bitmap best = null;
        for (String place : places) {
            Bitmap b = picture(place, SIZE);
            if (b != null && (best == null || b.getWidth() > best.getWidth())) best = b;
            if (best != null && best.getWidth() >= GOOD) break;
        }
        return best;
    }

    private static boolean save(Bitmap b, File to) {
        to.getParentFile().mkdirs();
        File part = new File(to.getPath() + "." + Thread.currentThread().getId() + ".part");
        try (FileOutputStream out = new FileOutputStream(part)) {
            b.compress(Bitmap.CompressFormat.PNG, 100, out);
        } catch (IOException e) {
            return false;
        }
        return part.renameTo(to);
    }

    /** Off the main thread. Null when it isn't there or isn't a picture. */
    static Bitmap picture(String url, int size) {
        Response r = get(url, PICTURE_LIMIT, false);
        if (!r.ok() || r.data.length < 20) return null;
        byte[] d = r.data;
        boolean ico = d[0] == 0 && d[1] == 0 && d[2] == 1 && d[3] == 0;
        Bitmap b = ico ? null : decode(d, 0, d.length, size);
        if (b != null) return b;
        int[] own = Native.icon(d, size);
        if (own != null && own[0] == 0) return decode(d, own[1], own[2] - own[1], size);
        if (own != null) return Bitmap.createBitmap(own, 2, own[0], own[0], own[1], Bitmap.Config.ARGB_8888);
        return ico ? decode(d, 0, d.length, size) : null;
    }

    /** Reads the size first, so a huge picture can't fill the memory. */
    private static Bitmap decode(byte[] data, int start, int length, int size) {
        BitmapFactory.Options o = new BitmapFactory.Options();
        o.inJustDecodeBounds = true;
        BitmapFactory.decodeByteArray(data, start, length, o);
        // Single pixels are for counting visitors.
        if (o.outWidth < 12 || o.outHeight < 12) return null;
        o.inSampleSize = Math.max(1, Integer.highestOneBit(Math.max(1, Math.min(o.outWidth, o.outHeight) / size)));
        o.inJustDecodeBounds = false;
        Bitmap b = BitmapFactory.decodeByteArray(data, start, length, o);
        if (b == null || Math.max(b.getWidth(), b.getHeight()) <= 2 * size) return b;
        float scale = size / (float) Math.max(b.getWidth(), b.getHeight());
        return Bitmap.createScaledBitmap(b, Math.max(1, Math.round(b.getWidth() * scale)), Math.max(1, Math.round(b.getHeight() * scale)), true);
    }

    /** Android refuses unencrypted connections, and nearly every site has the secure one. */
    private static String secure(String url) {
        return url.replaceFirst("^(?i)http://", "https://");
    }

    /**
     * Off the main thread. Never throws: a failed request has code 0. Follows redirects itself, since Android's own stops
     * when one of them goes through an unencrypted address, and some sites send you in circles until you keep their cookie.
     */
    static Response get(String url, int limit, boolean cut) {
        return get(url, limit, cut, AGENT);
    }

    static Response get(String url, int limit, boolean cut, String agent) {
        Response r = new Response();
        Map<String, String> cookies = new HashMap<>();
        try {
            URL at = new URL(secure(url));
            for (int hop = 0; hop < 8; hop++) {
                if (!at.getProtocol().equals("https")) return r;
                HttpURLConnection c = (HttpURLConnection) at.openConnection();
                c.setInstanceFollowRedirects(false);
                c.setConnectTimeout(8000);
                c.setReadTimeout(8000);
                c.setRequestProperty("User-Agent", agent);
                c.setRequestProperty("Accept", "text/html,application/xhtml+xml,image/avif,image/webp,image/png,image/svg+xml,image/*;q=0.8,*/*;q=0.5");
                c.setRequestProperty("Accept-Language", Locale.getDefault().toLanguageTag() + ",en;q=0.7");
                StringBuilder jar = new StringBuilder();
                for (Map.Entry<String, String> k : cookies.entrySet()) jar.append(k.getKey()).append('=').append(k.getValue()).append("; ");
                if (jar.length() > 0) c.setRequestProperty("Cookie", jar.toString());
                r.code = c.getResponseCode();
                List<String> set = c.getHeaderFields().get("Set-Cookie");
                if (set != null) {
                    for (String s : set) {
                        String[] pair = s.split(";", 2)[0].split("=", 2);
                        if (pair.length == 2) cookies.put(pair[0].trim(), pair[1].trim());
                    }
                }
                String next = c.getHeaderField("Location");
                if (r.code >= 300 && r.code < 400 && next != null) {
                    c.disconnect();
                    at = new URL(secure(new URL(at, next).toString()));
                    continue;
                }
                r.url = at;
                r.type = String.valueOf(c.getContentType());
                InputStream in = r.code >= 400 ? c.getErrorStream() : c.getInputStream();
                if (in != null) r.data = read(in, limit, cut);
                c.disconnect();
                return r;
            }
        } catch (IOException | RuntimeException e) {
            // Offline, refused, or nonsense.
        }
        r.code = 0;
        r.data = new byte[0];
        return r;
    }

    /** A page may be cut off at the limit, since what matters is at the top. Half a picture is worth nothing. */
    private static byte[] read(InputStream from, int limit, boolean cut) throws IOException {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        byte[] buffer = new byte[16384];
        try (InputStream in = from) {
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

    /** One icon per site: www.vg.no, m.vg.no and vg.no are the same. */
    private static String key(String url) {
        return String.valueOf(Uri.parse(url).getHost()).toLowerCase(Locale.ROOT)
                .replaceFirst("^(www|m|mobile)\\.(?=.*\\.)", "").replaceAll("[^a-z0-9.-]", "_");
    }

    private static File file(Context c, String url) {
        return new File(new File(c.getFilesDir(), "icons"), key(url) + ".png");
    }

    /** Null until it's fetched. */
    static Bitmap icon(Context c, String url) {
        File f = file(c, url);
        return f.exists() ? BitmapFactory.decodeFile(f.getPath()) : null;
    }

    private Web() {}
}
