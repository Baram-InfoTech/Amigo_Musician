package amigo.instrument;

import android.content.res.ColorStateList;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.InsetDrawable;
import android.graphics.drawable.RippleDrawable;
import android.view.accessibility.AccessibilityNodeInfo;
import android.widget.ImageButton;

/** Transport glyphs in density-independent coordinates, shared visually with the desktop player. */
final class PlayerButton extends ImageButton {
    enum Icon { LIGHT, DARK, MORE, OPEN, ADD, REPEAT, SHUFFLE, PLAYLIST, CLOSE, WARNING, START, BACK, PLAY, PAUSE, FORWARD, END, OUTPUT }

    private final PlayerActivity owner;
    private final Paint pen = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Path shape = new Path();
    private final float density;
    private Icon icon;
    private final String label;

    PlayerButton(PlayerActivity context, Icon icon, String description, OnClickListener listener) {
        super(context, null, android.R.attr.borderlessButtonStyle);
        owner = context;
        density = getResources().getDisplayMetrics().density;
        setPadding(0, 0, 0, 0);
        setBackground(null);
        setFocusable(true);
        setOnClickListener(listener);
        setIcon(icon);
        label = description;
        refreshLanguage();
    }

    void refreshLanguage() {
        String description = Languages.player(getContext()).tr(label);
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
            case MORE:
                for (int i = -1; i <= 1; i++) shape.addCircle(6*i, 0, 1.5f, Path.Direction.CW);
                break;
            case LIGHT:
                shape.addCircle(0, 0, 4, Path.Direction.CW);
                for (int i = 0; i < 8; i++) {
                    float x = (float)Math.cos(i * Math.PI / 4), y = (float)Math.sin(i * Math.PI / 4);
                    shape.moveTo(6*x, 6*y);
                    shape.lineTo(8*x, 8*y);
                }
                break;
            case DARK:
                shape.moveTo(-1, -8);
                shape.cubicTo(-12, -5, -8, 10, 3, 7);
                shape.lineTo(7, 4);
                shape.cubicTo(0, 5, -4, 0, -1, -8);
                break;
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
    private boolean isPrimary() { return icon == Icon.PLAY || icon == Icon.PAUSE; }
    private boolean isNavigation() {
        return icon == Icon.START || icon == Icon.BACK || icon == Icon.END || icon == Icon.FORWARD;
    }

    // 같은 터치 영역 안에서 원형 버튼과 터치 피드백의 중심을 일치시킨다.
    private float radius() {
        float half = Math.min(getWidth(), getHeight()) / (2 * density);
        return isPrimary() ? half - 4 : Math.min(half - 3, getHeight() / (2 * density) - 10);
    }

    @Override protected void onSizeChanged(int w, int h, int oldW, int oldH) {
        super.onSizeChanged(w, h, oldW, oldH);
        GradientDrawable mask = new GradientDrawable();
        mask.setColor(0xffffffff);
        boolean round = isPrimary() || isNavigation();
        mask.setCornerRadius((round ? 32 : 7) * density);
        int x = round ? Math.round(w / 2f - radius() * density) : 0;
        int y = round ? Math.round(h / 2f - radius() * density) : 0;
        setForeground(new RippleDrawable(ColorStateList.valueOf(0x34ffb451), null,
                new InsetDrawable(mask, x, y, x, y)));
    }

    @Override
    public void onInitializeAccessibilityNodeInfo(android.view.accessibility.AccessibilityNodeInfo info) {
        super.onInitializeAccessibilityNodeInfo(info);
        if (isToggle()) {
            info.setCheckable(true);
            if (android.os.Build.VERSION.SDK_INT >= 36) {
                info.setChecked(isSelected() ? AccessibilityNodeInfo.CHECKED_STATE_TRUE
                                             : AccessibilityNodeInfo.CHECKED_STATE_FALSE);
            } else {
                setLegacyChecked(info);
            }
        }
    }

    @SuppressWarnings("deprecation") // API 35 이하의 접근성 상태는 boolean이다.
    private void setLegacyChecked(AccessibilityNodeInfo info) {
        info.setChecked(isSelected());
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
        StudioTheme tone = owner.tone;
        float x = getWidth() / (2 * density) - 3, y = getHeight() / (2 * density) - 4;
        boolean primary = isPrimary();
        boolean checked = isToggle() && isSelected();
        boolean navigation = isNavigation();
        pen.setStyle(Paint.Style.FILL);
        if (primary) {
            float r = radius() - (isPressed() ? 1 : 0);
            pen.setColor(isEnabled() ? 0x38ffb451 : tone.line);
            c.drawCircle(0, 0, r + 3, pen);
            pen.setColor(isEnabled() ? StudioTheme.AMBER : tone.control);
            c.drawCircle(0, 0, r, pen);
        } else if (navigation) {
            if (isHovered() || isPressed()) {
                pen.setColor(tone.line);
                c.drawCircle(0, 0, radius(), pen);
            }
        } else if (checked || isHovered() || isPressed()) {
            pen.setColor(!isEnabled() ? tone.control : checked ? StudioTheme.AMBER
                    : isPressed() ? tone.selected : tone.control);
            c.drawRoundRect(-x, -y, x, y, 7, 7, pen);
        }
        if (isFocused()) {
            pen.setStyle(Paint.Style.STROKE);
            pen.setStrokeWidth(1.4f);
            pen.setColor(primary ? tone.text : tone.accent);
            if (primary || navigation) c.drawCircle(0, 0, radius() + (primary ? 2 : 0), pen);
            else c.drawRoundRect(-x, -y, x, y, 7, 7, pen);
        }
        float scale = primary ? radius() / 16f : Math.min(1.4f, Math.min(x,y)/13f);
        if (isPressed()) scale *= .91f;
        c.scale(scale, scale);
        boolean outline = icon == Icon.LIGHT || icon == Icon.DARK || icon == Icon.PLAYLIST
                || icon == Icon.CLOSE || icon == Icon.ADD || isToggle() || icon == Icon.OPEN
                || icon == Icon.OUTPUT || icon == Icon.WARNING;
        pen.setStyle(outline ? Paint.Style.STROKE : Paint.Style.FILL);
        pen.setStrokeJoin(Paint.Join.ROUND);
        pen.setStrokeCap(Paint.Cap.ROUND);
        pen.setStrokeWidth(1.55f);
        pen.setColor(!isEnabled() ? tone.muted : primary || checked ? StudioTheme.PLUM :
                icon == Icon.WARNING ? tone.accent :
                icon == Icon.START || icon == Icon.END ? tone.muted : tone.text);
        c.drawPath(shape, pen);
        c.restore();
    }
}
