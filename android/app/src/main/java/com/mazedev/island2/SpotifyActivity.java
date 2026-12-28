package com.mazedev.island2;

import android.app.Activity;
import android.app.AlertDialog;
import android.appwidget.AppWidgetManager;
import android.content.ComponentName;
import android.graphics.Bitmap;
import android.os.Bundle;
import android.text.InputType;
import android.text.TextUtils;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.view.WindowManager;
import android.widget.EditText;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import java.util.List;

/** Puts the widget on the home screen and picks its playlists. */
public final class SpotifyActivity extends Activity {
    private LinearLayout list;
    private final Runnable refresh = this::show;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        Ui.load(this);
        ScrollView scroll = new ScrollView(this);
        scroll.setBackgroundColor(Ui.BACK);
        list = new LinearLayout(this);
        list.setOrientation(LinearLayout.VERTICAL);
        scroll.addView(list);
        scroll.setOnApplyWindowInsetsListener((v, insets) -> {
            android.graphics.Insets b = insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
            v.setPadding(b.left, b.top, b.right, b.bottom);
            return insets;
        });
        setContentView(scroll);
        Spotify.complete(this);
    }

    @Override
    protected void onResume() {
        super.onResume();
        Web.listeners.add(refresh);
        show();
    }

    @Override
    protected void onPause() {
        super.onPause();
        Web.listeners.remove(refresh);
    }

    private void show() {
        list.removeAllViews();
        TextView title = Ui.title(this, getString(R.string.spotify_widget));
        title.setPadding(dp(20), dp(28), dp(20), dp(8));
        list.addView(title);
        if (Hub.notify == null) note(R.string.widget_no_access);
        button(R.string.add_widget, v -> {
            AppWidgetManager m = AppWidgetManager.getInstance(this);
            if (!m.isRequestPinAppWidgetSupported() || !m.requestPinAppWidget(new ComponentName(this, SpotifyWidget.class), null, null)) {
                Toast.makeText(this, R.string.add_widget_by_hand, Toast.LENGTH_LONG).show();
            }
        });

        TextView head = Ui.text(this, getString(R.string.playlists), 18, Ui.INK);
        head.setPadding(dp(20), dp(24), dp(20), dp(4));
        head.setAccessibilityHeading(true);
        list.addView(head);
        note(R.string.playlists_how);
        List<Spotify.Item> items = Spotify.items(this);
        for (int i = 0; i < items.size(); i++) row(items.get(i), i > 0);
        button(R.string.add_playlist, v -> ask());
    }

    private void note(int text) {
        TextView t = Ui.text(this, getString(text), 14, Ui.DIM);
        t.setPadding(dp(20), dp(4), dp(20), dp(12));
        list.addView(t);
    }

    private void button(int text, View.OnClickListener click) {
        TextView t = Ui.text(this, getString(text), 16, Ui.ACCENT);
        t.setGravity(Gravity.CENTER_VERTICAL);
        t.setPadding(dp(20), 0, dp(20), 0);
        Ui.clickable(t, click);
        list.addView(t, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(52)));
    }

    private void row(Spotify.Item item, boolean canMove) {
        LinearLayout row = new LinearLayout(this);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setPadding(dp(20), dp(6), dp(4), dp(6));
        ImageView cover = new ImageView(this);
        cover.setImageResource(R.drawable.widget_no_cover);
        Hub.WORK.execute(() -> {
            Bitmap b = Spotify.cover(this, item.path);
            if (b != null) Hub.MAIN.post(() -> cover.setImageBitmap(b));
        });
        row.addView(cover, new LinearLayout.LayoutParams(dp(48), dp(48)));
        String name = item.title.isEmpty() ? getString(R.string.playlist) : item.title;
        TextView t = Ui.text(this, name, 16, Ui.INK);
        t.setSingleLine(true);
        t.setEllipsize(TextUtils.TruncateAt.END);
        t.setPadding(dp(16), 0, dp(8), 0);
        row.addView(t, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1));
        if (canMove) row.addView(small("\u2191", getString(R.string.move_earlier), v -> Spotify.moveUp(this, item.path)));
        row.addView(small("\u2715", getString(R.string.remove_app, name), v -> Spotify.remove(this, item.path)));
        Ui.clickable(row, v -> Music.play(getApplicationContext(), item.path));
        list.addView(row);
    }

    private TextView small(String sign, String says, View.OnClickListener click) {
        TextView t = Ui.text(this, sign, 18, Ui.DIM);
        t.setGravity(Gravity.CENTER);
        t.setContentDescription(says);
        Ui.clickable(t, click);
        t.setLayoutParams(new LinearLayout.LayoutParams(dp(48), dp(48)));
        return t;
    }

    private void ask() {
        EditText field = new EditText(this);
        field.setHint(R.string.playlist_link);
        field.setSingleLine(true);
        field.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
        LinearLayout box = new LinearLayout(this);
        box.setPadding(dp(20), dp(8), dp(20), 0);
        box.addView(field, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1));
        AlertDialog dialog = new AlertDialog.Builder(this)
                .setTitle(R.string.add_playlist)
                .setView(box)
                .setPositiveButton(R.string.add, null)
                .setNegativeButton(android.R.string.cancel, null)
                .create();
        dialog.getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_STATE_VISIBLE);
        dialog.show();
        field.requestFocus();
        dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener(v -> {
            String link = field.getText().toString().trim();
            if (!Spotify.isLink(link)) {
                field.setError(getString(R.string.playlist_wrong));
                return;
            }
            Spotify.add(this, link, found -> {
                if (found) dialog.dismiss();
                else field.setError(getString(R.string.playlist_wrong));
            });
        });
    }

    private int dp(float v) {
        return Ui.dp(this, v);
    }
}
