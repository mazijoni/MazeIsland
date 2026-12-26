package com.mazedev.island2;

import android.app.Activity;
import android.os.Bundle;

/** Invisible. A tap on a playlist in the widget goes through here, because only an activity may always open Spotify. */
public final class PlayActivity extends Activity {
    static final String PATH = "path";

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        String path = getIntent().getStringExtra(PATH);
        if (path != null) Music.play(getApplicationContext(), path);
        finish();
    }
}
