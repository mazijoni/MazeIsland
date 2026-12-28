package com.mazedev.island2;

import android.content.Context;
import android.content.res.ColorStateList;
import android.graphics.Typeface;
import android.graphics.drawable.ColorDrawable;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.LayerDrawable;
import android.graphics.drawable.RippleDrawable;
import android.graphics.drawable.StateListDrawable;
import android.os.Build;
import android.view.View;
import android.view.WindowInsets;
import android.widget.ImageView;
import android.widget.Switch;
import android.widget.TextView;

/** Colors and small pieces shared by the app's own screens. On Android 12 and up the colors come from the wallpaper. */
final class Ui {
    static int BACK = 0xFF100E14, CARD = 0xFF211E27, LINE = 0xFF332F3A, INK = 0xFFEDE8F0, DIM = 0xFFABA4B3, ACCENT = 0xFFD9A8FF, ON_ACCENT = 0xFF35104F;
    /** For the drawing of the island. */
    static int GLOW_1 = 0xFF7B46A8, GLOW_2 = 0xFF356B8C, GLOW_3 = 0xFFB5577E;

    /** Before a screen is built, since the wallpaper may have changed. */
    static void load(Context c) {
        if (Build.VERSION.SDK_INT < 31) return;
        BACK = c.getColor(android.R.color.system_neutral1_900);
        CARD = c.getColor(android.R.color.system_neutral1_800);
        LINE = c.getColor(android.R.color.system_neutral2_700);
        INK = c.getColor(android.R.color.system_neutral1_50);
        DIM = c.getColor(android.R.color.system_neutral2_300);
        ACCENT = c.getColor(android.R.color.system_accent1_200);
        ON_ACCENT = c.getColor(android.R.color.system_accent1_800);
        GLOW_1 = c.getColor(android.R.color.system_accent1_600);
        GLOW_2 = c.getColor(android.R.color.system_accent2_500);
        GLOW_3 = c.getColor(android.R.color.system_accent3_400);
    }

    static int dp(Context c, float v) {
        return Math.round(v * c.getResources().getDisplayMetrics().density);
    }

    static TextView text(Context c, String s, float size, int color) {
        TextView t = new TextView(c);
        t.setText(s);
        t.setTextSize(size);
        t.setTextColor(color);
        return t;
    }

    /** Pixels have Google's own font; other phones quietly use theirs. */
    static Typeface strong() {
        return Typeface.create(Typeface.create("google-sans", Typeface.NORMAL), 600, false);
    }

    static TextView title(Context c, String s) {
        TextView t = text(c, s, 32, INK);
        t.setTypeface(strong());
        t.setAccessibilityHeading(true);
        return t;
    }

    static ImageView icon(Context c, int which, int color) {
        ImageView v = new ImageView(c);
        v.setImageResource(which);
        v.setImageTintList(ColorStateList.valueOf(color));
        v.setScaleType(ImageView.ScaleType.CENTER_INSIDE);
        return v;
    }

    static GradientDrawable shape(int color, float radius) {
        GradientDrawable d = new GradientDrawable();
        d.setColor(color);
        d.setCornerRadius(radius);
        return d;
    }

    static int fade(int color, float alpha) {
        return Math.round(255 * alpha) << 24 | color & 0xFFFFFF;
    }

    static RippleDrawable ripple() {
        return new RippleDrawable(ColorStateList.valueOf(fade(INK, 0.16f)), null, new ColorDrawable(0xFFFFFFFF));
    }

    /** The same on something that has a shape and color of its own. */
    static RippleDrawable ripple(GradientDrawable on) {
        return new RippleDrawable(ColorStateList.valueOf(fade(INK, 0.16f)), on, null);
    }

    static void clickable(View v, View.OnClickListener click) {
        v.setBackground(ripple());
        v.setOnClickListener(click);
    }

    /** Keeps content clear of the system bars. */
    static void insets(View v) {
        v.setOnApplyWindowInsetsListener((w, insets) -> {
            android.graphics.Insets b = insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
            w.setPadding(b.left, b.top, b.right, b.bottom);
            return insets;
        });
    }

    static Switch toggle(Context c) {
        Switch w = new Switch(c);
        int[] on = {android.R.attr.state_checked}, any = {};
        StateListDrawable track = new StateListDrawable();
        GradientDrawable off = shape(CARD, dp(c, 16));
        off.setStroke(dp(c, 2), fade(DIM, 0.6f));
        off.setSize(dp(c, 52), dp(c, 32));
        GradientDrawable full = shape(ACCENT, dp(c, 16));
        full.setSize(dp(c, 52), dp(c, 32));
        track.addState(on, full);
        track.addState(any, off);
        StateListDrawable thumb = new StateListDrawable();
        thumb.addState(on, knob(c, ON_ACCENT, 24));
        thumb.addState(any, knob(c, DIM, 16));
        w.setTrackDrawable(track);
        w.setThumbDrawable(thumb);
        w.setTrackTintList(null);
        w.setThumbTintList(null);
        w.setSplitTrack(false);
        w.setShowText(false);
        w.setThumbTextPadding(0);
        w.setSwitchMinWidth(dp(c, 52));
        w.setBackground(null);
        return w;
    }

    private static Drawable knob(Context c, int color, int size) {
        GradientDrawable d = shape(color, dp(c, size / 2f));
        d.setSize(dp(c, size), dp(c, size));
        // Not an InsetDrawable: Android would make the track smaller by as much.
        LayerDrawable all = new LayerDrawable(new Drawable[]{d});
        int around = dp(c, (32 - size) / 2f);
        all.setLayerInset(0, around, around, around, around);
        return all;
    }

    private Ui() {}
}
