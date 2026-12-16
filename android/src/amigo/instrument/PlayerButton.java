package amigo.instrument;

import android.content.Context;
import android.content.res.ColorStateList;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.RippleDrawable;
import android.widget.ImageButton;

/** Transport glyphs in density-independent coordinates, shared visually with the desktop player. */
final class PlayerButton extends ImageButton {
    enum Icon { OPEN, ADD, REPEAT, SHUFFLE, PLAYLIST, CLOSE, WARNING, START, BACK, PLAY, PAUSE, FORWARD, END, OUTPUT }

    private static final int MINT = 0xff78dfc8, INK = 0xff142329, MUTED = 0xffb5c4d1;
    private final Paint pen = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Path shape = new Path();
    private final float density;
    private Icon icon;

    PlayerButton(Context context, Icon icon, String description, OnClickListener listener) {
        super(context, null, android.R.attr.borderlessButtonStyle);
        density = getResources().getDisplayMetrics().density;
        setPadding(0, 0, 0, 0);
        setBackground(null);
        GradientDrawable mask = new GradientDrawable();
        mask.setShape(GradientDrawable.OVAL);
        mask.setColor(0xffffffff);
        setForeground(new RippleDrawable(ColorStateList.valueOf(0x3478dfc8), null, mask));
        setFocusable(true);
        setOnClickListener(listener);
        setIcon(icon);
        setContentDescription(description);
        setTooltipText(description);
    }

    Icon icon() {
        return icon;
    }

    private void triangle(float x, float direction, float w, float h) {
        shape.moveTo(x, -h / 2);
        shape.lineTo(x + direction * w, 0);
        shape.lineTo(x, h / 2);
        shape.close();
    }
    private void bar(float x, float y, float w, float h, float radius) {
        shape.addRoundRect(x, y, x + w, y + h, radius, radius, Path.Direction.CW);
    }
    void setIcon(Icon next) {
        if (icon == next)
            return;
        icon = next;
        shape.rewind();
        switch (icon) {
            case PLAY:
                triangle(-4, 1, 11, 13);
                break;
            case PAUSE:
                bar(-4.8f, -6, 3.4f, 12, 1);
                bar(1.4f, -6, 3.4f, 12, 1);
                break;
            case END:
                triangle(-5.5f, 1, 8, 11);
                bar(4, -5.5f, 2, 11, 1);
                break;
            case START:
                bar(-6, -5.5f, 2, 11, 1);
                triangle(5.5f, -1, 8, 11);
                break;
            case BACK:
            case FORWARD:
                int d = icon == Icon.FORWARD ? 1 : -1;
                triangle(-6.5f * d, d, 6.6f, 10);
                triangle(.6f * d, d, 6.6f, 10);
                break;
            case PLAYLIST:
                for (int y : new int[] {-5, 0, 5}) {
                    shape.moveTo(-7, y);
                    shape.lineTo(-6, y);
                    shape.moveTo(-2, y);
                    shape.lineTo(7, y);
                }
                break;
            case CLOSE:
                shape.moveTo(-5, -5);
                shape.lineTo(5, 5);
                shape.moveTo(5, -5);
                shape.lineTo(-5, 5);
                break;
            case ADD:
                shape.moveTo(-5, 0);
                shape.lineTo(5, 0);
                shape.moveTo(0, -5);
                shape.lineTo(0, 5);
                break;
            case REPEAT:
                for (int direction : new int[] {1, -1}) {
                    shape.moveTo(-6 * direction, -.5f * direction);
                    shape.lineTo(-6 * direction, -2 * direction);
                    shape.lineTo(-4 * direction, -4 * direction);
                    shape.lineTo(5.5f * direction, -4 * direction);
                    shape.moveTo(2.5f * direction, -7 * direction);
                    shape.lineTo(5.8f * direction, -4 * direction);
                    shape.lineTo(2.5f * direction, -1 * direction);
                }
                break;
            case SHUFFLE:
                for (int direction : new int[] {1, -1}) {
                    shape.moveTo(-7, 4 * direction);
                    shape.lineTo(-4, 4 * direction);
                    shape.lineTo(3.5f, -4 * direction);
                    shape.lineTo(7, -4 * direction);
                    shape.moveTo(4, -7 * direction);
                    shape.lineTo(7, -4 * direction);
                    shape.lineTo(4, -1 * direction);
                }
                break;
            case OPEN:
                shape.moveTo(-7, -4.8f);
                shape.lineTo(-2, -4.8f);
                shape.lineTo(0, -2.5f);
                shape.lineTo(7, -2.5f);
                shape.lineTo(7, 5);
                shape.lineTo(-7, 5);
                shape.close();
                shape.moveTo(-6, 0);
                shape.lineTo(6, 0);
                break;
            case WARNING:
                shape.moveTo(0, -7);
                shape.lineTo(7, 5.5f);
                shape.lineTo(-7, 5.5f);
                shape.close();
                shape.moveTo(0, -2.5f);
                shape.lineTo(0, 1);
                shape.moveTo(0, 3);
                shape.lineTo(0, 3.1f);
                break;
            case OUTPUT:
                shape.moveTo(-7, -2);
                shape.lineTo(-4, -2);
                shape.lineTo(0, -5.5f);
                shape.lineTo(0, 5.5f);
                shape.lineTo(-4, 2);
                shape.lineTo(-7, 2);
                shape.close();
                shape.addArc(-5, -5, 6, 5, -48, 96);
                shape.addArc(-8, -8, 9, 8, -48, 96);
                break;
        }
        invalidate();
    }

