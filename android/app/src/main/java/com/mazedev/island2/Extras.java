package com.mazedev.island2;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Matrix;
import android.graphics.Paint;
import android.graphics.PixelFormat;
import android.graphics.SweepGradient;
import android.hardware.Sensor;
import android.hardware.SensorEvent;
import android.hardware.SensorEventListener;
import android.hardware.SensorManager;
import android.os.Build;
import android.os.SystemClock;
import android.view.RoundedCorner;
import android.view.View;
import android.view.WindowManager;
import android.view.WindowManager.LayoutParams;

/** Small helpers next to the island, all off until they're turned on: edge light, warm screen, shake for the flashlight. */
final class Extras implements SensorEventListener {
    private final Context context;
    private final WindowManager windows;
    private final Runnable torch;
    private View warm;
    private EdgeLight light;
    private boolean listening, screenOn = true;

    Extras(Context c, WindowManager windows, Runnable torch) {
        context = c;
        this.windows = windows;
        this.torch = torch;
        update();
    }

    void screen(boolean on) {
        screenOn = on;
        update();
    }

    /** After a setting changed. */
    void update() {
        int strength = Math.round(Prefs.get(context, "tint"));
        if (strength > 0) {
            if (warm == null) {
                warm = new View(context);
                windows.addView(warm, whole("Maze Warm"));
            }
            warm.setBackgroundColor(Math.round(strength * 1.6f) << 24 | 0xFF7A14);
        } else if (warm != null) {
            windows.removeViewImmediate(warm);
            warm = null;
        }
        boolean want = screenOn && Prefs.get(context, "shake") != 0;
        SensorManager sensors = context.getSystemService(SensorManager.class);
        Sensor motion = sensors.getDefaultSensor(Sensor.TYPE_ACCELEROMETER);
        if (want && !listening && motion != null) listening = sensors.registerListener(this, motion, SensorManager.SENSOR_DELAY_UI);
        if (!want && listening) {
            sensors.unregisterListener(this);
            listening = false;
        }
    }

    void stop() {
        if (listening) context.getSystemService(SensorManager.class).unregisterListener(this);
        if (warm != null) windows.removeViewImmediate(warm);
        if (light != null) light.end();
        warm = null;
        listening = false;
    }

    /** Over the whole screen, but never in the way of a finger. */
    private static LayoutParams whole(String title) {
        LayoutParams p = new LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT, LayoutParams.TYPE_ACCESSIBILITY_OVERLAY,
                LayoutParams.FLAG_NOT_FOCUSABLE | LayoutParams.FLAG_NOT_TOUCHABLE | LayoutParams.FLAG_LAYOUT_IN_SCREEN
                        | LayoutParams.FLAG_LAYOUT_NO_LIMITS | LayoutParams.FLAG_HARDWARE_ACCELERATED, PixelFormat.TRANSLUCENT);
        p.layoutInDisplayCutoutMode = LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS;
        p.setFitInsetsTypes(0);
        p.setTitle(title);
        return p;
    }

    // ---- shake ----

    private int shakes;
    private float last;
    private long shookAt, doneAt;

    @Override
    public void onSensorChanged(SensorEvent e) {
        long now = SystemClock.elapsedRealtime();
        float x = e.values[0];
        // Three hard moves, each the other way from the one before.
        if (now - shookAt > 500) shakes = 0;
        if (Math.abs(x) < 15 || now - doneAt < 1500 || shakes > 0 && Math.signum(x) == Math.signum(last)) return;
        last = x;
        shookAt = now;
        if (++shakes < 3) return;
        shakes = 0;
        doneAt = now;
        torch.run();
    }

    @Override
    public void onAccuracyChanged(Sensor s, int accuracy) {}

    // ---- edge light ----

    void light(int color) {
        if (light != null) light.end();
        light = new EdgeLight(color | 0xFF000000);
        windows.addView(light, whole("Maze Light"));
    }

    /** Two lights chase each other once around the edge of the screen. */
    private final class EdgeLight extends View {
        private static final long LENGTH = 2600;
        private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        private final Matrix turn = new Matrix();
        private final long start = SystemClock.uptimeMillis();
        private final int color;
        private SweepGradient sweep;
        private boolean gone;

        EdgeLight(int color) {
            super(context);
            this.color = color;
            paint.setStyle(Paint.Style.STROKE);
        }

        @Override
        protected void onSizeChanged(int w, int h, int ow, int oh) {
            int none = color & 0xFFFFFF;
            sweep = new SweepGradient(w / 2f, h / 2f, new int[]{none, color, none, none, color, none}, new float[]{0, 0.24f, 0.26f, 0.5f, 0.74f, 0.76f});
            paint.setShader(sweep);
        }

        @Override
        protected void onDraw(Canvas c) {
            float t = (SystemClock.uptimeMillis() - start) / (float) LENGTH;
            if (t >= 1) {
                post(this::end);
                return;
            }
            float density = getResources().getDisplayMetrics().density, round = 28 * density;
            if (Build.VERSION.SDK_INT >= 31 && getRootWindowInsets() != null) {
                RoundedCorner corner = getRootWindowInsets().getRoundedCorner(RoundedCorner.POSITION_TOP_LEFT);
                if (corner != null) round = corner.getRadius();
            }
            turn.setRotate(360 * t, getWidth() / 2f, getHeight() / 2f);
            sweep.setLocalMatrix(turn);
            float fade = Math.min(1, Math.min(t, 1 - t) * 6);
            // From wide and faint to narrow and bright, which looks like light.
            for (float[] line : new float[][]{{18, 0.10f}, {11, 0.18f}, {6, 0.35f}, {2.5f, 1}}) {
                paint.setStrokeWidth(line[0] * density);
                paint.setAlpha(Math.round(255 * line[1] * fade));
                c.drawRoundRect(0, 0, getWidth(), getHeight(), round, round, paint);
            }
            postInvalidateOnAnimation();
        }

        void end() {
            if (gone) return;
            gone = true;
            windows.removeViewImmediate(this);
            if (light == this) light = null;
        }
    }
}
