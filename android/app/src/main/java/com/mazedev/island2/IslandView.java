package com.mazedev.island2;

import android.content.ClipData;
import android.content.ClipDescription;
import android.content.ClipboardManager;
import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.BitmapShader;
import android.graphics.Canvas;
import android.graphics.ColorMatrix;
import android.graphics.ColorMatrixColorFilter;
import android.graphics.LinearGradient;
import android.graphics.Matrix;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.Rect;
import android.graphics.RectF;
import android.graphics.Region;
import android.graphics.Shader;
import android.graphics.Typeface;
import android.os.Build;
import android.os.SystemClock;
import android.text.Editable;
import android.text.InputType;
import android.text.StaticLayout;
import android.text.TextPaint;
import android.text.TextUtils;
import android.text.TextWatcher;
import android.util.SparseArray;
import android.util.TypedValue;
import android.view.Choreographer;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.WindowInsets;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputMethodManager;
import android.view.textclassifier.TextClassifier;
import android.widget.EditText;
import android.widget.FrameLayout;

import java.util.Random;

/**
 * Replays the engine's display list. There are no layout or animation decisions here: it asks for a frame, draws it, and
 * sleeps for as long as the engine says. List format: crates/core/src/list.rs.
 */
final class IslandView extends FrameLayout implements Choreographer.FrameCallback {
    interface Host {
        /**
         * The window in dp, then the parts that take touches in pixels: the box around all of them, and exactly. The host
         * may change {@code touch}.
         */
        void place(float left, float top, float right, float bottom, Rect box, Region touch, boolean typing);

        void act(int code, int key, float value);
    }

    private static final int SLOTS = 128;
    private static final ColorMatrixColorFilter GRAY;

    static {
        ColorMatrix m = new ColorMatrix();
        m.setSaturation(0);
        GRAY = new ColorMatrixColorFilter(m);
    }

    /** Text as the engine numbered it, with its measured form kept until the text or size changes. */
    private static final class Slot {
        String text = "";
        String cut;
        StaticLayout block;
        float max, size;
        int weight;
    }

    /** Shared by the island and the side bar. */
    private static final SparseArray<Picture> pictures = new SparseArray<>();

    private static final class Picture {
        final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG | Paint.FILTER_BITMAP_FLAG);
        final BitmapShader shader;
        final int width, height;