    private boolean isToggle() { return icon == Icon.REPEAT || icon == Icon.SHUFFLE; }

    @Override
    public void onInitializeAccessibilityNodeInfo(android.view.accessibility.AccessibilityNodeInfo info) {
        super.onInitializeAccessibilityNodeInfo(info);
        if (isToggle()) {
            info.setCheckable(true);
            info.setChecked(isSelected());
        }
    }

    static GradientDrawable capsule(float density) {
        GradientDrawable shell = new GradientDrawable();
        shell.setColor(0xff1e252f);
        shell.setCornerRadius(24 * density);
        shell.setStroke(Math.max(1, Math.round(density)), 0xff3a4654);
        return shell;
    }

    @Override
    protected void drawableStateChanged() {
        super.drawableStateChanged();
        invalidate();
    }

    @Override
    protected void onDraw(Canvas c) {
        c.save();
        c.translate(getWidth() * .5f, getHeight() * .5f);
        c.scale(density, density);
        float radius = Math.min(19, Math.min(getWidth(), getHeight()) / (2 * density) - 2);
        boolean primary = icon == Icon.PLAY || icon == Icon.PAUSE;
        pen.setStyle(Paint.Style.FILL);
        if (primary) {
            pen.setColor(isEnabled() ? 0x3878dfc8 : 0xff34424a);
            c.drawCircle(0, 0, radius + 1.4f, pen);
            pen.setColor(!isEnabled() ? 0xff3e5057
                    : isPressed()     ? 0xff62bca8
                    : isHovered()     ? 0xff9cebd9
                                      : MINT);
            c.drawCircle(0, 0, radius, pen);
        } else if (isEnabled() && (isHovered() || isPressed())) {
            pen.setColor(isPressed() ? 0xff264c4a : 0xff354251);
            c.drawCircle(0, 0, radius, pen);
        }
        boolean checked = isToggle() && isSelected();
        if (checked) {
            pen.setColor(isPressed() ? 0xff354251 : 0xff264c4a);
            c.drawCircle(0, 0, radius, pen);
            pen.setColor(MINT);
            c.drawCircle(0, 9, 1.4f, pen);
        }
        if (isFocused()) {
            pen.setStyle(Paint.Style.STROKE);
            pen.setStrokeWidth(1.4f);
            pen.setColor(0xffe6eeef);
            c.drawCircle(0, 0, radius + 1, pen);
        }
        if (isPressed())
            c.scale(.91f, .91f);
        boolean outline = icon == Icon.PLAYLIST || icon == Icon.CLOSE || icon == Icon.ADD
                || isToggle() || icon == Icon.OPEN || icon == Icon.OUTPUT || icon == Icon.WARNING;
        pen.setStyle(outline ? Paint.Style.STROKE : Paint.Style.FILL);
        pen.setStrokeJoin(Paint.Join.ROUND);
        pen.setStrokeCap(Paint.Cap.ROUND);
        pen.setStrokeWidth(1.55f);
        pen.setColor(!isEnabled() ? 0xff75828a : primary ? INK : checked ? MINT : icon == Icon.WARNING ? 0xffffc184 : MUTED);
        c.drawPath(shape, pen);
        c.restore();
    }
}
