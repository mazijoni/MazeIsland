package com.mazedev.island2;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.res.ColorStateList;
import android.graphics.drawable.ClipDrawable;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.LayerDrawable;
import android.transition.AutoTransition;
import android.transition.TransitionManager;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.SeekBar;
import android.widget.Switch;
import android.widget.TextView;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.function.BooleanSupplier;

/**
 * Builds a settings page: groups of rows with one background, like Android's own settings on a Pixel. Made of Android's
 * real controls, so it works with TalkBack and large text. A row that makes no difference right now isn't shown.
 */
final class Form {
    final LinearLayout list;
    private final Activity a;
    private final ScrollView scroll;
    private final List<LinearLayout> groups = new ArrayList<>();
    private final Map<View, BooleanSupplier> rules = new HashMap<>();
    private LinearLayout group;
    /** After any change. */
    Runnable changed = () -> {};

    Form(Activity a) {
        this.a = a;
        Ui.load(a);
        scroll = new ScrollView(a);
        scroll.setBackgroundColor(Ui.BACK);
        scroll.setClipToPadding(false);
        // With a keyboard Android would turn the whole page gray to say it can be scrolled.
        scroll.setDefaultFocusHighlightEnabled(false);
        list = new LinearLayout(a);
        list.setOrientation(LinearLayout.VERTICAL);
        list.setPadding(dp(16), 0, dp(16), dp(40));
        scroll.addView(list);
        Ui.insets(scroll);
        a.setContentView(scroll);
    }

    /** The name of a page, under a way back. */
    void title(String name) {
        ImageView back = Ui.icon(a, R.drawable.ic_back, Ui.INK);
        back.setContentDescription(a.getString(R.string.back));
        back.setPadding(dp(12), dp(12), dp(12), dp(12));
        back.setBackground(Ui.ripple(Ui.shape(Ui.CARD, dp(24))));
        back.setOnClickListener(v -> a.finish());
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(dp(48), dp(48));
        p.topMargin = dp(8);
        list.addView(back, p);
        TextView t = Ui.title(a, name);
        t.setPadding(dp(4), dp(20), dp(4), dp(4));
        list.addView(t);
    }

    /** A new group. The name may be empty. */
    Form group(String name) {
        if (!name.isEmpty()) {
            TextView t = Ui.text(a, name, 15, Ui.ACCENT);
            t.setTypeface(Ui.strong());
            t.setPadding(dp(20), dp(24), dp(20), dp(8));
            t.setAccessibilityHeading(true);
            list.addView(t);
        }
        group = new LinearLayout(a);
        group.setOrientation(LinearLayout.VERTICAL);
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        p.topMargin = name.isEmpty() ? dp(16) : 0;
        list.addView(group, p);
        groups.add(group);
        return this;
    }

    /** Settings from the engine's table, by key. */
    Form settings(String... keys) {
        for (String key : keys) setting(key, null);
        return this;
    }

    /** One that only shows while {@code when} says so. */
    Form setting(String key, BooleanSupplier when) {
        Prefs.Spec s = Prefs.spec(key);
        View row = s.type.equals("toggle") ? toggle(s) : s.type.equals("slider") ? slider(s) : choice(s);
        return add(row, when);
    }

    Form add(View row, BooleanSupplier when) {
        GradientDrawable shape = new GradientDrawable();
        shape.setColor(Ui.CARD);
        row.setTag(shape);
        row.setBackground(row.isClickable() ? Ui.ripple(shape) : shape);
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        p.bottomMargin = dp(2);
        group.addView(row, p);
        if (when != null) rules.put(row, when);
        return this;
    }

    /** The group that's being filled. */
    LinearLayout current() {
        return group;
    }

