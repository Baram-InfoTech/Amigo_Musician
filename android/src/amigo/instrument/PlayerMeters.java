package amigo.instrument;

import android.content.Context;
import android.content.res.Configuration;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.LinearGradient;
import android.graphics.Matrix;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.RectF;
import android.graphics.Shader;
import android.view.MotionEvent;
import android.view.View;

/** Draw a snapshot from the audio worker. All coordinates in the lane data are relative to the playhead. */
final class PlayerMeters extends View {
    private static final int WAVE = 256, BANDS = 36, SPECTRUM = 4 + WAVE, PEAKS = SPECTRUM + BANDS,
                             LANES = PEAKS + BANDS;
    private static final float MIN_METER_DP = 52, ROW_DP = 18;
    private final Path trace = new Path(), area = new Path();
    private final LinearGradient[] bandFill = new LinearGradient[BANDS];
    private final int[] inks = new int[BANDS];
    private final Matrix shaderMatrix = new Matrix();
    private final RectF plot = new RectF();
    private final float[] grid = new float[10 * 4];
    private LinearGradient waveFill;
    private StudioTheme tone;
    private final Path cursor = new Path();
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final RectF wave = new RectF(), spectrum = new RectF(), lanes = new RectF();
    private float[] frame;
    private boolean playing;
    String[] names = new String[0];
    PlayerMeters(Context context) {
        super(context);
        refreshLanguage();
        setTone(StudioTheme.player(context));
    }
    void setTone(StudioTheme theme) {
        tone = theme;
        int ink = tone.accent & 0xffffff;
        waveFill = new LinearGradient(0,0,0,1,new int[]{0x66000000 | ink, 0x08000000 | ink, 0x66000000 | ink},
                null, Shader.TileMode.CLAMP);
        for (int i = 0; i < BANDS; i++) {
            float t = i / (float) (BANDS - 1);
            int rgb = tone.dark ? Color.rgb(255, Math.round(144 + 46*t), 81)
                                : Color.rgb(221, Math.round(100 + 36*t), 12);
            inks[i] = rgb;
            bandFill[i] =
                new LinearGradient(0, 0, 0, 1, rgb, tone.dark ? 0xffef5065 : 0xffc33543, Shader.TileMode.CLAMP);
        }
        invalidate();
    }
    void refreshLanguage() {
        Languages lang = Languages.player(getContext());
        setContentDescription(lang.tr("출력 파형") + ", " + lang.tr("주파수 스펙트럼") + ", " + lang.tr("채널 노트"));
        setTooltipText(null);
    }
    void update(float[] next, boolean active) {
        frame = next;
        playing = active;
        invalidate();
    }
    @Override
    protected void onDraw(Canvas c) {
        float density = getResources().getDisplayMetrics().density;
        float w = getWidth(), h = getHeight(), gap = 6 * density;
        boolean portrait =
            getResources().getConfiguration().orientation == Configuration.ORIENTATION_PORTRAIT;
        int channels = frame == null ? 0 : (int) frame[3];
        int meterRows = portrait ? 2 : 1;
        float space = Math.max(0, h - gap * ((meterRows - 1) + (channels > 0 ? 1 : 0)));
        float laneHeight = Math.min(channels * ROW_DP * density,
            Math.max(Math.min(1, space), space - meterRows * MIN_METER_DP * density));
        float meterH = (space - laneHeight) / meterRows;
        wave.set(0, 0, portrait ? w : (w - gap) / 2, meterH);
        if (portrait)
            spectrum.set(0, meterH + gap, w, 2 * meterH + gap);
        else
            spectrum.set(wave.right + gap, 0, w, meterH);
        lanes.set(0, h - laneHeight, w, h);
        drawMeterPanel(c, wave, density);
        drawWave(c, density);
        drawMeterPanel(c, spectrum, density);
        drawSpectrum(c, density);
        if (channels > 0) {
            paint.setColor(tone.canvas);
            c.drawRoundRect(lanes, 6 * density, 6 * density, paint);
            int offset = LANES;
            float row = lanes.height() / Math.max(1, channels), half = Math.min(5 * density, row) * .5f;
            c.save();
            c.clipRect(lanes);
            for (int i = 0; i < channels; i++) {
                int rgb = (int) frame[offset++], count = (int) frame[offset++];
                if (!tone.dark) {
                    int r = (rgb >> 16) & 255, g = (rgb >> 8) & 255, b = rgb & 255;
                    rgb = Color.rgb((2*r+44)/3, (2*g+29)/3, (2*b+49)/3) & 0xffffff;
                }
                float y = lanes.top + row * (i + .5f);
                paint.setColor(0x60000000 | rgb);
                paint.setStrokeWidth(1);
                c.drawLine(0, y, w, y, paint);
                for (int j = 0; j < count; j++) {
                    float left = frame[offset++], right = frame[offset++];
                    boolean hit = playing && left <= .5f && .5f < right;
                    float a = Math.max(-3, left * w), b = Math.min(w + 3, Math.max(right * w, left * w + 3));
                    if (hit) {
                        paint.setColor(0x60000000 | rgb);
                        c.drawRect(a - 2, y - half - 2, b + 2, y + half + 2, paint);
                    }
                    paint.setColor(hit ? tone.text : 0xff000000 | rgb);
                    c.drawRect(a, y - half, b, y + half, paint);
                }
            }
            c.restore();
        }
        paint.setStrokeWidth(1);
        if (channels == 0) return;
        paint.setColor(tone.text);
        cursor.rewind();
        cursor.moveTo(w/2 - 5*density, lanes.top);
        cursor.lineTo(w/2 + 5*density, lanes.top);
        cursor.lineTo(w/2, lanes.top + 6*density);
        cursor.close();
        c.drawPath(cursor, paint);
        c.drawLine(w / 2, lanes.top, w / 2, lanes.bottom, paint);
    }
    // Each panel shares the same plotting inset and subdued amplitude/time grid.
    private void drawMeterPanel(Canvas c, RectF box, float density) {
        paint.setColor(tone.canvas);
        c.drawRoundRect(box, 6 * density, 6 * density, paint);
        plot.set(box);
        plot.inset(Math.min(6 * density, box.width() * .1f), Math.min(6 * density, box.height() * .1f));
        paint.setColor(tone.line);
        paint.setStrokeWidth(1);
        // 파형과 스펙트럼 각각의 격자를 하나의 Canvas 명령으로 전송한다.
        int index = 0;
        for (int i = 1; i < 4; i++) {
            float y = plot.top + plot.height() * i / 4;
            grid[index++] = plot.left;
            grid[index++] = y;
            grid[index++] = plot.right;
            grid[index++] = y;
        }
        for (int i = 1; i < 8; i++) {
            float x = plot.left + plot.width() * i / 8;
            grid[index++] = x;
            grid[index++] = plot.top;
            grid[index++] = x;
            grid[index++] = plot.bottom;
        }
        c.drawLines(grid, paint);
    }
    private void drawWave(Canvas c, float density) {
        float cy = plot.centerY();
        paint.setColor(tone.line);
        c.drawLine(plot.left, cy, plot.right, cy, paint);
        if (frame == null || plot.isEmpty())
            return;
        trace.rewind();
        area.rewind();
        area.moveTo(plot.left, cy);
        for (int i = 0; i < WAVE; i++) {
            float x = plot.left + plot.width() * i / (WAVE - 1), y = cy - frame[4 + i] * plot.height() * .48f;
            if (i == 0)
                trace.moveTo(x, y);
            else
                trace.lineTo(x, y);
            area.lineTo(x, y);
        }
        area.lineTo(plot.right, cy);
        area.close();
        setGradient(waveFill, plot.top, plot.height());
        c.drawPath(area, paint);
        paint.setShader(null);
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeJoin(Paint.Join.ROUND);
        paint.setStrokeWidth(4 * density);
        paint.setColor(0x2a000000 | (tone.accent & 0xffffff));
        c.drawPath(trace, paint);
        paint.setStrokeWidth(1.35f * density);
        paint.setColor(tone.accent);
        c.drawPath(trace, paint);
        paint.setStyle(Paint.Style.FILL);
    }
    private void setGradient(LinearGradient gradient, float top, float height) {
        shaderMatrix.setScale(1, Math.max(1, height));
        shaderMatrix.postTranslate(0, top);
        gradient.setLocalMatrix(shaderMatrix);
        paint.setColor(Color.WHITE);
        paint.setShader(gradient);
    }
    private void drawSpectrum(Canvas c, float density) {
        if (frame == null || plot.isEmpty())
            return;
        float step = plot.width() / BANDS;
        for (int i = 0; i < BANDS; i++) {
            float x = plot.left + (i + .1f) * step, right = x + .8f * step;
            float height = frame[SPECTRUM + i] * plot.height(), y = plot.bottom - height;
            if (height > 0) {
                setGradient(bandFill[i], y, height);
                c.drawRect(x, y, right, plot.bottom, paint);
                paint.setShader(null);
            }
            if (frame[PEAKS + i] > .015f) {
                paint.setColor(inks[i]);
                paint.setStrokeWidth(1.35f * density);
                float cap = plot.bottom - frame[PEAKS + i] * plot.height();
                c.drawLine(x, cap, right, cap, paint);
            }
        }
    }
    @Override
    public boolean onHoverEvent(MotionEvent event) {
        float y = event.getY();
        Languages lang = Languages.player(getContext());
        String tip = lang.tr(y <= wave.bottom && event.getX() <= wave.right
                ? "출력 파형 · 현재 오디오 신호"
                : "주파수 스펙트럼 · 왼쪽 저음 / 오른쪽 고음 · 상단선은 최근 피크");
        if (y >= lanes.top) {
            int i = (int) ((y - lanes.top) * names.length / Math.max(1, lanes.height()));
            tip = i >= 0 && i < names.length ? names[i] : lang.tr("채널 노트");
        }
        if (!tip.contentEquals(getTooltipText() == null ? "" : getTooltipText()))
            setTooltipText(tip);
        return super.onHoverEvent(event);
    }
}
