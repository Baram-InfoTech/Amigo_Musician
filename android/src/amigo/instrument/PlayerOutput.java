package amigo.instrument;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.SharedPreferences;
import android.media.*;
import android.os.Build;
import android.widget.*;
import android.view.View;
import java.nio.ByteBuffer;
import java.util.List;
import java.util.TreeSet;
import java.util.function.Consumer;
import static android.media.AudioFormat.*;

/** 재생 스레드와 선행 로더가 채널·주파수·형식을 한 번에 읽도록 불변으로 보관한다. */
final class PlayerOutput {
    private static final int[] MASKS = {CHANNEL_OUT_MONO, CHANNEL_OUT_STEREO,
            CHANNEL_OUT_QUAD, CHANNEL_OUT_5POINT1, CHANNEL_OUT_7POINT1_SURROUND};
    private static final String[] NAMES = {"모노", "스테레오", "Quad", "5.1", "7.1"};
    private static final int[] FORMATS = {ENCODING_PCM_16BIT, ENCODING_PCM_FLOAT,
            ENCODING_PCM_8BIT, ENCODING_PCM_24BIT_PACKED, ENCODING_PCM_32BIT};
    private static final String[] PRECISIONS = {"16비트 정수", "32비트 실수", "8비트 정수", "24비트 정수", "32비트 정수"};
    private static final int[] BYTES = {2, 4, 1, 3, 4};
    private static final AudioAttributes MEDIA = new AudioAttributes.Builder()
            .setUsage(AudioAttributes.USAGE_MEDIA).setContentType(AudioAttributes.CONTENT_TYPE_MUSIC).build();
    static final PlayerOutput DEFAULT = new PlayerOutput(1, 48000, 1);
    final int layout, rate, precision, channels;

    private PlayerOutput(int layout, int rate, int precision) {
        this.layout = layout;
        this.rate = rate;
        this.precision = precision;
        channels = Integer.bitCount(MASKS[layout]);
    }

    static PlayerOutput read(SharedPreferences prefs) {
        int l = prefs.getInt("layout", 1), r = prefs.getInt("rate", 48000), p = prefs.getInt("precision", 1);
        if (l < 0 || l >= MASKS.length || r < 8000 || r > 384000 || p < 0 || p >= FORMATS.length)
            return DEFAULT;
        return new PlayerOutput(l, r, p);
    }

    void save(SharedPreferences prefs) {
        prefs.edit().putInt("layout", layout).putInt("rate", rate).putInt("precision", precision).apply();
    }

    String label() {
        return NAMES[layout] + " · " + rate + " Hz · " + PRECISIONS[precision];
    }

    private int minimum() {
        if (Build.VERSION.SDK_INT < 31 && precision >= 3) return -1;
        try { return AudioTrack.getMinBufferSize(rate, MASKS[layout], FORMATS[precision]); }
        catch (IllegalArgumentException e) { return -1; }
    }

    AudioTrack open() {
        int size = minimum();
        if (size <= 0) throw new IllegalArgumentException("이 장치에서 사용할 수 없는 출력 조합입니다.");
        int frame = channels * BYTES[precision];
        return new AudioTrack.Builder().setAudioAttributes(MEDIA)
                .setAudioFormat(new AudioFormat.Builder().setSampleRate(rate)
                        .setChannelMask(MASKS[layout]).setEncoding(FORMATS[precision]).build())
                .setBufferSizeInBytes(Math.max(PlaybackBuffer.CAPACITY, (size + frame - 1) / frame) * frame)
                .build();
    }

    int write(AudioTrack output, ByteBuffer scratch, float[] pcm, int offset, int count, int mode) {
        if (FORMATS[precision] == ENCODING_PCM_FLOAT)
            return output.write(pcm, offset, count, mode);
        int bytes = BYTES[precision];
        PlaybackBuffer.encode(scratch, pcm, offset, count, bytes);
        int n = output.write(scratch, count * bytes, mode);
        return n < 0 ? n : n / bytes;
    }

    // 빈 목록은 안드로이드가 해당 항목에 별도 제한을 알리지 않은 경우다.
    private static boolean missing(int[] values, int value) {
        if (values.length == 0) return false;
        for (int v : values) if (v == value) return false;
        return true;
    }

    private static Spinner choice(Activity activity, LinearLayout form, String title, String[] values, int selected) {
        TextView label = new TextView(activity);
        label.setText(title);
        form.addView(label);
        Spinner spinner = new Spinner(activity);
        ArrayAdapter<String> items = new ArrayAdapter<>(activity, android.R.layout.simple_spinner_item, values);
        items.setDropDownViewResource(android.R.layout.simple_spinner_dropdown_item);
        spinner.setAdapter(items);
        spinner.setSelection(selected);
        form.addView(spinner, -1, -2);
        return spinner;
    }

