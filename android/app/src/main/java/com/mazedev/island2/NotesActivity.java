package com.mazedev.island2;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.graphics.Bitmap;
import android.graphics.drawable.GradientDrawable;
import android.net.Uri;
import android.os.Bundle;
import android.text.InputType;
import android.text.TextUtils;
import android.text.format.DateUtils;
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

import java.util.ArrayList;
import java.util.List;
import java.util.function.Function;

/** All notes and saved websites, for when the island is too small. */
public final class NotesActivity extends Activity {
    static final String SITES = "sites";

    private Notes notes;
    private boolean sites;
    private LinearLayout list;
    private TextView noteTab, siteTab, add;
    private final Runnable refresh = this::show;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        Ui.load(this);
        notes = Notes.get(this);
        sites = state != null ? state.getBoolean(SITES) : getIntent().getBooleanExtra(SITES, false);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(Ui.BACK);
        TextView title = Ui.title(this, getString(R.string.notes));
        title.setPadding(dp(20), dp(28), dp(20), dp(12));
        root.addView(title);

        LinearLayout bar = new LinearLayout(this);
        bar.setPadding(dp(16), 0, dp(8), dp(12));
        bar.addView(noteTab = tab(R.string.notes, false));
        bar.addView(siteTab = tab(R.string.websites, true));
        bar.addView(new View(this), new LinearLayout.LayoutParams(0, 1, 1));
        add = Ui.text(this, "", 15, Ui.ACCENT);
        add.setGravity(Gravity.CENTER);
        add.setPadding(dp(12), 0, dp(12), 0);
        Ui.clickable(add, v -> add());
        bar.addView(add, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, dp(44)));
        root.addView(bar);

        ScrollView scroll = new ScrollView(this);
        list = new LinearLayout(this);
        list.setOrientation(LinearLayout.VERTICAL);
        list.setPadding(0, 0, 0, dp(32));
        scroll.addView(list);
        root.addView(scroll, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1));
        root.setOnApplyWindowInsetsListener((v, insets) -> {
            android.graphics.Insets b = insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
            v.setPadding(b.left, b.top, b.right, b.bottom);
            return insets;
        });
        setContentView(root);
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        sites = intent.getBooleanExtra(SITES, sites);
    }

    @Override
    protected void onSaveInstanceState(Bundle out) {
        super.onSaveInstanceState(out);
        out.putBoolean(SITES, sites);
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
        notes.flush();
    }

    private TextView tab(int label, boolean forSites) {
        TextView t = Ui.text(this, getString(label), 15, Ui.INK);
        t.setGravity(Gravity.CENTER);
        t.setPadding(dp(18), 0, dp(18), 0);
        t.setOnClickListener(v -> {
            sites = forSites;
            show();
        });
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, dp(44));
        p.setMarginStart(dp(4));
        p.setMarginEnd(dp(4));
        t.setLayoutParams(p);
        return t;
    }

    private void paint(TextView tab, boolean on) {
        GradientDrawable d = new GradientDrawable();
        d.setCornerRadius(dp(22));
        d.setColor(on ? Ui.INK : Ui.LINE);
        tab.setBackground(d);
        tab.setTextColor(on ? Ui.BACK : Ui.INK);
        tab.setSelected(on);
    }

    private void show() {
        paint(noteTab, !sites);
        paint(siteTab, sites);
        add.setText(sites ? R.string.add_site : R.string.new_page);
        list.removeAllViews();
        if (sites) {
            for (Notes.Saved s : new ArrayList<>(notes.sites)) {
                ImageView icon = new ImageView(this);
                Hub.WORK.execute(() -> {
                    Bitmap b = Site.icon(this, s.url, s.title, dp(40));
                    Hub.MAIN.post(() -> icon.setImageBitmap(b));
                });
                list.addView(row(icon, s.title, s.host(), v -> open(s), v -> siteMenu(s)));
            }
            if (notes.sites.isEmpty()) empty(R.string.no_sites);
        } else {
            List<Notes.Page> pages = new ArrayList<>(notes.pages);
            pages.removeIf(Notes.Page::blank);
            pages.sort((a, b) -> Long.compare(b.edited, a.edited));
            for (Notes.Page p : pages) {
                long now = System.currentTimeMillis();
                String when = now - p.edited < DateUtils.MINUTE_IN_MILLIS ? getString(R.string.just_now)
                        : DateUtils.getRelativeTimeSpanString(p.edited, now, DateUtils.MINUTE_IN_MILLIS).toString();
                String rest = p.text.trim().substring(Math.min(p.title().length(), p.text.trim().length())).replaceAll("\\s+", " ").trim();
                list.addView(row(null, p.title(), rest.isEmpty() ? when : when + "  " + rest, v -> edit(p), v -> pageMenu(p)));
            }
            if (pages.isEmpty()) empty(R.string.no_notes);
        }
    }

    private void empty(int text) {
        TextView t = Ui.text(this, getString(text), 15, Ui.DIM);
        t.setPadding(dp(20), dp(20), dp(20), dp(20));
        list.addView(t);
    }

    private View row(View icon, String title, String detail, View.OnClickListener open, View.OnClickListener menu) {
        LinearLayout row = new LinearLayout(this);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setPadding(dp(20), dp(10), dp(4), dp(10));
        row.setMinimumHeight(dp(64));
        if (icon != null) {
            LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(dp(40), dp(40));
            p.setMarginEnd(dp(16));
            row.addView(icon, p);
        }
        LinearLayout words = new LinearLayout(this);
        words.setOrientation(LinearLayout.VERTICAL);
        for (TextView t : new TextView[]{Ui.text(this, title, 16, Ui.INK), Ui.text(this, detail, 14, Ui.DIM)}) {
            t.setSingleLine(true);
            t.setEllipsize(TextUtils.TruncateAt.END);
            words.addView(t);
        }
        row.addView(words, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1));
        TextView more = Ui.text(this, "\u22EE", 22, Ui.DIM);
        more.setGravity(Gravity.CENTER);
        more.setContentDescription(getString(R.string.more_for, title));
        Ui.clickable(more, menu);
        row.addView(more, new LinearLayout.LayoutParams(dp(48), dp(48)));
        Ui.clickable(row, open);
        row.setOnLongClickListener(v -> {
            menu.onClick(v);
            return true;
        });
        return row;
    }

    // ---- actions ----

    private void add() {
        if (sites) ask(R.string.add_site_title, "", R.string.site_address, InputType.TYPE_TEXT_VARIATION_URI, typed -> {
            String url = Site.address(typed);
            if (url == null) return getString(R.string.site_wrong);
            notes.save(url, null);
            return null;
        });
        else edit(notes.add());
    }

    private void edit(Notes.Page p) {
        startActivity(new Intent(this, PageActivity.class).putExtra(PageActivity.ID, p.id));
    }

    private void open(Notes.Saved s) {
        Apps.start(this, new Intent(Intent.ACTION_VIEW, Uri.parse(s.url)));
    }

    private void pageMenu(Notes.Page p) {
        new AlertDialog.Builder(this).setItems(new String[]{getString(R.string.share), getString(R.string.delete)}, (d, i) -> {
            if (i == 0) {
                startActivity(Intent.createChooser(new Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, p.text), null));
            } else {
                sure(p.title(), () -> notes.remove(p));
            }
        }).show();
    }

    private void siteMenu(Notes.Saved s) {
        String[] items = {getString(R.string.rename), getString(R.string.to_shortcuts), getString(R.string.share), getString(R.string.delete)};
        new AlertDialog.Builder(this).setItems(items, (d, i) -> {
            if (i == 0) {
                ask(R.string.rename, s.title, R.string.site_name, InputType.TYPE_TEXT_FLAG_CAP_SENTENCES, typed -> {
                    if (typed.trim().isEmpty()) return getString(R.string.name_missing);
                    s.title = typed.trim();
                    s.named = true;
                    notes.changed();
                    return null;
                });
            } else if (i == 1) {
                List<String> chosen = Apps.chosen(this);
                String shortcut = Site.shortcut(s.url, s.title);
                boolean full = chosen.size() >= Apps.MAX;
                if (shortcut != null && !full && !chosen.contains(shortcut)) {
                    chosen.add(shortcut);
                    Apps.choose(this, chosen);
                }
                Toast.makeText(this, full ? getString(R.string.pick_apps_max, Apps.MAX) : getString(R.string.added), Toast.LENGTH_SHORT).show();
            } else if (i == 2) {
                startActivity(Intent.createChooser(new Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, s.url), null));
            } else {
                sure(s.title, () -> notes.remove(s));
            }
        }).show();
    }

    private void sure(String what, Runnable delete) {
        new AlertDialog.Builder(this)
                .setTitle(R.string.delete_question)
                .setMessage(what)
                .setPositiveButton(R.string.delete, (d, w) -> {
                    delete.run();
                    show();
                })
                .setNegativeButton(android.R.string.cancel, null)
                .show();
    }

    /** {@code use} returns what's wrong with the text, or null when it's fine. */
    private void ask(int title, String now, int hint, int type, Function<String, String> use) {
        EditText field = new EditText(this);
        field.setHint(hint);
        field.setSingleLine(true);
        field.setInputType(InputType.TYPE_CLASS_TEXT | type);
        field.setText(now);
        field.setSelection(now.length());
        LinearLayout box = new LinearLayout(this);
        box.setPadding(dp(20), dp(8), dp(20), 0);
        box.addView(field, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1));
        AlertDialog dialog = new AlertDialog.Builder(this)
                .setTitle(title)
                .setView(box)
                .setPositiveButton(R.string.save, null)
                .setNegativeButton(android.R.string.cancel, null)
                .create();
        dialog.getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_STATE_VISIBLE);
        dialog.show();
        field.requestFocus();
        dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener(v -> {
            String wrong = use.apply(field.getText().toString());
            if (wrong != null) {
                field.setError(wrong);
                return;
            }
            dialog.dismiss();
            show();
        });
    }

    private int dp(float v) {
        return Ui.dp(this, v);
    }
}
