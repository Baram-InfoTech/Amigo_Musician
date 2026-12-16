package amigo.instrument;

import android.content.SharedPreferences;
import android.net.Uri;
import amigo.instrument.PlayerQueue.Entry;
import java.util.ArrayList;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** 앱 내부 재생 상태. AML 재생 목록 파일과는 독립적으로 저장한다. */
final class PlayerSession {
    private static final String KEY = "last_session";

    static final class Cursor {
        final double position;
        final boolean playing;

        Cursor(double position, boolean playing) {
            this.position = Double.isFinite(position) ? Math.max(0, position) : 0;
            this.playing = playing;
        }
    }

    final ArrayList<Entry> entries = new ArrayList<>();
    final ArrayList<Entry> played = new ArrayList<>();
    final int current, volume;
    final Cursor cursor;
    final boolean repeat, repeatAll, shuffle, listOpen;

    private PlayerSession(JSONObject data) throws JSONException {
        JSONArray files = data.getJSONArray("entries");
        for (int i = 0; i < files.length(); i++) {
            JSONObject row = files.getJSONObject(i);
            Entry entry = new Entry(Uri.parse(row.getString("uri")), row.getString("name"), row.optLong("size", -1));
            entries.add(entry);
            if (row.optBoolean("played")) played.add(entry);
        }
        current = data.optInt("current", -1);
        volume = Math.max(0, Math.min(200, data.optInt("volume", 100)));
        cursor = new Cursor(data.optDouble("position", 0), data.optBoolean("playing"));
        repeat = data.optBoolean("repeat");
        repeatAll = data.optBoolean("repeat_all") && !repeat;
        shuffle = data.optBoolean("shuffle");
        listOpen = data.optBoolean("list_open");
    }

    static PlayerSession read(SharedPreferences store) {
        String saved = store.getString(KEY, null);
        if (saved == null) return null;
        try {
            return new PlayerSession(new JSONObject(saved));
        } catch (JSONException invalid) {
            return null;
        }
    }

    static void save(SharedPreferences store, PlayerQueue queue, Cursor cursor,
                     int volume, boolean repeat, boolean listOpen) {
        try {
            JSONArray files = new JSONArray();
            for (Entry e : queue.entries) {
                files.put(new JSONObject().put("uri", e.uri.toString()).put("name", e.name)
                        .put("size", e.bytes).put("played", queue.played.contains(e)));
            }
            JSONObject data = new JSONObject().put("entries", files)
                    .put("current", queue.entries.indexOf(queue.current))
                    .put("position", cursor.position).put("playing", cursor.playing)
                    .put("volume", volume).put("repeat", repeat).put("repeat_all", queue.repeatAll)
                    .put("shuffle", queue.shuffle).put("list_open", listOpen);
            String value = data.toString();
            if (!value.equals(store.getString(KEY, null))) store.edit().putString(KEY, value).apply();
        } catch (JSONException invalid) {
            android.util.Log.w("AmigoPlayer", "재생 상태를 저장하지 못했습니다.", invalid);
        }
    }
}