    void show(Activity activity, AudioDeviceInfo routed, Consumer<PlayerOutput> apply) {
        if (routed == null && Build.VERSION.SDK_INT >= 33) {
            List<AudioDeviceInfo> outputs = activity.getSystemService(AudioManager.class).getAudioDevicesForAttributes(MEDIA);
            if (!outputs.isEmpty()) routed = outputs.get(0);
        }
        int[] counts = routed == null ? new int[0] : routed.getChannelCounts();
        int[] encodings = routed == null ? new int[0] : routed.getEncodings();
        int[] supported = routed == null ? new int[0] : routed.getSampleRates();
        TreeSet<Integer> rates = new TreeSet<>();
        for (int r : new int[]{8000,11025,12000,16000,22050,24000,32000,44100,48000,64000,88200,96000,176400,192000,352800,384000,rate})
            rates.add(r);
        for (int r : supported) if (r >= 8000 && r <= 384000) rates.add(r);
        Integer[] hz = rates.toArray(new Integer[0]);
        String[] names = NAMES.clone(), formats = PRECISIONS.clone(), labels = new String[hz.length];
        int current = 0;
        for (int i = 0; i < hz.length; i++) {
            if (hz[i] == rate) current = i;
            labels[i] = hz[i] + " Hz";
        }
        ScrollView scroll = new ScrollView(activity);
        LinearLayout form = new LinearLayout(activity);
        int pad = Math.round(20 * activity.getResources().getDisplayMetrics().density);
        form.setPadding(pad, pad, pad, 0);
        form.setOrientation(LinearLayout.VERTICAL);
        scroll.addView(form);
        Spinner l = choice(activity, form, "스피커", names, layout);
        Spinner r = choice(activity, form, "샘플레이트", labels, current);
        Spinner p = choice(activity, form, "정밀도", formats, precision);
        // 하나의 항목을 바꾸면 나머지 목록도 현재 선택한 조합을 기준으로 다시 표시한다.
        AdapterView.OnItemSelectedListener refresh = new AdapterView.OnItemSelectedListener() {
            int lastLayout = -1, lastRate = -1, lastFormat = -1;
            @Override public void onNothingSelected(AdapterView<?> parent) {}
            @Override public void onItemSelected(AdapterView<?> parent, View view, int index, long id) {
                int layout = l.getSelectedItemPosition(), rate = hz[r.getSelectedItemPosition()];
                int precision = p.getSelectedItemPosition();
                if (lastLayout == layout && lastRate == rate && lastFormat == precision) return;
                lastLayout = layout;
                lastRate = rate;
                lastFormat = precision;
                for (int i = 0; i < names.length; i++) {
                    PlayerOutput option = new PlayerOutput(i, rate, precision);
                    names[i] = NAMES[i] + (missing(counts, option.channels) || option.minimum() <= 0 ? "  ⚠" : "");
                }
                for (int i = 0; i < hz.length; i++) {
                    boolean warn = missing(supported, hz[i]) || new PlayerOutput(layout, hz[i], precision).minimum() <= 0;
                    labels[i] = hz[i] + " Hz" + (warn ? "  ⚠" : "");
                }
                for (int i = 0; i < formats.length; i++) {
                    boolean warn = missing(encodings, FORMATS[i]) || new PlayerOutput(layout, rate, i).minimum() <= 0;
                    formats[i] = PRECISIONS[i] + (warn ? "  ⚠" : "");
                }
                for (Spinner field : new Spinner[]{l,r,p}) ((ArrayAdapter<?>)field.getAdapter()).notifyDataSetChanged();
            }
        };
        l.setOnItemSelectedListener(refresh);
        r.setOnItemSelectedListener(refresh);
        p.setOnItemSelectedListener(refresh);
        refresh.onItemSelected(l, null, layout, 0);
        new AlertDialog.Builder(activity).setTitle("재생 출력 설정").setView(scroll)
                .setNeutralButton("기본값", (d, which) -> apply.accept(DEFAULT))
                .setNegativeButton("취소", null)
                .setPositiveButton("적용", (d, which) -> apply.accept(new PlayerOutput(
                        l.getSelectedItemPosition(), hz[r.getSelectedItemPosition()], p.getSelectedItemPosition())))
                .show();
    }
}
