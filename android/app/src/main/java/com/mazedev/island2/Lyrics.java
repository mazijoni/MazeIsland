package com.mazedev.island2;

import android.content.Context;
import android.content.pm.ApplicationInfo;
import android.content.pm.PackageManager;
import android.util.Log;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.util.LinkedHashMap;
import java.util.Map;
import java.util.function.Consumer;

/** Song words with times from lrclib.net, a free collection. Only for music apps, so it never hears about videos. */
final class Lyrics {
    private static final String AGENT = "MazeIsland/2 (https://github.com/mazijoni/MazeIsland)";

    /** The last songs. Empty means looked up and not there. */
    private static final Map<String, String> known = new LinkedHashMap<String, String>(32, 0.75f, true) {
        @Override
        protected boolean removeEldestEntry(Map.Entry<String, String> e) {
            return size() > 30;
        }
    };

    static boolean isMusicApp(Context c, String name) {
        if (name.equals(Spotify.APP)) return true;
        try {
            return c.getPackageManager().getApplicationInfo(name, 0).category == ApplicationInfo.CATEGORY_AUDIO;
        } catch (PackageManager.NameNotFoundException e) {
            return false;
        }
    }

    /** Main thread, in and out. */
    static void find(String title, String artist, long duration, Consumer<String> done) {
        String song = title + "\n" + artist + "\n" + duration / 1000;
        String had = known.get(song);
        if (had != null) {
            done.accept(had);
            return;
        }
        Web.NET.execute(() -> {
            String found = fetch(title, artist, duration / 1000);
            Log.i("MazeIsland", "lyrics: " + (found == null ? "no answer" : found.isEmpty() ? "none" : found.split("\n").length + " lines"));
            Hub.MAIN.post(() -> {
                // No answer at all is worth another try later.
                if (found != null) known.put(song, found);
                done.accept(found == null ? "" : found);
            });
        });
    }

    private static String fetch(String title, String artist, long seconds) {
        // "Song - 2011 Remaster" and "Song (feat. Someone)" are filed under just "Song".
        String plain = title.replaceAll("(?i)\\s+-\\s+.*(remaster|version|edit|live|mono|stereo|mix).*$", "")
                .replaceAll("(?i)\\s*[(\\[](feat|ft|with|remaster|live)[^)\\]]*[)\\]]", "").trim();
        String first = artist.split(",|;| & | feat")[0].trim();
        String names = "track_name=" + Facts.encode(plain) + "&artist_name=" + Facts.encode(first);
        Web.Response r = Web.get("https://lrclib.net/api/get?" + names + "&duration=" + seconds, 500_000, false, AGENT);
        try {
            if (r.ok()) {
                String words = words(new JSONObject(r.text()));
                if (!words.isEmpty()) return words;
            }
            r = Web.get("https://lrclib.net/api/search?" + names, 2_000_000, false, AGENT);
            if (!r.ok()) return null;
            JSONArray all = new JSONArray(r.text());
            for (int i = 0; i < all.length(); i++) {
                JSONObject o = all.getJSONObject(i);
                // Another recording has other times.
                if (Math.abs(o.optDouble("duration", 0) - seconds) <= 3 && !words(o).isEmpty()) return words(o);
            }
            return "";
        } catch (JSONException e) {
            return null;
        }
    }

    private static String words(JSONObject o) {
        return o.isNull("syncedLyrics") ? "" : o.optString("syncedLyrics");
    }

    private Lyrics() {}
}
