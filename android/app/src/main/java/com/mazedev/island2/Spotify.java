package com.mazedev.island2;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.net.Uri;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import java.util.function.Consumer;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** The playlists, albums and so on that someone put in the widget. Names and covers come from Spotify's public preview service. */
final class Spotify {
    static final String APP = "com.spotify.music";
    private static final Pattern PATH = Pattern.compile("(playlist|album|artist|track|show|episode)(?:-v2)?[/:]([A-Za-z0-9]{10,40})");

    static final class Item {
        /** Such as {@code playlist/37i9dQZF1DXcBWIGoYBM5M}. */
        final String path;
        String title;

        Item(String path, String title) {
            this.path = path;
            this.title = title;
        }

        Uri uri() {
            return Uri.parse("spotify:" + path.replace('/', ':'));
        }

        String web() {
            return "https://open.spotify.com/" + path;
        }
    }

    static boolean isLink(String url) {
        String host = String.valueOf(Uri.parse(url).getHost());
        return url.startsWith("spotify:") || host.equals("open.spotify.com") || host.equals("spotify.link");
    }

    static List<Item> items(Context c) {
        List<Item> all = new ArrayList<>();
        try {
            JSONArray a = new JSONArray(Prefs.store(c).getString("spotify", "[]"));
            for (int i = 0; i < a.length(); i++) all.add(new Item(a.getJSONObject(i).getString("path"), a.getJSONObject(i).getString("title")));
        } catch (JSONException e) {
            // Nothing usable saved.
        }
        return all;
    }

    private static void save(Context c, List<Item> items) {
        JSONArray a = new JSONArray();
        try {
            for (Item i : items) a.put(new JSONObject().put("path", i.path).put("title", i.title));
        } catch (JSONException e) {
            throw new IllegalStateException(e);
        }
        Prefs.store(c).edit().putString("spotify", a.toString()).apply();
        SpotifyWidget.push(c, true);
        for (Runnable r : new ArrayList<>(Web.listeners)) r.run();
    }

    static void remove(Context c, String path) {
        List<Item> all = items(c);
        all.removeIf(i -> i.path.equals(path));
        save(c, all);
        file(c, path).delete();
    }

    static void moveUp(Context c, String path) {
        List<Item> all = items(c);
        for (int i = 1; i < all.size(); i++) {
            if (!all.get(i).path.equals(path)) continue;
            all.add(i - 1, all.remove(i));
            save(c, all);
            return;
        }
    }

    /** {@code done} gets false when the link leads to nothing that can be played. */
    static void add(Context context, String url, Consumer<Boolean> done) {
        Context c = context.getApplicationContext();
        Matcher m = PATH.matcher(url);
        if (m.find()) {
            String path = m.group(1) + "/" + m.group(2);
            put(c, path, "");
            done.accept(true);
            details(c, path);
            return;
        }
        // Short links only say where they lead when asked.
        Web.NET.execute(() -> {
            Matcher found = PATH.matcher(Web.get(preview(url), 200_000, false).text());
            String path = found.find() ? found.group(1) + "/" + found.group(2) : null;
            Hub.MAIN.post(() -> {
                if (path != null) {
                    put(c, path, "");
                    details(c, path);
                }
                done.accept(path != null);
            });
        });
    }

    private static void put(Context c, String path, String title) {
        List<Item> all = items(c);
        for (Item i : all) {
            if (!i.path.equals(path)) continue;
            if (title.isEmpty() || title.equals(i.title)) return;
            i.title = title;
            save(c, all);
            return;
        }
        all.add(0, new Item(path, title));
        save(c, all);
    }

    private static String preview(String url) {
        return "https://open.spotify.com/oembed?url=" + Uri.encode(url);
    }

    /** Gets what's still missing, for anything that was added while offline. */
    static void complete(Context c) {
        for (Item i : items(c)) if (i.title.isEmpty() || !file(c, i.path).exists()) details(c.getApplicationContext(), i.path);
    }

    private static void details(Context c, String path) {
        Web.NET.execute(() -> {
            String title = "", image = "";
            String web = "https://open.spotify.com/" + path;
            try {
                JSONObject o = new JSONObject(Web.get(preview(web), 200_000, false).text());
                title = o.optString("title");
                image = o.optString("thumbnail_url");
            } catch (JSONException e) {
                // Offline or private.
            }
            if (title.isEmpty() || image.isEmpty()) {
                // The preview leaves the picture out for some albums and artists. The page itself has it.
                String html = Web.get(web, 1_500_000, true).text();
                if (title.isEmpty()) title = Native.meta(html, "og:title");
                if (image.isEmpty()) image = Native.meta(html, "og:image");
            }
            Bitmap b = image.isEmpty() ? null : Web.picture(image, 200);
            if (b != null) {
                File to = file(c, path);
                to.getParentFile().mkdirs();
                try (FileOutputStream out = new FileOutputStream(to)) {
                    b.compress(Bitmap.CompressFormat.JPEG, 90, out);
                } catch (IOException e) {
                    to.delete();
                }
            }
            String name = title;
            Hub.MAIN.post(() -> {
                boolean still = false;
                for (Item i : items(c)) still |= i.path.equals(path);
                if (!still) return;
                if (!name.isEmpty()) put(c, path, name);
                SpotifyWidget.push(c, true);
                for (Runnable r : new ArrayList<>(Web.listeners)) r.run();
            });
        });
    }

    private static File file(Context c, String path) {
        return new File(new File(c.getFilesDir(), "covers"), path.replace('/', '-') + ".jpg");
    }

    static Bitmap cover(Context c, String path) {
        File f = file(c, path);
        return f.exists() ? BitmapFactory.decodeFile(f.getPath()) : null;
    }

    private Spotify() {}
}
