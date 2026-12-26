package com.mazedev.island2;

import android.content.Context;
import android.graphics.Bitmap;
import android.net.Uri;
import android.util.AtomicFile;
import android.util.Log;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.File;
import java.io.FileNotFoundException;
import java.io.FileOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;

/** The notes and saved websites. Kept in one file, written a moment after every change. Main thread only. */
final class Notes {
    static final class Page {
        final long id;
        String text;
        long edited;

        Page(long id, String text, long edited) {
            this.id = id;
            this.text = text;
            this.edited = edited;
        }

        boolean blank() {
            return text.trim().isEmpty();
        }

        /** The first line with anything on it. */
        String title() {
            for (String line : text.split("\n")) if (!line.trim().isEmpty()) return line.trim();
            return "";
        }
    }

    static final class Saved {
        final String url;
        String title;
        /** Someone chose the title, so the page's own doesn't replace it. */
        boolean named;

        Saved(String url, String title, boolean named) {
            this.url = url;
            this.title = title;
            this.named = named;
        }

        String host() {
            return String.valueOf(Uri.parse(url).getHost()).replaceFirst("^www\\.", "");
        }
    }

    /** The island shows this many; the full list is in the app. */
    private static final int ON_ISLAND = 60;
    /** Pictures 20 and up belong to the saved websites. Players and notifications start at 404. */
    private static final int FIRST_PICTURE = 20;
    private static Notes instance;

    static Notes get(Context c) {
        if (instance == null) instance = new Notes(c.getApplicationContext());
        return instance;
    }

    final List<Page> pages = new ArrayList<>();
    final List<Saved> sites = new ArrayList<>();
    private int current;
    private final Context context;
    private final AtomicFile file;
    private final Runnable save = this::save;

    private Notes(Context c) {
        context = c;
        file = new AtomicFile(new File(c.getFilesDir(), "notes.json"));
        try {
            JSONObject all = new JSONObject(new String(file.readFully(), StandardCharsets.UTF_8));
            JSONArray p = all.getJSONArray("pages"), s = all.getJSONArray("sites");
            for (int i = 0; i < p.length(); i++) {
                JSONObject o = p.getJSONObject(i);
                pages.add(new Page(o.getLong("id"), o.getString("text"), o.getLong("edited")));
            }
            for (int i = 0; i < s.length(); i++) {
                JSONObject o = s.getJSONObject(i);
                sites.add(new Saved(o.getString("url"), o.getString("title"), o.optBoolean("named")));
            }
            current = all.optInt("current");
        } catch (FileNotFoundException e) {
            // First time.
        } catch (IOException | JSONException e) {
            // Never overwrite notes that can't be read: put them aside.
            Log.e("MazeIsland", "Notes can't be read", e);
            file.getBaseFile().renameTo(new File(c.getFilesDir(), "notes-unreadable-" + System.currentTimeMillis() + ".json"));
        }
        if (pages.isEmpty()) pages.add(fresh());
        current = Math.min(Math.max(0, current), pages.size() - 1);
    }

    private Page fresh() {
        long id = System.currentTimeMillis();
        for (Page p : pages) id = Math.max(id, p.id + 1);
        return new Page(id, "", System.currentTimeMillis());
    }

    // ---- pages ----

    Page current() {
        return pages.get(current);
    }

    Page find(long id) {
        for (Page p : pages) if (p.id == id) return p;
        return null;
    }

    void write(Page p, String text) {
        if (p.text.equals(text)) return;
        p.text = text;
        p.edited = System.currentTimeMillis();
        later();
    }

    /** Opens a new page, or the one that's still empty. */
    Page add() {
        Page blank = null;
        for (Page p : pages) if (p.blank()) blank = p;
        if (blank == null) pages.add(blank = fresh());
        current = pages.indexOf(blank);
        changed();
        return blank;
    }

