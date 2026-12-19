package amigo.instrument;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Context;
import android.os.LocaleList;
import java.io.*;
import java.util.Locale;
import org.json.*;

/** 웹 화면과 같은 파일을 읽는다. Activity와 재생 서비스는 선택만 공유하고 화면 참조는 보관하지 않는다. */
final class Languages {
    private static JSONObject packs;
    private static Languages player;
    private final JSONArray languages;
    private final JSONObject strings;
    private int system;
    private int manual;

    static synchronized Languages player(Context context) {
        if (player == null) player = new Languages(context,
            context.getSharedPreferences("player-ui", 0).getString("language", "auto"));
        return player;
    }

    private static synchronized JSONObject read(Context context) throws IOException, JSONException {
        if (packs == null) {
            try (BufferedReader reader = new BufferedReader(new InputStreamReader(
                    context.getAssets().open("languages.js"), "UTF-8"))) {
                StringBuilder data = new StringBuilder();
                String line;
                while ((line = reader.readLine()) != null) data.append(line);
                packs = new JSONObject(data.substring(data.indexOf("{"), data.lastIndexOf("}") + 1));
            }
        }
        return packs;
    }

    Languages(Context context, String tag) {
        try {
            JSONObject data = read(context);
            languages = data.getJSONArray("languages");
            strings = data.getJSONObject("strings");
        } catch (IOException | JSONException e) {
            throw new IllegalStateException("Invalid language packs", e);
        }
        updateSystem(context.getResources().getConfiguration().getLocales());
        manual = resolve(tag);
    }

    // 재생 서비스가 살아 있으면 화면을 다시 생성해도 선택한 언어 객체가 유지된다.
    void updateSystem(LocaleList locales) {
        int match = -1;
        for (int i = 0; i < locales.size() && match < 0; i++)
            match = resolve(locales.get(i).toLanguageTag());
        system = match < 0 ? 1 : match;
    }

    private int resolve(String tag) {
        if (tag == null) return -1;
        String s = tag.replace('_','-').toLowerCase(Locale.ROOT);
        String base = s.split("-", 2)[0];
        if (s.startsWith("zh-yue")) base = "yue";
        else if (s.startsWith("zh-min-nan") || s.startsWith("zh-nan")) base = "nan";
        else if ("zh".equals(base)) base = !s.contains("-hans") && s.matches(".*-(tw|hk|mo|hant)(-.*)?")
                ? "zh-Hant" : "zh-Hans";
        if ("iw".equals(base)) base = "he";
        if ("in".equals(base)) base = "id";
        for (int i = 0; i < languages.length(); i++)
            if (languages.optJSONArray(i).optString(0).equals(base)) return i;
        return -1;
    }

    String code() { return languages.optJSONArray(manual < 0 ? system : manual).optString(0); }

    String tr(String key) {
        int index = manual < 0 ? system : manual;
        JSONArray row = strings.optJSONArray(key);
        if (index == 0 || row == null) return key;
        return row.optString(row.isNull(index - 1) ? 0 : index - 1);
    }

    void choose(Activity activity, Runnable refresh) {
        String[] options = new String[languages.length() + 1];
        options[0] = tr("시스템 설정") + " · " + languages.optJSONArray(system).optString(1);
        for (int i = 0; i < languages.length(); i++) options[i + 1] = languages.optJSONArray(i).optString(1);
        new AlertDialog.Builder(activity).setTitle(tr("언어"))
            .setSingleChoiceItems(options, manual + 1, (dialog, which) -> {
                manual = which - 1;
                activity.getSharedPreferences("player-ui", 0).edit()
                    .putString("language", manual < 0 ? "auto" : code()).apply();
                dialog.dismiss();
                refresh.run();
            }).show();
    }
}
