package com.mazedev.island2;

import android.app.Activity;
import android.content.Intent;
import android.os.Bundle;
import android.widget.Toast;

import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** "Maze Island 2" in the share menu. A link from Spotify goes in the widget, any other link is saved
 * as a website, and any other text becomes a new note. */
public final class ShareActivity extends Activity {
    private static final Pattern LINK = Pattern.compile("https?://\\S+", Pattern.CASE_INSENSITIVE);

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        Intent i = getIntent();
        CharSequence shared = i.getCharSequenceExtra(Intent.EXTRA_TEXT);
        String text = shared == null ? "" : shared.toString().trim();
        Notes notes = Notes.get(this);
        Matcher link = LINK.matcher(text);
        if (link.find()) {
            String url = link.group().replaceAll("[)\\]>.,;!\"']+$", "");
            if (Spotify.isLink(url)) {
                Spotify.add(this, url, found -> Toast.makeText(getApplicationContext(),
                        found ? R.string.saved_playlist : R.string.playlist_wrong, Toast.LENGTH_SHORT).show());
                finish();
                return;
            }
            String title = i.getStringExtra(Intent.EXTRA_SUBJECT);
            notes.save(url, title);
            Toast.makeText(this, R.string.saved_site, Toast.LENGTH_SHORT).show();
        } else if (!text.isEmpty()) {
            notes.write(notes.add(), text);
            notes.changed();
            Toast.makeText(this, R.string.saved_note, Toast.LENGTH_SHORT).show();
        }
        notes.flush();
        finish();
    }
}