    void go(int index) {
        Page to = pages.get(Math.min(Math.max(0, index), pages.size() - 1));
        // Pages left empty don't pile up.
        pages.removeIf(p -> p != to && p.blank());
        current = pages.indexOf(to);
        changed();
    }

    void remove(Page p) {
        int i = pages.indexOf(p);
        if (i < 0) return;
        pages.remove(i);
        if (pages.isEmpty()) pages.add(fresh());
        if (current > i || current >= pages.size()) current--;
        current = Math.max(0, current);
        changed();
    }

    // ---- websites ----

    /** Newest first. Saving one again moves it to the top. */
    Saved save(String url, String title) {
        Saved s = null;
        for (Saved old : sites) if (old.url.equals(url)) s = old;
        if (s == null) s = new Saved(url, "", false);
        sites.remove(s);
        sites.add(0, s);
        if (title != null && !title.trim().isEmpty()) {
            s.title = title.trim();
            s.named = true;
        }
        if (s.title.isEmpty()) s.title = s.host();
        Saved saved = s;
        // Before telling the island, which would ask for the icon alone.
        Web.fetch(context, url, found -> {
            if (saved.named || found.isEmpty()) return;
            saved.title = found;
            changed();
            for (Runnable r : new ArrayList<>(Web.listeners)) r.run();
        });
        changed();
        return s;
    }

    void remove(Saved s) {
        if (sites.remove(s)) changed();
    }

    void changed() {
        later();
        send();
    }

    // ---- to the island ----

    void send() {
        if (Hub.island == null) return;
        String text = current().text;
        // It has room for a few lines; the text field gets the whole thing.
        Hub.event(Native.PAD, text.length() > 700 ? text.substring(0, text.offsetByCodePoints(0, 600 - 1)) : text, current, pages.size());
        List<Saved> shown = new ArrayList<>(sites.subList(0, Math.min(ON_ISLAND, sites.size())));
        int n = shown.size();
        if (n == 0) Hub.event(Native.SITE, "", 0, 0, 0);
        for (int i = 0; i < n; i++) {
            Saved s = shown.get(i);
            Hub.event(Native.SITE, s.title + Native.SEP + s.host(), i, n, FIRST_PICTURE + i);
        }
        wantIcons();
        int size = Math.round(32 * context.getResources().getDisplayMetrics().density);
        Hub.WORK.execute(() -> {
            Bitmap[] icons = new Bitmap[n];
            for (int i = 0; i < n; i++) icons[i] = Site.icon(context, shown.get(i).url, shown.get(i).title, size);
            Hub.MAIN.post(() -> {
                for (int i = 0; i < n; i++) Hub.picture(FIRST_PICTURE + i, icons[i]);
            });
        });
    }

    void wantIcons() {
        for (Saved s : sites.subList(0, Math.min(ON_ISLAND, sites.size()))) Web.wantIcon(context, s.url);
    }

    // ---- file ----

    private void later() {
        Hub.MAIN.removeCallbacks(save);
        Hub.MAIN.postDelayed(save, 400);
    }

    /** For when the app may be about to disappear. */
    void flush() {
        Hub.MAIN.removeCallbacks(save);
        save();
    }

    private void save() {
        String text;
        try {
            JSONArray p = new JSONArray(), s = new JSONArray();
            for (Page page : pages) p.put(new JSONObject().put("id", page.id).put("text", page.text).put("edited", page.edited));
            for (Saved site : sites) s.put(new JSONObject().put("url", site.url).put("title", site.title).put("named", site.named));
            text = new JSONObject().put("pages", p).put("sites", s).put("current", current).toString();
        } catch (JSONException e) {
            throw new IllegalStateException(e); // Only for numbers that aren't numbers.
        }
        Hub.WORK.execute(() -> {
            FileOutputStream out = null;
            try {
                out = file.startWrite();
                out.write(text.getBytes(StandardCharsets.UTF_8));
                file.finishWrite(out);
            } catch (IOException e) {
                Log.e("MazeIsland", "Notes can't be saved", e);
                file.failWrite(out);
            }
        });
    }
}