        Picture(Bitmap b) {
            shader = new BitmapShader(b, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP);
            paint.setShader(shader);
            width = b.getWidth();
            height = b.getHeight();
        }
    }

    private final Host host;
    private final boolean bar;
    private final float density;
    private final Plates plates;
    /** The blur windows this view may use. */
    private final int lowPlate, highPlate;
    private long engine;
    private int[] words = new int[4096];
    private boolean queued;

    private final Slot[] slots = new Slot[SLOTS];
    private final SparseArray<Path> icons = new SparseArray<>();
    private final SparseArray<Bitmap> glows = new SparseArray<>();
    private final Paint soft = new Paint(Paint.FILTER_BITMAP_FLAG);
    private final Paint fill = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint stroke = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final TextPaint type = new TextPaint(Paint.ANTI_ALIAS_FLAG | Paint.SUBPIXEL_TEXT_FLAG);
    private final Typeface[] faces = new Typeface[10];
    private final Path path = new Path();
    private final RectF rect = new RectF();
    private final Matrix matrix = new Matrix();
    private final Paint.FontMetrics metrics = new Paint.FontMetrics();

    /** Where the window is on the screen, in dp. */
    float originX, originY;

    IslandView(Context context, Host host, Plates plates, boolean bar) {
        super(context);
        this.host = host;
        this.plates = plates;
        lowPlate = bar ? 2 : 0;
        highPlate = bar ? 2 : 1;
        this.bar = bar;
        engine = Native.create(bar);
        density = getResources().getDisplayMetrics().density;
        setWillNotDraw(false);
        stroke.setStyle(Paint.Style.STROKE);
        stroke.setStrokeCap(Paint.Cap.ROUND);
        // Digits of equal width, so clocks don't wobble.
        type.setFontFeatureSettings("tnum");
        for (int i = 0; i < SLOTS; i++) slots[i] = new Slot();
        setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
    }

    private static double now() {
        // Keeps counting in deep sleep, which timers need.
        return SystemClock.elapsedRealtimeNanos() / 1e6;
    }

    void event(int kind, String text, double... nums) {
        if (engine == 0) return;
        Native.event(engine, now(), kind, text, nums);
        schedule();
    }

    static void picture(int id, Bitmap bitmap) {
        if (bitmap == null) pictures.remove(id);
        else pictures.put(id, new Picture(bitmap));
    }

    void release() {
        Choreographer.getInstance().removeFrameCallback(this);
        removeCallbacks(wake);
        if (engine != 0) Native.destroy(engine);
        engine = 0;
    }

    // ---- frame loop ----

    private final Runnable wake = this::schedule;

    private void schedule() {
        removeCallbacks(wake);
        if (!queued) {
            queued = true;
            Choreographer.getInstance().postFrameCallback(this);
        }
    }

    @Override
    public void doFrame(long frameTime) {
        queued = false;
        if (engine == 0) return;
        int size = Native.frame(engine, now(), words);
        if (size < 0) {
            words = new int[-size * 2];
            Native.read(engine, words);
        }
        int next = words[2];
        prepare();
        if (engine == 0) return;
        box.set((int) (at(3) * density), (int) (at(4) * density), (int) (at(5) * density), (int) (at(6) * density));
        host.place(at(16), at(17), at(18), at(19), box, touch, (words[12] & 1) != 0);
        placeField();
        if ((words[12] & 4) != 0) invalidate();
        if (next == 0) schedule();
        else if (next > 0 && !queued) postDelayed(wake, next);
    }

    private float at(int i) {
        return Float.intBitsToFloat(words[i]);
    }

    /** The one-time part of the list: new strings, new icons, things to do. */
    private void prepare() {
        final int end = words[0];
        touch.setEmpty();
        beginPlates();
        for (int i = 20; i < end; ) {
            switch (words[i]) {
                case 20: {
                    int length = words[i + 2];
                    char[] chars = new char[length];
                    for (int c = 0; c < length; c++) chars[c] = (char) words[i + 3 + c];
                    Slot s = slots[words[i + 1]];
                    s.text = new String(chars);
                    s.cut = null;
                    s.block = null;
                    i += 3 + length;
                    break;
                }
                case 21: {
                    int length = words[i + 2];
                    icons.put(words[i + 1], readPath(i + 3, i + 3 + length));
                    i += 3 + length;
                    break;
                }
                case 23:
                    for (int k = 0; k < 4; k++) {
                        now[k] = at(i + 2 + k);
                        rest[k] = at(i + 6 + k);
                    }
                    plates.put(words[i + 1], now, rest, at(i + 10), at(i + 11));
                    i += 12;
                    break;
                case 24:
                    touch.union(new Rect((int) (at(i + 1) * density), (int) (at(i + 2) * density), (int) (at(i + 3) * density),
                            (int) (at(i + 4) * density)));
                    i += 5;
                    break;
                default:
                    host.act(words[i + 1], words[i + 2], at(i + 3));
                    if (engine == 0) return;
                    i += 4;
            }
        }
        endPlates();
    }

    private final Rect box = new Rect();
    private final Region touch = new Region();
    private final float[] now = new float[4], rest = new float[4];

    /** The island has plates 0 and 1 for itself and everything from 10 up for its blobs; the side bar has number 2. */
    private void beginPlates() {
        plates.begin(lowPlate, highPlate);
        if (!bar) plates.begin(10, Integer.MAX_VALUE);
    }

    private void endPlates() {
        plates.end(lowPlate, highPlate);
        if (!bar) plates.end(10, Integer.MAX_VALUE);
    }

    private Path readPath(int i, int end) {
        Path p = new Path();
        while (i < end) {
            switch (words[i++]) {
                case 0: p.moveTo(at(i), at(i + 1)); i += 2; break;
                case 1: p.lineTo(at(i), at(i + 1)); i += 2; break;
                case 2: p.quadTo(at(i), at(i + 1), at(i + 2), at(i + 3)); i += 4; break;
                case 3: p.cubicTo(at(i), at(i + 1), at(i + 2), at(i + 3), at(i + 4), at(i + 5)); i += 6; break;
                default: p.close();
            }
        }
        return p;
    }

    @Override
    protected void onDraw(Canvas c) {
        c.save();
        c.scale(density, density);
        c.translate(-originX, -originY);
        final int end = words[1];
        for (int i = words[0]; i < end; ) {
            switch (words[i]) {
                case 1:
                    c.save();
                    i += 1;
                    break;
                case 2:
                    c.restore();
                    i += 1;
                    break;
                case 3:
                    path.rewind();
                    rect.set(at(i + 1), at(i + 2), at(i + 3), at(i + 4));
                    path.addRoundRect(rect, at(i + 5), at(i + 5), Path.Direction.CW);
                    c.clipPath(path);
                    i += 6;
                    break;
                case 4:
                    c.translate(at(i + 1), at(i + 2));
                    c.scale(at(i + 3), at(i + 3), at(i + 4), at(i + 5));
                    i += 6;
                    break;
                case 5:
                    fill.setColor(words[i + 6]);
                    c.drawRoundRect(at(i + 1), at(i + 2), at(i + 3), at(i + 4), at(i + 5), at(i + 5), fill);
                    i += 7;
                    break;
                case 6:
                    image(c, i);
                    i += 9;
                    break;
                case 7: {
                    Path icon = icons.get(words[i + 1]);
                    if (icon != null) {
                        fill.setColor(words[i + 5]);
                        c.save();
                        c.translate(at(i + 2), at(i + 3));
                        c.scale(at(i + 4), at(i + 4));
                        c.drawPath(icon, fill);
                        c.restore();
                    }
                    i += 6;
                    break;
                }
                case 8:
                    text(c, i);
                    i += 9;
                    break;
                case 9:
                    block(c, i);
                    i += 8;
                    break;
                case 10:
                    stroke.setStrokeWidth(at(i + 7));
                    stroke.setColor(words[i + 8]);
                    c.drawArc(at(i + 1), at(i + 2), at(i + 3), at(i + 4), at(i + 5), at(i + 6), false, stroke);
                    i += 9;
                    break;
                case 11: {
                    float x = at(i + 1), y = at(i + 2), rx = at(i + 3), ry = at(i + 4);
                    rect.set(x - rx, y - ry, x + rx, y + ry);
                    soft.setAlpha(Math.round(at(i + 6) * 255));
                    c.drawBitmap(glow(words[i + 5]), null, rect, soft);
                    i += 7;
                    break;
                }
                case 12:
                    wave(c, i);
                    i += 9;
                    break;
                case 13:
                    plate(c, i);
                    i += 8;
                    break;
                default:
                    i = end;
            }
        }
        c.restore();
    }

    /**
     * Solid black out to the core, then a smooth fade. A picture made once and stretched, not a gradient: a gradient this
     * large took the Android emulator's graphics driver down with it.
     */
    private Bitmap glow(int coreBits) {
        Bitmap b = glows.get(coreBits);
        if (b == null) {
            float core = Float.intBitsToFloat(coreBits);
            int size = 192;
            int[] px = new int[size * size];
            for (int y = 0; y < size; y++) {
                for (int x = 0; x < size; x++) {
                    double far = Math.hypot(x + 0.5 - size / 2.0, y + 0.5 - size / 2.0) / (size / 2.0 - 1);
                    double t = Math.min(1, Math.max(0, (far - core) / (1 - core)));
                    px[y * size + x] = (int) Math.round(255 * (1 - t * t * (3 - 2 * t))) << 24;
                }
            }
            b = Bitmap.createBitmap(px, size, size, Bitmap.Config.ARGB_8888);
            if (glows.size() > 8) glows.clear();
            glows.put(coreBits, b);
        }
        return b;
    }

    private final Paint sheen = new Paint(Paint.ANTI_ALIAS_FLAG), edge = new Paint(Paint.ANTI_ALIAS_FLAG), grain = new Paint();
    private LinearGradient sheenLight, edgeLight;

    /** Acrylic: a tint, light falling on it from above, a fine grain so it doesn't look like plastic, and a bright edge. */
    private void plate(Canvas c, int i) {
        float l = at(i + 1), t = at(i + 2), r = at(i + 3), b = at(i + 4), round = at(i + 5), shine = at(i + 7);
        if (sheenLight == null) {
            // One unit tall, and stretched to each plate.
            sheenLight = new LinearGradient(0, 0, 0, 1, new int[]{0x1CFFFFFF, 0x06FFFFFF, 0x00FFFFFF}, new float[]{0, 0.45f, 1}, Shader.TileMode.CLAMP);
            edgeLight = new LinearGradient(0, 0, 0, 1, new int[]{0x66FFFFFF, 0x1EFFFFFF, 0x2EFFFFFF}, new float[]{0, 0.4f, 1}, Shader.TileMode.CLAMP);
            sheen.setShader(sheenLight);
            edge.setShader(edgeLight);
            edge.setStyle(Paint.Style.STROKE);
            edge.setStrokeWidth(0.8f);
            Random random = new Random(7);
            int[] px = new int[96 * 96];
            for (int k = 0; k < px.length; k++) px[k] = random.nextInt(14) << 24 | (random.nextBoolean() ? 0xFFFFFF : 0);
            BitmapShader dots = new BitmapShader(Bitmap.createBitmap(px, 96, 96, Bitmap.Config.ARGB_8888), Shader.TileMode.REPEAT, Shader.TileMode.REPEAT);
            Matrix small = new Matrix();
            small.setScale(1 / density, 1 / density);
            dots.setLocalMatrix(small);
            grain.setShader(dots);
        }
        fill.setColor(words[i + 6]);
        c.drawRoundRect(l, t, r, b, round, round, fill);
        int alpha = Math.round(shine * 255);
        matrix.setScale(1, Math.max(1, b - t));
        matrix.postTranslate(0, t);
        sheenLight.setLocalMatrix(matrix);
        edgeLight.setLocalMatrix(matrix);
        sheen.setAlpha(alpha);
        edge.setAlpha(alpha);
        grain.setAlpha(alpha);
        c.drawRoundRect(l, t, r, b, round, round, sheen);
        c.drawRoundRect(l, t, r, b, round, round, grain);
        c.drawRoundRect(l + 0.4f, t + 0.4f, r - 0.4f, b - 0.4f, round - 0.4f, round - 0.4f, edge);
    }

    /** A sine line, as short curves through points an eighth of a wave apart. */
    private void wave(Canvas c, int i) {
        float l = at(i + 1), r = at(i + 2), y = at(i + 3), height = at(i + 4), length = at(i + 5), phase = at(i + 6);
        stroke.setStrokeWidth(at(i + 7));
        stroke.setColor(words[i + 8]);
        if (height < 0.05f) {
            c.drawLine(l, y, r, y, stroke);
            return;
        }
        double turn = 2 * Math.PI / length, start = 2 * Math.PI * phase;
        float step = length / 8, lastX = l, lastY = y + height * (float) Math.sin(-start);
        path.rewind();
        path.moveTo(lastX, lastY);
        for (float x = l + step; x < r; x += step) {
            float nextY = y + height * (float) Math.sin((x - l) * turn - start);
            path.quadTo(lastX, lastY, (lastX + x) / 2, (lastY + nextY) / 2);
            lastX = x;
            lastY = nextY;
        }
        path.quadTo(lastX, lastY, r, y + height * (float) Math.sin((r - l) * turn - start));
        c.drawPath(path, stroke);
    }

    private void image(Canvas c, int i) {
        Picture p = pictures.get(words[i + 1]);
        if (p == null) return;
        float l = at(i + 2), t = at(i + 3), r = at(i + 4), b = at(i + 5);
        float scale = Math.max((r - l) / p.width, (b - t) / p.height);
        matrix.setScale(scale, scale);
        matrix.postTranslate((l + r - p.width * scale) / 2, (t + b - p.height * scale) / 2);
        p.shader.setLocalMatrix(matrix);
        p.paint.setAlpha(Math.round(at(i + 7) * 255));
        p.paint.setColorFilter(words[i + 8] != 0 ? GRAY : null);
        c.drawRoundRect(l, t, r, b, at(i + 6), at(i + 6), p.paint);
    }

    private void style(float size, int weight, int color) {
        int w = Math.min(9, Math.max(1, weight / 100));
        if (faces[w] == null) faces[w] = Typeface.create(Typeface.DEFAULT, w * 100, false);
        type.setTypeface(faces[w]);
        type.setTextSize(size);
        type.setColor(color);
    }

    private void text(Canvas c, int i) {
        Slot s = slots[words[i + 1]];
        float x = at(i + 2), y = at(i + 3), max = at(i + 4), size = at(i + 5);
        int weight = words[i + 6], align = words[i + 7];
        style(size, weight, words[i + 8]);
        if (s.cut == null || s.max != max || s.size != size || s.weight != weight) {
            s.cut = TextUtils.ellipsize(s.text, type, max, TextUtils.TruncateAt.END).toString();
            s.max = max;
            s.size = size;
            s.weight = weight;
        }
        type.setTextAlign(align == 0 ? Paint.Align.LEFT : align == 1 ? Paint.Align.CENTER : Paint.Align.RIGHT);
        type.getFontMetrics(metrics);
        c.drawText(s.cut, x, y - (metrics.ascent + metrics.descent) / 2, type);
    }

    private void block(Canvas c, int i) {
        Slot s = slots[words[i + 1]];
        float x = at(i + 2), y = at(i + 3), width = at(i + 4), size = at(i + 6);
        style(size, 400, words[i + 7]);
        type.setTextAlign(Paint.Align.LEFT);
        // Laid out in pixels: StaticLayout rounds line heights to whole units, which is too coarse in dp.
        type.setTextSize(size * density);
        int pixels = Math.max(1, (int) (width * density));
        if (s.block == null || s.block.getWidth() != pixels) {
            s.block = StaticLayout.Builder.obtain(s.text, 0, s.text.length(), new TextPaint(type), pixels)
                    .setMaxLines(words[i + 5])
                    .setEllipsize(TextUtils.TruncateAt.END)
                    .setIncludePad(false)
                    .build();
        }
        s.block.getPaint().setColor(words[i + 7]);
        c.save();
        c.translate(x, y);
        c.scale(1 / density, 1 / density);
        s.block.draw(c);
        c.restore();
    }

    // ---- touch ----

    @Override
    public boolean onTouchEvent(MotionEvent e) {
        if (engine == 0) return false;
        int action = e.getActionMasked();
        // Android's numbers for down, up, move, cancel and outside are the engine's too.
        if (action > MotionEvent.ACTION_OUTSIDE) return true;
        Native.touch(engine, now(), action, e.getX() / density + originX, e.getY() / density + originY);
        schedule();
        return true;
    }

    @Override
    public boolean dispatchKeyEvent(KeyEvent e) {
        if (e.getKeyCode() == KeyEvent.KEYCODE_BACK) {
            if (e.getAction() == KeyEvent.ACTION_UP) event(Native.CLOSE, "");
            return true;
        }
        return super.dispatchKeyEvent(e);
    }

    // ---- typing ----

    /** Which field the engine wants: a reply to a message, the open note, or a website's address. */
    private static final int REPLY = 0, PAGE = 1, SITE = 2, NONE = -1;

    private final EditText[] fields = new EditText[3];
    private int typing = NONE;
    private Notes.Page page;
    private int keyboard;

    private void placeField() {
        int want = (words[12] & 1) != 0 ? words[14] : NONE;
        if (typing != NONE && typing != want) hideField();
        if (want == NONE) return;
        if (fields[want] == null) fields[want] = makeField(want);
        EditText field = fields[want];
        LayoutParams p = (LayoutParams) field.getLayoutParams();
        int left = Math.round((at(8) - originX) * density), top = Math.round((at(9) - originY) * density);
        int width = Math.round((at(10) - at(8)) * density), height = Math.round((at(11) - at(9)) * density);
        if (p.leftMargin != left || p.topMargin != top || p.width != width || p.height != height) {
            p.leftMargin = left;
            p.topMargin = top;
            p.width = width;
            p.height = height;
            field.setLayoutParams(p);
        }
        if (typing == want && (want != PAGE || page == Notes.get(getContext()).current())) return;
        if (want == PAGE) {
            page = null; // Filling in the text isn't writing.
            Notes.Page now = Notes.get(getContext()).current();
            field.setText(now.text);
            page = now;
        } else {
            field.setText("");
        }
        field.setSelection(field.length());
        typing = want;
        field.setVisibility(VISIBLE);
        field.requestFocus();
        // The window only just became focusable; the keyboard needs a moment to accept it.
        postDelayed(() -> {
            if (typing != want) return;
            if (want == SITE) offerCopied(field);
            keyboard(5);
        }, 120);
    }

    /** Android ignores the request until the window really has the focus, which on a busy phone takes a while. */
    private void keyboard(int tries) {
        if (typing == NONE || keyboard == 1 || tries == 0) return;
        if (hasWindowFocus()) input().showSoftInput(fields[typing], 0);
        postDelayed(() -> keyboard(tries - 1), 250);
    }

    private void hideField() {
        EditText field = fields[typing];
        boolean wasPage = typing == PAGE;
        typing = NONE;
        page = null;
        input().hideSoftInputFromWindow(getWindowToken(), 0);
        field.setVisibility(GONE);
        field.setText("");
        if (wasPage) {
            Notes.get(getContext()).changed();
            Notes.get(getContext()).flush();
        }
    }

    /** A link that was just copied is most likely the one to save. */
    private void offerCopied(EditText field) {
        ClipboardManager clipboard = getContext().getSystemService(ClipboardManager.class);
        ClipDescription about = clipboard.getPrimaryClipDescription();
        if (field.length() > 0 || about == null || Build.VERSION.SDK_INT < 31) return;
        // Looks at what kind of text it is first, so nothing but links is ever read.
        if (about.getClassificationStatus() != ClipDescription.CLASSIFICATION_COMPLETE
                || about.getConfidenceScore(TextClassifier.TYPE_URL) < 0.7f) {
            return;
        }
        ClipData clip = clipboard.getPrimaryClip();
        CharSequence text = clip == null || clip.getItemCount() == 0 ? null : clip.getItemAt(0).getText();
        if (text == null || Site.address(text.toString()) == null) return;
        field.setText(text.toString().trim());
        field.selectAll();
    }

    private InputMethodManager input() {
        return getContext().getSystemService(InputMethodManager.class);
    }

    private EditText makeField(int which) {
        EditText e = new EditText(getContext());
        e.setBackground(null);
        e.setPadding(0, 0, 0, 0);
        e.setTextColor(0xFFFFFFFF);
        e.setHintTextColor(0x80FFFFFF);
        // Same size as the text the engine draws in this place.
        e.setTextSize(TypedValue.COMPLEX_UNIT_DIP, 15);
        if (which == PAGE) {
            e.setHint(R.string.write_here);
            e.setGravity(Gravity.TOP | Gravity.START);
            e.setIncludeFontPadding(false);
            e.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_MULTI_LINE | InputType.TYPE_TEXT_FLAG_CAP_SENTENCES
                    | InputType.TYPE_TEXT_FLAG_AUTO_CORRECT);
            e.setImeOptions(EditorInfo.IME_FLAG_NO_EXTRACT_UI);
            e.addTextChangedListener(new TextWatcher() {
                @Override
                public void beforeTextChanged(CharSequence s, int start, int count, int after) {}

                @Override
                public void onTextChanged(CharSequence s, int start, int before, int count) {}

                @Override
                public void afterTextChanged(Editable s) {
                    if (page != null) Notes.get(getContext()).write(page, s.toString());
                }
            });
        } else {
            boolean site = which == SITE;
            e.setHint(site ? R.string.site_address : R.string.reply_hint);
            e.setSingleLine(true);
            e.setInputType(InputType.TYPE_CLASS_TEXT | (site ? InputType.TYPE_TEXT_VARIATION_URI
                    : InputType.TYPE_TEXT_FLAG_CAP_SENTENCES | InputType.TYPE_TEXT_FLAG_AUTO_CORRECT));
            e.setImeOptions((site ? EditorInfo.IME_ACTION_DONE : EditorInfo.IME_ACTION_SEND) | EditorInfo.IME_FLAG_NO_EXTRACT_UI);
            e.setOnEditorActionListener((v, id, key) -> {
                if (site) {
                    event(Native.EDIT_DONE, "");
                } else {
                    host.act(Native.DO_NOTE_SEND, words[13], 0);
                    event(Native.CLOSE, "");
                }
                return true;
            });
        }
        e.setVisibility(GONE);
        addView(e, new LayoutParams(1, 1));
        return e;
    }

    String typed() {
        return typing == NONE ? "" : fields[typing].getText().toString();
    }

    @Override
    public WindowInsets onApplyWindowInsets(WindowInsets insets) {
        int now = insets.isVisible(WindowInsets.Type.ime()) ? 1 : 2;
        // Not up yet and put away are different things: only the second lets a touch outside close the island.
        if (now != keyboard && (now == 1 || keyboard == 1)) {
            keyboard = now;
            event(Native.STATE, "", Native.KEYBOARD, now);
        }
        return super.onApplyWindowInsets(insets);
    }
}
