package amigo.instrument;

import android.app.Activity;
import android.app.AlertDialog;
import android.graphics.*;
import android.util.Base64;
import android.view.ViewGroup;
import android.widget.*;
import org.json.*;

final class SongInfoDialog {
    private SongInfoDialog() {}
    static void show(Activity activity, String title, JSONObject info) {
        Languages lang = Languages.player(activity);
        int pad = Math.round(16 * activity.getResources().getDisplayMetrics().density);
        ScrollView scroll = new ScrollView(activity);
        LinearLayout body = new LinearLayout(activity);
        body.setOrientation(LinearLayout.VERTICAL);
        body.setPadding(pad,pad,pad,pad);
        scroll.addView(body);
        String cover = info.optString("cover_png");
        if (!cover.isEmpty() && cover.length() <= 2 * 1024 * 1024) {
            try {
                byte[] bytes = Base64.decode(cover, Base64.DEFAULT);
                BitmapFactory.Options opt = new BitmapFactory.Options();
                opt.inJustDecodeBounds = true;
                BitmapFactory.decodeByteArray(bytes, 0, bytes.length, opt);
                if (opt.outWidth > 0 && opt.outWidth <= 512 && opt.outHeight > 0 && opt.outHeight <= 512) {
                    ImageView image = new ImageView(activity);
                    image.setImageBitmap(BitmapFactory.decodeByteArray(bytes, 0, bytes.length));
                    image.setScaleType(ImageView.ScaleType.FIT_CENTER);
                    image.setContentDescription(lang.tr("앨범 표지"));
                    body.addView(image, ViewGroup.LayoutParams.MATCH_PARENT, pad * 8);
                }
            } catch (IllegalArgumentException ignored) { /* 다른 필드는 계속 표시한다. */ }
        }
        add(body, title, true);
        for (String[] row : new String[][]{{"작곡가","composer"},{"곡 설명","description"},{"가사","lyrics"}}) {
            String value = info.optString(row[1]);
            if (!value.trim().isEmpty()) { add(body,lang.tr(row[0]),true); add(body,value,false); }
        }
        JSONArray commands = info.optJSONArray("initial_controls");
        if (commands != null && commands.length() > 0) {
            Button toggle = new Button(activity);
            toggle.setText(lang.tr("시작 곡 제어") + " · " + commands.length());
            body.addView(toggle);
            TextView text = new TextView(activity);
            text.setTextIsSelectable(true);
            text.setVisibility(android.view.View.GONE);
            body.addView(text);
            toggle.setOnClickListener(v -> {
                if (text.getVisibility() == android.view.View.VISIBLE) { text.setVisibility(android.view.View.GONE); return; }
                if (text.length() == 0) {
                    StringBuilder code = new StringBuilder();
                    for (int i=0; i<commands.length(); i++) code.append(commands.opt(i)).append('\n');
                    text.setText(code);
                }
                text.setVisibility(android.view.View.VISIBLE);
            });
        }
        if (body.getChildCount() == 1) add(body, lang.tr("등록된 추가 곡 정보가 없습니다."), false);
        new AlertDialog.Builder(activity).setTitle(lang.tr("곡 정보")).setView(scroll).setPositiveButton(lang.tr("닫기"),null).show();
    }
    private static void add(LinearLayout body, String value, boolean heading) {
        TextView view = new TextView(body.getContext());
        view.setText(value);
        if (heading) { view.setTypeface(null,Typeface.BOLD); view.setPadding(0,8,0,2); }
        view.setTextIsSelectable(true);
        body.addView(view);
    }
}
