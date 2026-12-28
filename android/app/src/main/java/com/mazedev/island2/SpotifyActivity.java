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
import android.view.WindowManager;
import android.widget.EditText;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;
import android.widget.Toast;

import java.util.List;

/** Puts the widget on the home screen and picks its playlists. */
public final class SpotifyActivity extends Activity {
    private Form form;
    private final Runnable refresh = this::show;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        show();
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
        int at = form == null ? 0 : ((View) form.list.getParent()).getScrollY();
        form = new Form(this);
        form.title(getString(R.string.spotify_widget));
        form.group("");
        if (Hub.notify == null) {
            form.add(form.row(null, getString(R.string.widget_no_access), "", null, v -> SettingsPage.open(this, SettingsPage.PERMISSIONS)), null);
        }
        form.add(form.row(Ui.icon(this, R.drawable.ic_widget, Ui.ACCENT), getString(R.string.add_widget), "", null, v -> {
            AppWidgetManager m = AppWidgetManager.getInstance(this);
            if (!m.isRequestPinAppWidgetSupported() || !m.requestPinAppWidget(new ComponentName(this, SpotifyWidget.class), null, null)) {
                Toast.makeText(this, R.string.add_widget_by_hand, Toast.LENGTH_LONG).show();
            }
        }), null);

        form.settings("widget_flip");

        form.group(getString(R.string.playlists));
        List<Spotify.Item> items = Spotify.items(this);
        for (int i = 0; i < items.size(); i++) form.add(row(items.get(i), i > 0), null);
        form.add(form.row(Ui.icon(this, R.drawable.ic_plus, Ui.ACCENT), getString(R.string.add_playlist), "", null, v -> ask()), null);
        TextView how = Ui.text(this, getString(R.string.playlists_how), 15, Ui.DIM);
        how.setPadding(dp(20), dp(16), dp(20), 0);
        form.list.addView(how);
        form.refresh(false);
        form.list.post(() -> ((View) form.list.getParent()).scrollTo(0, at));
    }

    private View row(Spotify.Item item, boolean canMove) {
        LinearLayout row = new LinearLayout(this);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setPadding(dp(12), dp(10), dp(8), dp(10));
        ImageView cover = new ImageView(this);
        cover.setImageResource(R.drawable.widget_no_cover);
        Hub.WORK.execute(() -> {
            Bitmap b = Spotify.cover(this, item.path);
            if (b != null) Hub.MAIN.post(() -> cover.setImageBitmap(b));
        });
        cover.setClipToOutline(true);
        cover.setBackground(Ui.shape(Ui.LINE, dp(10)));
        row.addView(cover, new LinearLayout.LayoutParams(dp(52), dp(52)));
        String name = item.title.isEmpty() ? getString(R.string.playlist) : item.title;
        TextView t = Ui.text(this, name, 17, Ui.INK);
        t.setSingleLine(true);
        t.setEllipsize(TextUtils.TruncateAt.END);
        t.setPadding(dp(14), 0, dp(8), 0);
        row.addView(t, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1));
        if (canMove) row.addView(small("\u2191", getString(R.string.move_earlier), v -> Spotify.moveUp(this, item.path)));
        row.addView(small("\u2715", getString(R.string.remove_app, name), v -> Spotify.remove(this, item.path)));
        row.setOnClickListener(v -> Music.play(getApplicationContext(), item.path));
        return row;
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
