package com.mazedev.island2;

import android.content.Context;
import android.content.res.ColorStateList;
import android.graphics.Typeface;
import android.graphics.drawable.ColorDrawable;
import android.graphics.drawable.RippleDrawable;
import android.view.View;
import android.widget.TextView;

/** Colors and small pieces shared by the app's own screens. */
final class Ui {
    static final int BACK = 0xFF0D0B09, INK = 0xFFECE8DF, DIM = 0xFFA39C90, LINE = 0xFF2A251F, ACCENT = 0xFFC772FE;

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

    static TextView title(Context c, String s) {
        TextView t = text(c, s, 30, INK);
        t.setTypeface(Typeface.create(Typeface.DEFAULT, 600, false));
        t.setAccessibilityHeading(true);
        return t;
    }

    static RippleDrawable ripple() {
        return new RippleDrawable(ColorStateList.valueOf(0x30ECE8DF), null, new ColorDrawable(0xFFFFFFFF));
    }

    static void clickable(View v, View.OnClickListener click) {
        v.setBackground(ripple());
        v.setOnClickListener(click);
    }

    private Ui() {}
}