    /** Shows and hides what's needed, and rounds the ends of each group. */
    void refresh(boolean smooth) {
        if (smooth) TransitionManager.beginDelayedTransition(list, new AutoTransition().setDuration(160).setOrdering(AutoTransition.ORDERING_TOGETHER));
        for (Map.Entry<View, BooleanSupplier> e : rules.entrySet()) e.getKey().setVisibility(e.getValue().getAsBoolean() ? View.VISIBLE : View.GONE);
        for (LinearLayout g : groups) {
            View first = null, last = null;
            for (int i = 0; i < g.getChildCount(); i++) {
                View v = g.getChildAt(i);
                if (v.getVisibility() != View.VISIBLE) continue;
                if (first == null) first = v;
                last = v;
            }
            for (int i = 0; i < g.getChildCount(); i++) {
                View v = g.getChildAt(i);
                float top = dp(v == first ? 24 : 5), bottom = dp(v == last ? 24 : 5);
                if (v.getTag() instanceof GradientDrawable) {
                    ((GradientDrawable) v.getTag()).setCornerRadii(new float[]{top, top, top, top, bottom, bottom, bottom, bottom});
                }
            }
        }
    }

    boolean on(String key) {
        return value(key) != 0;
    }

    float value(String key) {
        return Prefs.get(a, key);
    }

    private void set(Prefs.Spec s, float value) {
        Prefs.set(a, s, value);
        refresh(true);
        changed.run();
    }

    // ---- rows ----

