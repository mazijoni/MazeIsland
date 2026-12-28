package com.mazedev.island2;

import android.app.Activity;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Outline;
import android.graphics.Paint;
import android.graphics.RadialGradient;
import android.graphics.RenderEffect;
import android.graphics.Shader;
import android.graphics.drawable.GradientDrawable;
import android.os.Build;
import android.view.Gravity;
import android.view.View;
import android.view.ViewOutlineProvider;
import android.widget.FrameLayout;
import android.widget.TextView;

/** A bit of pretend home screen in the wallpaper's colors, to show the island and its blobs on. */
final class Scene extends View {
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final boolean icons;

    Scene(Activity a, boolean icons) {
        super(a);
        this.icons = icons;
        setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
    }

    @Override
    protected void onDraw(Canvas c) {
        float w = getWidth(), h = getHeight();
        c.drawColor(blend(Ui.GLOW_1, 0xFF000000, 0.35f));
        glow(c, w * 0.1f, h * 0.05f, w * 0.8f, Ui.GLOW_3);
        glow(c, w * 0.95f, h * 0.45f, w * 0.75f, Ui.GLOW_2);
        glow(c, w * 0.2f, h * 0.95f, w * 0.7f, Ui.GLOW_1);
        if (!icons) return;
        // Something with edges, or blur has nothing to show.
        int[] colors = {0xFFFFFFFF, 0xFFFFC44D, 0xFF4FC3F7, 0xFFFF7A70, 0xFF7BE0A0, 0xFFFFFFFF, 0xFFC9A6FF, 0xFFFFC44D};
        float step = w / 4;
        for (int i = 0; i < 8; i++) {
            paint.setColor(colors[i]);
            c.drawCircle(step * (i % 4 + 0.5f), h * (i < 4 ? 0.3f : 0.74f), step * 0.27f, paint);
        }
    }

    private void glow(Canvas c, float x, float y, float r, int color) {
        paint.setShader(new RadialGradient(x, y, r, color, color & 0xFFFFFF, Shader.TileMode.CLAMP));
        c.drawCircle(x, y, r, paint);
        paint.setShader(null);
    }

    static int blend(int a, int b, float t) {
        return Color.rgb(Math.round(Color.red(a) + (Color.red(b) - Color.red(a)) * t), Math.round(Color.green(a) + (Color.green(b) - Color.green(a)) * t),
                Math.round(Color.blue(a) + (Color.blue(b) - Color.blue(a)) * t));
    }

    /** What a blob is made of, as it's set right now. */
    static GradientDrawable plate(Activity a, boolean there) {
        boolean acrylic = Prefs.get(a, "style") == 0;
        float dark = acrylic ? Prefs.get(a, "darkness") / 100 : 1;
        GradientDrawable d = Ui.shape(there ? Ui.fade(acrylic ? 0x121217 : 0, dark) : 0x22000000, Ui.dp(a, Math.min(26, Prefs.get(a, "roundness"))));
        if (there && acrylic) d.setStroke(Ui.dp(a, 1), 0x30FFFFFF);
        if (!there) d.setStroke(Ui.dp(a, 1.5f), 0x59FFFFFF, Ui.dp(a, 5), Ui.dp(a, 5));
        return d;
    }

    /** Shows what the darkness, blur and corners do, while you move them. */
    static final class Sample extends FrameLayout {
        private final Activity a;
        private final Scene behind;
        private final FrameLayout blob;
        private final TextView words;

        Sample(Activity a) {
            super(a);
            this.a = a;
            setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS);
            setClipToOutline(true);
            setOutlineProvider(round(28));
            int height = Ui.dp(a, 190), side = Ui.dp(a, 24), tall = Ui.dp(a, 104), top = (height - tall) / 2;
            addView(new Scene(a, true), new LayoutParams(LayoutParams.MATCH_PARENT, height));
            // The same picture again, blurred, and only visible through the blob.
            blob = new FrameLayout(a);
            blob.setClipToOutline(true);
            behind = new Scene(a, true);
            LayoutParams same = new LayoutParams(LayoutParams.MATCH_PARENT, height);
            same.setMargins(-side, -top, -side, 0);
            blob.addView(behind, same);
            words = Ui.text(a, a.getString(R.string.demo_song), 20, 0xFFFFFFFF);
            words.setTypeface(Ui.strong());
            words.setGravity(Gravity.CENTER);
            blob.addView(words, new LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT));
            LayoutParams p = new LayoutParams(LayoutParams.MATCH_PARENT, tall);
            p.setMargins(side, top, side, 0);
            addView(blob, p);
            update();
        }

        void update() {
            blob.setOutlineProvider(round(Prefs.get(a, "roundness")));
            blob.invalidateOutline();
            GradientDrawable plate = plate(a, true);
            plate.setCornerRadius(Ui.dp(a, Prefs.get(a, "roundness")));
            words.setBackground(plate);
            if (Build.VERSION.SDK_INT < 31) return;
            // As strong as in Plates: 40 dp at the most.
            float r = Prefs.get(a, "style") != 0 ? 0 : Prefs.get(a, "blur") / 100 * 40 * getResources().getDisplayMetrics().density / 2;
            behind.setRenderEffect(r < 1 ? null : RenderEffect.createBlurEffect(r, r, Shader.TileMode.CLAMP));
        }

        private ViewOutlineProvider round(float dp) {
            return new ViewOutlineProvider() {
                @Override
                public void getOutline(View v, Outline o) {
                    o.setRoundRect(0, 0, v.getWidth(), v.getHeight(), Ui.dp(a, dp));
                }
            };
        }
    }
}
