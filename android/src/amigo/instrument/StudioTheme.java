package amigo.instrument;

import android.app.Activity;
import android.content.Context;
import android.content.res.Configuration;
import android.view.View;
import android.view.WindowInsetsController;

/** ui_theme.rs와 같은 색을 쓴다. 재생 중 테마 전환은 Activity와 출력 스트림을 재생성하지 않는다. */
final class StudioTheme {
    static final int AMBER = 0xffffb451, PLUM = 0xff2c1d31;
    static final StudioTheme DARK = new StudioTheme(true), LIGHT = new StudioTheme(false);
    final boolean dark;
    final int background, surface, canvas, line, control, selected, text, muted, accent;

    private StudioTheme(boolean dark) {
        this.dark = dark;
        background = dark ? 0xff21182c : 0xffd8cebf;
        surface = dark ? 0xff291e34 : 0xffe5ddcf;
        canvas = dark ? 0xff191220 : 0xffe8e1d5;
        line = dark ? 0xff4c3a59 : 0xffbcb1a3;
        control = dark ? 0xff3b2d48 : 0xffcec1ae;
        selected = dark ? 0xff553635 : 0xfff7ce99;
        text = dark ? 0xfff6edf9 : 0xff302534;
        muted = dark ? 0xffc3b5cf : 0xff60535c;
        accent = dark ? AMBER : 0xff854205;
    }

    static boolean systemDark(Context context) {
        return (context.getResources().getConfiguration().uiMode & Configuration.UI_MODE_NIGHT_MASK)
                == Configuration.UI_MODE_NIGHT_YES;
    }

    static StudioTheme player(Context context) {
        String mode = context.getSharedPreferences("player-ui", 0).getString("theme", "system");
        if ("dark".equals(mode)) return DARK;
        if ("light".equals(mode)) return LIGHT;
        return systemDark(context) ? DARK : LIGHT;
    }

    static void insetContent(Activity activity, View root) {
        // Android 15 이상에서는 상태 표시줄과 내비게이션 바 뒤에 버튼이 가려지지 않게 한다.
        if (android.os.Build.VERSION.SDK_INT >= 35 && activity.getApplicationInfo().targetSdkVersion >= 35) {
            root.setOnApplyWindowInsetsListener((v, insets) -> {
                android.graphics.Insets bars = insets.getInsets(android.view.WindowInsets.Type.systemBars()
                        | android.view.WindowInsets.Type.displayCutout());
                v.setPadding(bars.left, bars.top, bars.right, bars.bottom);
                return insets;
            });
        }
    }

    @SuppressWarnings("deprecation") // Android 15부터 시스템 바 뒤까지 배경이 확장된다.
    private void setLegacyBarColors(android.view.Window w) {
        w.setStatusBarColor(background);
        w.setNavigationBarColor(background);
    }

    @SuppressWarnings("deprecation") // API 26~29
    private void setLegacyBarIcons(View decor) {
        int light = View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR | View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR;
        int flags = decor.getSystemUiVisibility();
        decor.setSystemUiVisibility(dark ? flags & ~light : flags | light);
    }

    void applyWindow(Activity activity) {
        android.view.Window w = activity.getWindow();
        if (android.os.Build.VERSION.SDK_INT < 35) setLegacyBarColors(w);
        View decor = w.getDecorView();
        if (android.os.Build.VERSION.SDK_INT >= 30) {
            WindowInsetsController bars = w.getInsetsController();
            int mask = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS
                     | WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS;
            if (bars != null) bars.setSystemBarsAppearance(dark ? 0 : mask, mask);
        } else {
            setLegacyBarIcons(decor);
        }
        w.setBackgroundDrawable(new android.graphics.drawable.ColorDrawable(background));
        activity.setTheme(dark ? android.R.style.Theme_Material_NoActionBar
                               : android.R.style.Theme_Material_Light_NoActionBar);
    }
}