    /** Words, with something in front or behind. Both may be null, and the hint empty. */
    LinearLayout row(View start, String title, String hint, View end, View.OnClickListener click) {
        LinearLayout row = new LinearLayout(a);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setPadding(dp(20), dp(14), dp(20), dp(14));
        row.setMinimumHeight(dp(64));
        if (start != null) {
            LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(dp(24), dp(24));
            p.rightMargin = dp(18);
            row.addView(start, p);
        }
        LinearLayout words = new LinearLayout(a);
        words.setOrientation(LinearLayout.VERTICAL);
        words.addView(Ui.text(a, title, 17, Ui.INK));
        if (!hint.isEmpty()) {
            TextView h = Ui.text(a, hint, 14, Ui.DIM);
            h.setPadding(0, dp(2), 0, 0);
            words.addView(h);
        }
        row.addView(words, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1));
        if (end != null) {
            LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
            p.leftMargin = dp(16);
            row.addView(end, p);
        }
        if (click != null) row.setOnClickListener(click);
        return row;
    }

    private View toggle(Prefs.Spec s) {
        Switch w = Ui.toggle(a);
        w.setChecked(Prefs.get(a, s) != 0);
        w.setContentDescription(s.label);
        w.setOnCheckedChangeListener((v, on) -> set(s, on ? 1 : 0));
        return row(null, s.label, s.hint, w, v -> w.toggle());
    }

    private View slider(Prefs.Spec s) {
        LinearLayout box = new LinearLayout(a);
        box.setOrientation(LinearLayout.VERTICAL);
        TextView value = Ui.text(a, format(s, Prefs.get(a, s)), 17, Ui.ACCENT);
        View head = row(null, s.label, s.hint, value, null);
        head.setMinimumHeight(0);
        head.setPadding(dp(20), dp(16), dp(20), 0);
        box.addView(head);

        SeekBar bar = new SeekBar(a);
        bar.setContentDescription(s.label);
        bar.setMax(Math.round((s.max - s.min) / s.step));
        GradientDrawable all = Ui.shape(Ui.LINE, dp(8)), done = Ui.shape(Ui.ACCENT, dp(8));
        LayerDrawable track = new LayerDrawable(new Drawable[]{all, new ClipDrawable(done, Gravity.LEFT, ClipDrawable.HORIZONTAL)});
        track.setId(0, android.R.id.background);
        track.setId(1, android.R.id.progress);
        for (int i = 0; i < 2; i++) {
            track.setLayerHeight(i, dp(16));
            track.setLayerGravity(i, Gravity.CENTER_VERTICAL | Gravity.FILL_HORIZONTAL);
        }
        GradientDrawable thumb = Ui.shape(Ui.INK, dp(3));
        thumb.setSize(dp(6), dp(32));
        bar.setProgressTintList(null);
        bar.setProgressBackgroundTintList(null);
        bar.setThumbTintList(null);
        bar.setProgressDrawable(track);
        bar.setThumb(thumb);
        bar.setThumbOffset(dp(3));
        bar.setSplitTrack(false);
        bar.setBackground(null);
        bar.setMinHeight(dp(32));
        bar.setMaxHeight(dp(32));
        bar.setPadding(dp(8), 0, dp(8), 0);
        bar.setProgress(Math.round((Prefs.get(a, s) - s.min) / s.step));
        bar.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener() {
            @Override
            public void onProgressChanged(SeekBar b, int step, boolean user) {
                float v = s.min + step * s.step;
                value.setText(format(s, v));
                Prefs.set(a, s, v);
                changed.run();
            }

            @Override
            public void onStartTrackingTouch(SeekBar b) {}

            @Override
            public void onStopTrackingTouch(SeekBar b) {}
        });

        // One step at a time, for when a finger is too coarse.
        LinearLayout line = new LinearLayout(a);
        line.setGravity(Gravity.CENTER_VERTICAL);
        line.setPadding(dp(8), dp(4), dp(8), dp(8));
        line.addView(step(R.drawable.ic_minus, R.string.less, s, bar, -1), new LinearLayout.LayoutParams(dp(44), dp(48)));
        line.addView(bar, new LinearLayout.LayoutParams(0, dp(48), 1));
        line.addView(step(R.drawable.ic_plus, R.string.more, s, bar, 1), new LinearLayout.LayoutParams(dp(44), dp(48)));
        box.addView(line);
        return box;
    }

    private View step(int icon, int says, Prefs.Spec s, SeekBar bar, int by) {
        ImageView v = Ui.icon(a, icon, Ui.DIM);
        v.setPadding(dp(11), dp(13), dp(11), dp(13));
        v.setContentDescription(a.getString(says, s.label));
        v.setBackground(Ui.ripple(null));
        v.setOnClickListener(w -> bar.setProgress(bar.getProgress() + by));
        return v;
    }

    private String format(Prefs.Spec s, float v) {
        if (v == 0 && (s.key.equals("tint") || s.key.equals("charge_limit") || s.key.equals("blur"))) return a.getString(R.string.off);
        if (v == 0 && s.key.equals("auto_close")) return a.getString(R.string.never);
        return Math.round(v) + s.unit;
    }

    /** Up to three choices are right there, more are in a list. */
    private View choice(Prefs.Spec s) {
        if (s.choices.length > 3) {
            TextView value = Ui.text(a, s.choices[(int) Prefs.get(a, s)], 17, Ui.ACCENT);
            return row(null, s.label, s.hint, value, v -> new AlertDialog.Builder(a)
                    .setTitle(s.label)
                    .setSingleChoiceItems(s.choices, (int) Prefs.get(a, s), (d, which) -> {
                        value.setText(s.choices[which]);
                        d.dismiss();
                        set(s, which);
                    })
                    .show());
        }
        LinearLayout box = new LinearLayout(a);
        box.setOrientation(LinearLayout.VERTICAL);
        View head = row(null, s.label, s.hint, null, null);
        head.setMinimumHeight(0);
        head.setPadding(dp(20), dp(16), dp(20), dp(12));
        box.addView(head);
        LinearLayout buttons = new LinearLayout(a);
        buttons.setPadding(dp(16), 0, dp(16), dp(16));
        for (int i = 0; i < s.choices.length; i++) {
            int which = i;
            TextView b = Ui.text(a, s.choices[i], 15, Ui.INK);
            b.setGravity(Gravity.CENTER);
            b.setPadding(dp(4), 0, dp(4), 0);
            b.setMaxLines(2);
            b.setOnClickListener(v -> {
                pick(buttons, which);
                set(s, which);
            });
            LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(0, dp(48), 1);
            p.leftMargin = i == 0 ? 0 : dp(4);
            buttons.addView(b, p);
        }
        pick(buttons, (int) Prefs.get(a, s));
        box.addView(buttons);
        return box;
    }

    private void pick(LinearLayout buttons, int which) {
        for (int i = 0; i < buttons.getChildCount(); i++) {
            TextView b = (TextView) buttons.getChildAt(i);
            boolean on = i == which;
            b.setSelected(on);
            b.setBackground(Ui.ripple(Ui.shape(on ? Ui.ACCENT : Ui.LINE, dp(on ? 24 : 12))));
            b.setTextColor(on ? Ui.ON_ACCENT : Ui.INK);
            b.setTypeface(on ? Ui.strong() : null);
        }
    }

    int dp(float v) {
        return Ui.dp(a, v);
    }
}
