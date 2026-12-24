package amigo.instrument;

import amigo.instrument.PlayerButton.Icon;
import amigo.instrument.PlaybackService.Command;
import java.util.concurrent.atomic.AtomicInteger;
import android.app.Activity;
import android.app.ActivityManager;
import android.content.ClipData;
import android.content.ComponentName;
import android.content.Intent;
import android.content.ServiceConnection;
import android.content.SharedPreferences;
import android.graphics.drawable.ColorDrawable;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.InsetDrawable;
import android.media.*;
import android.net.Uri;
import android.os.*;
import android.text.TextUtils;
import android.view.Gravity;
import android.view.DragAndDropPermissions;
import android.view.DragEvent;
import android.view.View;
import android.widget.*;
import java.io.*;
import java.nio.charset.StandardCharsets;
import java.util.*;
import amigo.instrument.PlayerQueue.Entry;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/** File I/O runs on the loader. Only the audio looper operates on the installed song. */
public final class PlayerActivity extends Activity implements PlaybackService.Controls {
    static {
        System.loadLibrary("amigo_player");
    }
    private static native byte[] scoreSummary(int fd);
    private static native long openSong(String path, byte[] displayName, BankResolver banks, AtomicInteger percent);
    private static native void prepareCache(long song, String directory);
    private static native boolean pauseSong(long song);
    private static native void closeSong(long song);
    private org.json.JSONObject info;
    private static native byte[] songMetadata(long song);
    private static native byte[] songTitle(long song);
    private static native byte[] laneName(long song, int i);
    private static native float[] frame(long song);
    private static native void setVolume(long song, int percent);
    private static native void setOutput(long song, int channels, int rate);
    private static native double length(long song);
    private static native double positionForSeconds(long song, double seconds);

    private static native void seek(long song, double pos, AtomicInteger percent);
    private static native void startSong(long song);
    private static native int render(long song, float[] pcm, boolean repeat);

    private final HandlerThread outputThread =
        new HandlerThread("amigo-output", android.os.Process.THREAD_PRIORITY_AUDIO);
    private final ExecutorService loader = Executors.newSingleThreadExecutor();
    private final ExecutorService documentsWorker = Executors.newSingleThreadExecutor();
    private final ExecutorService probeWorker = Executors.newSingleThreadExecutor();
    private final PlayerQueue queue = new PlayerQueue();
    private PlaylistDocuments documents;
    private Languages lang;
    StudioTheme tone;
    private PlayerButton themeButton;
    private TextView brand;
    private android.widget.ProgressBar circle;
    private float[] lastLyricFrame;
    private TextView heading, empty;
    private SeekBar volume;
    private PlaylistRows rows;
    private ListView listView;
    private final ColorDrawable playlistInsertion = new ColorDrawable(StudioTheme.AMBER);
    private PlayerButton loop, listRepeat, listShuffle;
    private LinearLayout playerPage, playlistPage;
    private PlayerButton playlistToggle, playlistClose;
    private Entry pending, installed;
    private boolean waiting, manualLoad, nearEnd;
    private long cachedHandle;
    private Runnable cachedInstall;
    private final ArrayList<DragAndDropPermissions> dropPermissions = new ArrayList<>();
    private PlaybackBuffer feed;
    private boolean resumeDecoder;
    private long drainDeadline;
    private Handler worker;
    private PlayerTracks output;
    private long song;
    private boolean playing;
    private boolean rewindRestoredEnd;
    private PlaybackService playback;
    private boolean bound;
    private boolean exiting;
    // 화면 전환은 재생 요청을 바꾸지 않는다. 늦게 끝난 선행 로딩도 일시정지를 존중한다.
    private volatile boolean playRequested;
    private long nextMediaUpdate;
    private final ServiceConnection connection = new ServiceConnection() {
        @Override public void onServiceConnected(ComponentName name, IBinder binder) {
            if (exiting) return;
            playback = ((PlaybackService.LocalBinder) binder).service();
            playback.attach(PlayerActivity.this);
            if (playRequested && queue.current != null) setPlaying(true);
        }
        @Override public void onServiceDisconnected(ComponentName name) {
            playback = null;
            setPlaying(false);
        }
    };

    private boolean preparePlayback() {
        if (playback == null) {
            if (!bound) playRequested = false;
            return false;
        }
        if (playback.begin()) return true;
        playRequested = false;
        showProblem("오디오 재생을 시작할 수 없습니다. 다시 재생해 주세요.");
        return false;
    }

    @Override public void setPlaying(boolean start) {
        if (exiting || isDestroyed() || (start && queue.current == null)) return;
        playRequested = start;
        if (start && !preparePlayback()) return;
        if (!start && playback != null) playback.pause();
        Runnable command = start ? this::playAudio : this::pauseAudio;
        worker.post(resumed ? withProgress(command) : command);
    }

    @Override public void transport(Command command) {
        if (exiting || isDestroyed()) return;
        if (command == Command.EXIT) {
            // 최근 앱과 미디어 카드만 닫고 재생 목록 및 마지막 위치는 남긴다.
            exiting = true;
            playRequested = false;
            reportedPlaying = false;
            saveSession(true);
            cancelLoad();
            if (playback != null) playback.detach(this);
            playback = null;
            worker.post(this::discardAudio);
            finishAndRemoveTask();
            return;
        }
        if (queue.current == null) return;
        switch (command) {
            case PLAY: setPlaying(true); break;
            case PAUSE: setPlaying(false); break;
            case START: move(0); break;
            case BACK: move(position - 4); break;
            case FORWARD: move(position + 4); break;
            case END: finishTrack(); break;
        }
    }

    @Override public void seekToMillis(long millis) {
        if (exiting || isDestroyed() || queue.current == null) return;
        move(Math.max(0, millis) / 1000.0, true);
    }

    private volatile boolean repeat;
    private volatile boolean resumed;
    private volatile int generation;
    private long nextUpdate;
    private TextView title, clock, total, lyric;
    private org.json.JSONArray lyricLines;
    private int shownLyric = -2;
    private int lyricHeight;
    private int[] shownRanges = new int[0];
    private PlayerMeters meters;
    private FrameLayout loading;
    private TextView loadingText;
    private AtomicInteger songPercent, seekPercent;
    private int shownPercent = -1;
    // 디코더가 UI 스레드에 매 프레임 작업을 보내지 않도록 보이는 동안만 읽는다.
    private final Runnable refreshPercent = new Runnable() {
        public void run() {
            if (isDestroyed() || loading.getVisibility() != View.VISIBLE) return;
            AtomicInteger progress = songLoading ? songPercent : seekPercent;
            int value = progress == null ? -1 : progress.get();
            if (shownPercent != value) {
                shownPercent = value;
                loadingText.setText(value < 0 ? "" : value + "%");
            }
            loading.postDelayed(this, 50);
        }
    };
    private PlayerButton play, open, outputMode;
    private LinearLayout transport;
    private SeekBar slider;
    private boolean dragging;
    private double duration;
    private float position;
    private SharedPreferences sessionStore;
    private Entry reportedEntry;
    private boolean sessionActive, reportedPlaying;
    private long nextSessionSave;
    // Only the audio worker changes the active output configuration.
    private volatile PlayerOutput format = PlayerOutput.DEFAULT;
    private final java.nio.ByteBuffer scratch = java.nio.ByteBuffer.allocateDirect(PlaybackBuffer.BLOCK * 8 * 4);
    private boolean coldOutput;
    private volatile int volumePercent = 100;

    @Override public void onCreateContextMenu(android.view.ContextMenu menu, View v, android.view.ContextMenu.ContextMenuInfo menuInfo) {
        super.onCreateContextMenu(menu, v, menuInfo);
        menu.add(lang.tr("곡 정보")).setEnabled(info != null).setOnMenuItemClickListener(item -> {
            SongInfoDialog.show(this, title.getText().toString(), info);
            return true;
        });
        menu.add(lang.tr("곡 추가…")).setOnMenuItemClickListener(item -> { pick(2); return true; });
        if (queue.entries.size() == 1) menu.add(lang.tr("곡 제거")).setOnMenuItemClickListener(item -> {
            removeEntry(queue.entries.get(0)); return true;
        });
        menu.add(lang.tr("음악 폴더 연결…")).setOnMenuItemClickListener(item -> {
            startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE),4); return true;
        });
        menu.add(lang.tr("재생 목록 저장…")).setEnabled(!queue.entries.isEmpty()).setOnMenuItemClickListener(item -> {
            startActivityForResult(new Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
                .setType("application/x-amigo-musician-playlist").putExtra(Intent.EXTRA_TITLE,"playlist.aml"), 3);
            return true;
        });
        menu.add(lang.tr("전체 목록 반복")).setCheckable(true).setChecked(queue.repeatAll).setOnMenuItemClickListener(item -> {
            setListRepeat(!queue.repeatAll);
            return true;
        });
        menu.add(lang.tr("순서 섞기")).setCheckable(true).setChecked(queue.shuffle).setOnMenuItemClickListener(item -> {
            setShuffle(!queue.shuffle);
            return true;
        });
        menu.add("Language".equals(lang.tr("언어")) ? "Language" : lang.tr("언어") + " / Language")
            .setOnMenuItemClickListener(item -> {
                lang.choose(this, this::refreshLanguage);
                return true;
            });
        menu.add(lang.tr("보기")).setOnMenuItemClickListener(item -> {
            chooseTheme();
            return true;
        });
        menu.add(lang.tr("앱 정보")).setOnMenuItemClickListener(item -> {
            AboutDialog.show(this, "player", lang);
            return true;
        });
    }
    private void chooseTheme() {
        String[] modes = {"system", "light", "dark"};
        String[] choices = {lang.tr("시스템"), lang.tr("라이트 테마"), lang.tr("다크 테마")};
        SharedPreferences prefs = getSharedPreferences("player-ui", MODE_PRIVATE);
        int current = Arrays.asList(modes).indexOf(prefs.getString("theme", "system"));
        new android.app.AlertDialog.Builder(this).setTitle(lang.tr("보기"))
            .setSingleChoiceItems(choices, current, (dialog, index) -> {
                prefs.edit().putString("theme", modes[index]).apply();
                dialog.dismiss();
                applyTheme();
            }).show();
    }

    @Override public void onConfigurationChanged(android.content.res.Configuration config) {
        super.onConfigurationChanged(config);
        applyTheme();
    }

    private void applyTheme() {
        tone = StudioTheme.player(this);
        tone.applyWindow(this);
        playerPage.setBackgroundColor(tone.background);
        playlistPage.setBackgroundColor(tone.background);
        playlistInsertion.setColor(tone.accent);
        listView.setDivider(new ColorDrawable(tone.line));
        listView.setDividerHeight(1);
        rows.notifyDataSetChanged();
        meters.setTone(tone);
        themeButton.setIcon(tone.dark ? Icon.DARK : Icon.LIGHT);
        // 배경만 위아래로 좁혀 캡슐 밖으로 나온 재생 버튼도 터치할 수 있게 한다.
        GradientDrawable capsule = new GradientDrawable();
        capsule.setColor(tone.dark ? tone.control : tone.surface);
        capsule.setStroke(dp(1), tone.line);
        capsule.setCornerRadius(dp(24));
        transport.setBackground(new InsetDrawable(capsule, 0, dp(8), 0, dp(8)));
        transport.setPadding(dp(5), 0, dp(5), 0);
        for (TextView text : new TextView[]{brand,title,clock,total,lyric,heading,empty,loadingText})
            text.setTextColor(text == total ? tone.muted : tone.text);
        android.content.res.ColorStateList accent = android.content.res.ColorStateList.valueOf(tone.accent);
        circle.setIndeterminateTintList(accent);
        for (SeekBar seek : new SeekBar[]{slider,volume}) {
            seek.setThumbTintList(accent);
            seek.setProgressTintList(accent);
            seek.setProgressBackgroundTintList(android.content.res.ColorStateList.valueOf(tone.control));
        }
        // 가사 강조 범위는 정지 중에도 이전 색을 보관하므로 즉시 다시 만든다.
        if (lastLyricFrame != null) {
            shownLyric = -2;
            updateLyric(lastLyricFrame);
        }
        invalidateControls(playerPage);
        invalidateControls(playlistPage);
    }

    private void invalidateControls(View view) {
        view.invalidate();
        if (view instanceof android.view.ViewGroup) {
            android.view.ViewGroup group = (android.view.ViewGroup)view;
            for (int i = 0; i < group.getChildCount(); i++) invalidateControls(group.getChildAt(i));
        }
    }

    private void pick(int request) {
        startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
                .setType("*/*").putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true), request);
    }
    private int dp(float x) {
        return Math.round(x * getResources().getDisplayMetrics().density);
    }
    // 언어를 바꿔도 재생 스레드, 큐, 현재 위치와 선택 상태는 유지한다.
    private void refreshCaption() {
        String caption = lang.tr("아미고 플레이어") + (queue.current == null ? "" : " — " + queue.current.name);
        setTitle(caption);
        updateTaskIcon(caption);
    }

    private void refreshLanguage() {
        refreshCaption();
        meters.refreshLanguage();
        empty.setText(lang.tr("목록에 곡을 추가하세요."));
        heading.setText(lang.tr("재생 목록"));
        heading.setTooltipText(heading.getText());
        refreshButtons(getWindow().getDecorView());
        hint(loop, repeat ? "한 곡 반복 켜짐" : "한 곡 반복 꺼짐");
        hint(play, playRequested ? "일시정지" : "재생");
        hint(outputMode, lang.tr("출력 방식") + " · " + format.label(lang));
        hint(clock, "현재 재생 시간 / 남은 시간");
        hint(total, "총 재생 시간");
        hint(slider, "재생 위치");
        loading.setContentDescription(lang.tr("처리 중"));
        hint(volume,lang.tr("음량") + " " + volume.getProgress() + "% · " + lang.tr("두 번 탭하면 100%"));
        rows.notifyDataSetChanged();
        nextMediaUpdate = 0;
        publish();
    }

    private void refreshButtons(View view) {
        if (view instanceof PlayerButton) ((PlayerButton)view).refreshLanguage();
        if (view instanceof android.view.ViewGroup) {
            android.view.ViewGroup group = (android.view.ViewGroup)view;
            for (int i = 0; i < group.getChildCount(); i++) refreshButtons(group.getChildAt(i));
        }
    }
    private void hint(View v, String hint) {
        hint = lang.tr(hint);
        v.setContentDescription(hint);
        v.setTooltipText(hint);
    }
    private TextView label(String initial, int gravity) {
        TextView v = new TextView(this);
        v.setText(initial);
        v.setTextColor(tone.text);
        v.setTextSize(13);
        v.setGravity(gravity | Gravity.CENTER_VERTICAL);
        v.setSingleLine();
        v.setEllipsize(TextUtils.TruncateAt.END);
        return v;
    }
    private void setButtonWidth(View view, int width) {
        android.view.ViewGroup.LayoutParams params = view.getLayoutParams();
        if (params.width != width) {
            params.width = width;
            view.setLayoutParams(params);
        }
    }
    private void updateTaskIcon(String caption) {
        if (Build.VERSION.SDK_INT >= 33) {
            setTaskDescription(new ActivityManager.TaskDescription.Builder()
                    .setLabel(caption).setIcon(R.drawable.amigo_player).build());
        } else {
            updateLegacyTaskIcon(caption);
        }
    }
    @SuppressWarnings("deprecation") // API 33부터 Builder 사용 가능
    private void updateLegacyTaskIcon(String caption) {
        if (Build.VERSION.SDK_INT >= 28) {
            setTaskDescription(new ActivityManager.TaskDescription(caption, R.drawable.amigo_player));
        } else {
            int size = getSystemService(ActivityManager.class).getLauncherLargeIconSize();
            android.graphics.Bitmap bitmap = android.graphics.Bitmap.createBitmap(size, size, android.graphics.Bitmap.Config.ARGB_8888);
            android.graphics.drawable.Drawable icon = getDrawable(R.drawable.amigo_player);
            icon.setBounds(0, 0, size, size);
            icon.draw(new android.graphics.Canvas(bitmap));
            setTaskDescription(new ActivityManager.TaskDescription(caption, bitmap));
        }
    }
    // 이전 버전에서는 공유 앱이 전달한 객체의 유형을 addContentUri에서 확인한다.
    @SuppressWarnings("deprecation")
    private static List<?> legacyStreams(Intent intent) {
        return intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM);
    }

    @SuppressWarnings("deprecation")
    private static Object legacyStream(Intent intent) {
        return intent.getParcelableExtra(Intent.EXTRA_STREAM);
    }

    private void showProblem(String message) {
        boolean update = PlaylistDocuments.UPDATE_MESSAGE.equals(message);
        message = lang.tr(message);
        open.setIcon(Icon.WARNING);
        hint(open, lang.tr("곡 열기") + " · " + message);
        if (update && !isFinishing() && !isDestroyed()) {
            new android.app.AlertDialog.Builder(this).setMessage(message)
                .setPositiveButton(lang.tr("확인"), null).show();
        } else {
            Toast.makeText(this, message, Toast.LENGTH_SHORT).show();
        }
    }
    // UI 스레드에서만 변경한다. 목록 읽기와 위치 복원이 겹쳐도 마지막 작업까지 표시한다.
    private int pendingTasks;
    private boolean songLoading;
    private void updateLoading() {
        loading.removeCallbacks(refreshPercent);
        loading.setVisibility(songLoading || pendingTasks > 0 ? View.VISIBLE : View.GONE);
        refreshPercent.run();
    }
    private void setSongLoading(boolean active) {
        songLoading = active;
        updateLoading();
    }
    private Runnable withProgress(Runnable work) {
        pendingTasks++;
        updateLoading();
        return () -> {
            try {
                work.run();
            } finally {
                runOnUiThread(() -> {
                    pendingTasks--;
                    if (!isDestroyed()) updateLoading();
                });
            }
        };
    }
    private void move(double at) {
        move(at, false);
    }
    private void move(double at, boolean inSeconds) {
        AtomicInteger progress = new AtomicInteger(-1);
        seekPercent = progress;
        worker.post(withProgress(() -> {
            try {
                if (song != 0) seekTo(inSeconds ? positionForSeconds(song, at) : at, progress);
            } finally {
                runOnUiThread(() -> {
                    if (seekPercent == progress) seekPercent = null;
                });
            }
        }));
    }
    private void seekTo(double at, AtomicInteger progress) {
        if (song != 0) {
            rewindRestoredEnd = false;
            boolean active = playing;
            discardAudio();
            seek(song, at, progress);
            if (active && playRequested) playAudio();
            else publish(true);
        }
    }
    private void showOutputSettings() {
        worker.post(() -> {
            AudioDeviceInfo routed = output == null ? null : output.getRoutedDevice();
            runOnUiThread(() -> {
                if (!isFinishing() && !isDestroyed()) format.show(this, routed, this::changeOutput);
            });
        });
    }

    private void rememberOutput(PlayerOutput next) {
        format = next;
        next.save(getSharedPreferences("player-output", MODE_PRIVATE));
        runOnUiThread(() -> hint(outputMode, lang.tr("출력 방식") + " · " + next.label(lang)));
    }

    private void changeOutput(PlayerOutput next) {
        worker.post(withProgress(() -> {
            // 새 스트림을 먼저 열어 실패해도 기존 곡과 장치를 유지한다.
            PlayerTracks replacement;
            try { replacement = openTracks(next); }
            catch (RuntimeException e) {
                runOnUiThread(() -> showProblem(lang.tr("출력 설정을 적용할 수 없습니다.") + " " + next.label(lang)));
                return;
            }
            boolean active = playing;
            float[] cursor = song == 0 ? null : feed == null ? frame(song) : feed.at(output.getPlaybackHeadPosition());
            discardAudio();
            releaseOutput();
            output = replacement;
            coldOutput = true;
            rememberOutput(next);
            if (cursor != null) {
                setOutput(song, next.channels, next.rate);
                seek(song, cursor[0], null);
            }
            if (active) playAudio();
        }));
    }
    @Override
    public void onCreate(Bundle state) {
        super.onCreate(state);
        if (Build.VERSION.SDK_INT >= 33) {
            getOnBackInvokedDispatcher().registerOnBackInvokedCallback(
                    android.window.OnBackInvokedDispatcher.PRIORITY_DEFAULT, this::handleBack);
        }
        tone = StudioTheme.player(this);
        lang = Languages.player(this);
        lang.updateSystem(getResources().getConfiguration().getLocales());
        refreshCaption();
        sessionStore = getSharedPreferences("player-session", MODE_PRIVATE);
        format = PlayerOutput.read(getSharedPreferences("player-output", MODE_PRIVATE));
        tone.applyWindow(this);
        outputThread.start();
        worker = new Handler(outputThread.getLooper());
        setVolumeControlStream(AudioManager.STREAM_MUSIC);
        LinearLayout page = playerPage = new LinearLayout(this);
        page.setOrientation(LinearLayout.VERTICAL);
        page.setBackgroundColor(tone.background);
        int pad = dp(8);
        page.setPadding(pad, pad, pad, pad);
        page.setOnDragListener((view, event) -> acceptDrop(event));
        FrameLayout root = new FrameLayout(this);
        StudioTheme.insetContent(this, root);
        root.addView(page);
        loading = new FrameLayout(this);
        circle = new android.widget.ProgressBar(this, null, android.R.attr.progressBarStyleLarge);
        loading.addView(circle, new FrameLayout.LayoutParams(-1, -1));
        loadingText = label("", Gravity.CENTER);
        loadingText.setTextSize(android.util.TypedValue.COMPLEX_UNIT_DIP, 12);
        loading.addView(loadingText, new FrameLayout.LayoutParams(-1, -1));
        loading.setContentDescription(lang.tr("처리 중"));
        loading.setVisibility(View.GONE);
        root.addView(loading, new FrameLayout.LayoutParams(dp(60), dp(60), Gravity.CENTER));
        setContentView(root);
        LinearLayout top = new LinearLayout(this);
        top.setGravity(Gravity.CENTER_VERTICAL);
        page.addView(top, -1, dp(44));
        top.addView(new View(this) {
            final android.graphics.Paint pen = new android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG);
            final int[] heights = {6,13,21,13,6};
            @Override protected void onDraw(android.graphics.Canvas canvas) {
                pen.setColor(tone.accent);
                pen.setStrokeWidth(dp(3));
                for (int i=0; i<5; i++) {
                    float x=dp(3+5*i), y=getHeight()/2f, h=dp(heights[i])/2f;
                    canvas.drawLine(x,y-h,x,y+h,pen);
                }
            }
        },dp(30),-1);
        brand = label("AMIGO PLAYER",Gravity.LEFT);
        brand.setTextSize(16);
        top.addView(brand, new LinearLayout.LayoutParams(0,-1,1));
        themeButton = new PlayerButton(this, Icon.LIGHT, "보기", v -> chooseTheme());
        top.addView(themeButton, dp(44), -1);
        top.addView(new PlayerButton(this, Icon.MORE, "더 보기", v -> page.showContextMenu()), dp(44), -1);
        meters = new PlayerMeters(this);
        // Android는 부모까지 올라가며 메뉴를 채우므로 공통 부모 한 곳에만 등록한다.
        registerForContextMenu(page);
        meters.setLongClickable(true);
        page.addView(meters, new LinearLayout.LayoutParams(-1, 0, 1));
        lyric = new TextView(this) {
            @Override protected void onMeasure(int widthSpec, int heightSpec) {
                super.onMeasure(widthSpec, heightSpec);
                if (getVisibility() == View.VISIBLE)
                    lyricHeight = Math.max(lyricHeight, getMeasuredHeight());
                int height = Math.min(lyricHeight, getMaxHeight());
                setMeasuredDimension(getMeasuredWidth(), resolveSize(height, heightSpec));
            }
        };
        lyric.setMaxHeight(Integer.MAX_VALUE);
        lyric.setTextColor(tone.text);
        lyric.setTextSize(18);
        lyric.setGravity(Gravity.CENTER);
        lyric.setPadding(pad, dp(2), pad, dp(2));
        lyric.setVisibility(View.GONE);
        // 긴 가사도 컨트롤을 밀어내지 않게 하고, 남은 본문은 터치로 읽을 수 있게 한다.
        lyric.setMovementMethod(android.text.method.ScrollingMovementMethod.getInstance());
        page.addOnLayoutChangeListener((v, l, t, r, b, ol, ot, or, ob) -> {
            if (b - t != ob - ot || r - l != or - ol) {
                boolean shortWindow = b - t < dp(380);
                top.setVisibility(shortWindow ? View.GONE : View.VISIBLE);
                lyric.setMaxHeight(Math.max(1, (b - t - dp(shortWindow ? 152 : 233)) / 2));
            }
        });
        documents = new PlaylistDocuments(getContentResolver());
        buildPlaylistPage(root);
        listView = new ListView(this);
        rows = new PlaylistRows(this, queue, new PlaylistRows.Actions() {
            public void play(Entry entry) { request(entry, true, true); }
            public void remove(Entry entry) { removeEntry(entry); }
        });
        listView.setAdapter(rows);
        playlistPage.addView(listView, new LinearLayout.LayoutParams(-1,0,1));
        empty = label(lang.tr("목록에 곡을 추가하세요."), Gravity.CENTER);
        playlistPage.addView(empty, new LinearLayout.LayoutParams(-1,0,1));
        listView.setEmptyView(empty);
        loading.bringToFront();
        page.addView(lyric, -1, -2);
        LinearLayout times = new LinearLayout(this);
        page.addView(times, -1, dp(28));
        title = label("", Gravity.LEFT);
        clock = label("0:00 / 0:00", Gravity.CENTER);
        total = label("0:00", Gravity.RIGHT);
        times.addView(title, new LinearLayout.LayoutParams(0, -1, 1));
        times.addView(clock, -2, -1);
        times.addView(total, new LinearLayout.LayoutParams(0, -1, 1));
        hint(clock, "현재 재생 시간 / 남은 시간");
        hint(total, "총 재생 시간");
        slider = new SeekBar(this);
        hint(slider, "재생 위치");
        slider.setMax(10000);
        slider.setEnabled(false);
        page.addView(slider, -1, dp(26));
        slider.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener() {
            public void onStartTrackingTouch(SeekBar b) {
                dragging = true;
            }
            public void onProgressChanged(SeekBar b, int value, boolean user) {}
            public void onStopTrackingTouch(SeekBar b) {
                dragging = false;
                move(duration * b.getProgress() / 10000);
            }
        });
        FrameLayout bar = new FrameLayout(this);
        page.addView(bar, -1, dp(48));
        open = new PlayerButton(this, Icon.OPEN, "곡 열기", v -> pick(1));
        open.setLongClickable(true);
        LinearLayout library = new LinearLayout(this);
        bar.addView(library, new FrameLayout.LayoutParams(-2, -1, Gravity.LEFT));
        library.addView(open, dp(40), -1);
        loop = new PlayerButton(this, Icon.REPEAT, "한 곡 반복 꺼짐", v -> {
            repeat = !repeat;
            if (repeat && queue.repeatAll) setListRepeat(false);
            else replan();
            v.setSelected(repeat);
            hint(v, repeat ? "한 곡 반복 켜짐" : "한 곡 반복 꺼짐");
        });
        library.addView(loop, dp(40), -1);
        playlistToggle = new PlayerButton(this, Icon.PLAYLIST, "재생 목록 열기", v -> setPlaylistOpen(true));
        library.addView(playlistToggle, dp(40), -1);
        transport = new LinearLayout(this);
        transport.setGravity(Gravity.CENTER);
        bar.addView(transport, new FrameLayout.LayoutParams(-2, -1, Gravity.CENTER));
        play = new PlayerButton(this, Icon.PLAY, Command.PLAY.label,
                v -> transport(playRequested ? Command.PAUSE : Command.PLAY));
        PlayerButton[] buttons = {new PlayerButton(this, Icon.START, Command.START.label, v -> transport(Command.START)),
            new PlayerButton(this, Icon.BACK, Command.BACK.label, v -> transport(Command.BACK)), play,
            new PlayerButton(this, Icon.FORWARD, Command.FORWARD.label, v -> transport(Command.FORWARD)),
            new PlayerButton(this, Icon.END, Command.END.label, v -> transport(Command.END))};
        for (PlayerButton b : buttons) {
            transport.addView(b, dp(32), -1);
            b.setEnabled(false);
        }
        LinearLayout sound = new LinearLayout(this);
        sound.setGravity(Gravity.CENTER_VERTICAL);
        bar.addView(sound, new FrameLayout.LayoutParams(-2, -1, Gravity.RIGHT));
        outputMode = new PlayerButton(this, Icon.OUTPUT, lang.tr("출력 방식") + " · " + format.label(lang), v -> showOutputSettings());
        sound.addView(outputMode, dp(32), -1);
        volume = new SeekBar(this) {
            private boolean resetting;
            private final android.graphics.Paint marker = new android.graphics.Paint();
            private final android.view.GestureDetector taps = new android.view.GestureDetector(
                getContext(), new android.view.GestureDetector.SimpleOnGestureListener() {
                    @Override public boolean onDoubleTap(android.view.MotionEvent e) {
                        resetting = true;
                        setProgress(100);
                        return true;
                    }
                });
            @Override public boolean onTouchEvent(android.view.MotionEvent event) {
                if (event.getActionMasked() == android.view.MotionEvent.ACTION_DOWN) resetting = false;
                taps.onTouchEvent(event);
                return resetting || super.onTouchEvent(event);
            }
            @Override protected synchronized void onDraw(android.graphics.Canvas canvas) {
                super.onDraw(canvas);
                marker.setColor(tone.muted);
                float x = (getWidth() + getPaddingLeft() - getPaddingRight()) * 0.5f;
                canvas.drawRect(x - dp(1), getHeight()/2f + dp(7),
                                x + dp(1), getHeight()/2f + dp(11), marker);
            }
        };
        volume.setPadding(dp(4), 0, dp(4), 0);
        volume.setMax(200);
        volume.setProgress(100);
        hint(volume, lang.tr("음량") + " 100%");
        sound.addView(volume, dp(54), -1);
        // 가로 공간이 부족하면 재생 버튼과 파일·출력 버튼을 두 줄로 분리한다.
        bar.addOnLayoutChangeListener((v, left, topY, right, bottom, oldLeft, oldTop, oldRight, oldBottom) -> {
            int width = right - left;
            if (width == oldRight - oldLeft || width <= 0) return;
            boolean split = width < dp(570);
            int transportHeight = dp(split ? 64 : 54);
            android.view.ViewGroup.LayoutParams params = bar.getLayoutParams();
            params.height = transportHeight + (split ? dp(48) : 0);
            bar.setLayoutParams(params);
            int align = split ? Gravity.BOTTOM : Gravity.CENTER_VERTICAL;
            library.setLayoutParams(new FrameLayout.LayoutParams(-2, dp(48), align | Gravity.LEFT));
            sound.setLayoutParams(new FrameLayout.LayoutParams(-2, dp(48), align | Gravity.RIGHT));
            transport.setLayoutParams(new FrameLayout.LayoutParams(-2, transportHeight, Gravity.TOP | Gravity.CENTER_HORIZONTAL));
            int small = Math.min(dp(48), width / 6);
            for (int i=0; i<library.getChildCount(); i++) setButtonWidth(library.getChildAt(i), small);
            setButtonWidth(outputMode,small);
            setButtonWidth(volume,split ? Math.min(dp(148),width - 4*small - dp(10)) : dp(94));
            int budget = width - (split ? 0 : 6*small) - 2*transport.getPaddingLeft();
            int primary = Math.min(transportHeight, budget / 3);
            int secondary = Math.min(dp(54), (budget-primary)/4);
            for (PlayerButton button : buttons) setButtonWidth(button, button == play ? primary : secondary);
        });
        applyTheme();
        volume.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener() {
            public void onStartTrackingTouch(SeekBar b) {}
            public void onStopTrackingTouch(SeekBar b) {}
            public void onProgressChanged(SeekBar b, int v, boolean user) {
                hint(b, lang.tr("음량") + " " + v + "% · " + lang.tr("두 번 탭하면 100%"));
                volumePercent = v;
                worker.post(() -> {
                    if (song != 0) setVolume(song, v);
                });
            }
        });
        bound = bindService(new Intent(this, PlaybackService.class), connection, BIND_AUTO_CREATE);
        if (!bound) showProblem("재생 서비스를 연결하지 못했습니다.");
        if (!openExternal(getIntent())) restoreSession(volume);
    }
    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        openExternal(intent);
    }

    private boolean openExternal(Intent intent) {
        String action = intent.getAction();
        ArrayList<Uri> uris = new ArrayList<>();
        if (Intent.ACTION_VIEW.equals(action)) {
            addContentUri(uris, intent.getData());
        } else if (Intent.ACTION_SEND.equals(action) || Intent.ACTION_SEND_MULTIPLE.equals(action)) {
            // 공유 앱에 따라 같은 파일이 두 곳에 담긴다. 한 쪽에서만 순서대로 읽는다.
            if (Intent.ACTION_SEND_MULTIPLE.equals(action)) {
                List<?> streams = Build.VERSION.SDK_INT >= 34
                        ? intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM, Uri.class)
                        : legacyStreams(intent);
                if (streams != null) for (Object stream : streams) addContentUri(uris, stream);
            } else {
                addContentUri(uris, Build.VERSION.SDK_INT >= 34
                        ? intent.getParcelableExtra(Intent.EXTRA_STREAM, Uri.class)
                        : legacyStream(intent));
            }
            if (uris.isEmpty()) addClipUris(uris, intent.getClipData());
            if (uris.isEmpty()) addContentUri(uris, intent.getData());
        }
        if (uris.isEmpty()) return false;
        // MIME을 모르는 파일과 공유 목록은 표시 이름으로 다시 거른다.
        boolean knownType = Arrays.asList(getString(R.string.player_mimes).split(" ")).contains(intent.getType());
        addUris(uris, null, true, !knownType || uris.size() > 1);
        return true;
    }

    private static void addContentUri(List<Uri> uris, Object value) {
        if (value instanceof Uri && "content".equals(((Uri) value).getScheme())) uris.add((Uri) value);
    }

    private static void addClipUris(List<Uri> uris, ClipData clip) {
        if (clip == null) return;
        for (int i = 0; i < clip.getItemCount(); i++) addContentUri(uris, clip.getItemAt(i).getUri());
    }
    @Override
    protected void onActivityResult(int code, int result, Intent data) {
        super.onActivityResult(code, result, data);
        if (code == bankRequest && bankSelection != null) {
            bankSelection.complete(result == RESULT_OK && data != null ? data.getData() : null);
            bankSelection = null;
        }
        if (result != RESULT_OK || data == null) return;
        if (code == 1 || code == 2) {
            ArrayList<Uri> uris = new ArrayList<>();
            ClipData clip = data.getClipData();
            if (clip != null) addClipUris(uris, clip);
            else addContentUri(uris, data.getData());
            addUris(uris, null, code == 1);
        } else if (code == 4 && data.getData() != null) {
            getContentResolver().takePersistableUriPermission(data.getData(),Intent.FLAG_GRANT_READ_URI_PERMISSION);
            for (Entry e : queue.entries) {
                if (e.warning != null) { e.warning = null; inspect(e); }
            }
            refreshList(); replan();
        } else if (code == 3 && data.getData() != null) {
            ArrayList<Entry> snapshot = new ArrayList<>(queue.entries);
            documentsWorker.execute(withProgress(() -> {
                try { documents.write(data.getData(), snapshot); }
                catch (Exception e) { runOnUiThread(() -> showProblem(e.getMessage() == null ? e.toString() : e.getMessage())); }
            }));
        }
    }
    private java.util.concurrent.CompletableFuture<Uri> bankSelection;
    private int bankRequest = 100;
    private void cancelBankSelection() {
        if (bankSelection != null) {
            bankSelection.complete(null);
            bankSelection = null;
        }
    }
    private final class BankResolver {
        final Uri source;
        final int token;
        final boolean interactive;
        String missing;
        boolean newerFormat; // JNI openSong의 요청별 결과
        BankResolver(Uri source, int token, boolean interactive) {
            this.source = source; this.token = token; this.interactive = interactive;
        }
        private int descriptor(Uri candidate) {
            if (candidate == null) return -1;
            try (ParcelFileDescriptor fd = getContentResolver().openFileDescriptor(documents.accessible(candidate), "r")) {
                if (fd == null) return -1;
                try {
                    android.system.Os.lseek(fd.getFileDescriptor(), 0, android.system.OsConstants.SEEK_SET);
                    return fd.detachFd();
                } catch (android.system.ErrnoException pipe) {
                    File tmp = File.createTempFile("bank-", ".ami", getCacheDir());
                    try (InputStream input = new ParcelFileDescriptor.AutoCloseInputStream(fd);
                         OutputStream output = new FileOutputStream(tmp)) {
                        byte[] buffer = new byte[65536];
                        int n;
                        while ((n = input.read(buffer)) != -1) output.write(buffer, 0, n);
                        try (ParcelFileDescriptor copy = ParcelFileDescriptor.open(tmp, ParcelFileDescriptor.MODE_READ_ONLY)) {
                            return copy.detachFd();
                        }
                    } finally { tmp.delete(); }
                }
            } catch (IOException | RuntimeException inaccessible) { return -1; }
        }
        // JNI calls this on the loader thread while the audio and UI threads remain available.
        public int openBank(byte[] path, byte[] instruments, boolean retry) {
            String hint = new String(path, StandardCharsets.UTF_8);
            String names = new String(instruments, StandardCharsets.UTF_8);
            String key = source.toString() + "\n" + hint;
            android.content.SharedPreferences links = getSharedPreferences("ami-links", MODE_PRIVATE);
            if (!retry) {
                String saved = links.getString(key, null);
                int fd = descriptor(saved == null ? null : Uri.parse(saved));
                if (fd >= 0) return fd;
                try { fd = descriptor(PlaylistDocuments.relative(source, hint)); } catch (IOException | RuntimeException ignored) {}
                if (fd >= 0) return fd;
            }
            missing = lang.tr("필요한 악기 모음을 연결해 주세요") + " · " + hint + "\n" + names;
            if (!interactive) return -1;
            while (token == generation) {
                java.util.concurrent.CompletableFuture<Uri> answer = new java.util.concurrent.CompletableFuture<>();
                runOnUiThread(() -> {
                    if (token != generation) { answer.complete(null); return; }
                    bankSelection = answer;
                    final int request = bankRequest = 100 + (bankRequest - 99) % 60000;
                    new android.app.AlertDialog.Builder(PlayerActivity.this)
                        .setTitle(lang.tr("필요한 악기 모음을 연결해 주세요"))
                        .setMessage(hint + "\n\n" + names)
                        .setPositiveButton(lang.tr("AMI 선택…"), (dialog, button) -> {
                            if (token == generation) startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT)
                                .addCategory(Intent.CATEGORY_OPENABLE).setType("*/*"), request);
                        })
                        .setNegativeButton(lang.tr("취소"), (dialog, button) -> answer.complete(null))
                        .setOnCancelListener(dialog -> answer.complete(null)).show();
                });
                try {
                    Uri chosen = answer.get();
                    if (chosen == null || token != generation) return -1;
                    int fd = descriptor(chosen);
                    if (fd < 0) continue;
                    try { getContentResolver().takePersistableUriPermission(chosen, Intent.FLAG_GRANT_READ_URI_PERMISSION); }
                    catch (SecurityException ignored) {}
                    links.edit().putString(key, chosen.toString()).apply();
                    return fd;
                } catch (InterruptedException interrupted) {
                    Thread.currentThread().interrupt();
                    return -1;
                } catch (java.util.concurrent.ExecutionException cancelled) { return -1; }
            }
            return -1;
        }
    }
    private void buildPlaylistPage(FrameLayout root) {
        playlistPage = new LinearLayout(this);
        playlistPage.setOrientation(LinearLayout.VERTICAL);
        playlistPage.setPadding(dp(8), dp(4), dp(8), dp(4));
        playlistPage.setBackgroundColor(tone.background);
        playlistPage.setVisibility(View.GONE);
        playlistPage.setOnDragListener((v, event) -> acceptDrop(event));
        root.addView(playlistPage, new FrameLayout.LayoutParams(-1,-1));
        LinearLayout header = new LinearLayout(this);
        playlistPage.addView(header, -1, dp(40));
        heading = label(lang.tr("재생 목록"), Gravity.START);
        heading.setAutoSizeTextTypeUniformWithConfiguration(10,18,1,android.util.TypedValue.COMPLEX_UNIT_SP);
        heading.setTooltipText(lang.tr("재생 목록"));
        header.addView(heading, new LinearLayout.LayoutParams(0,-1,1));
        listRepeat = new PlayerButton(this, Icon.REPEAT, "전체 목록 반복", v -> setListRepeat(!queue.repeatAll));
        listShuffle = new PlayerButton(this, Icon.SHUFFLE, "순서 섞기", v -> setShuffle(!queue.shuffle));
        header.addView(listRepeat, dp(48), -1);
        header.addView(listShuffle, dp(48), -1);
        header.addView(new PlayerButton(this, Icon.ADD, "곡 추가", v -> pick(2)), dp(48), -1);
        playlistClose = new PlayerButton(this, Icon.CLOSE, "재생 목록 닫기", v -> setPlaylistOpen(false));
        header.addView(playlistClose, dp(48), -1);
    }
    private void setListRepeat(boolean enabled) {
        queue.repeatAll = enabled;
        listRepeat.setSelected(enabled);
        if (enabled) {
            repeat = false;
            loop.setSelected(false);
            hint(loop, "한 곡 반복 꺼짐");
        }
        replan();
    }
    private void setShuffle(boolean enabled) {
        queue.shuffle = enabled;
        listShuffle.setSelected(enabled);
        replan();
    }
    private void setPlaylistOpen(boolean openList) {
        // 같은 Activity 안에서 화면만 전환해 오디오 스레드와 다음 곡 로딩을 유지한다.
        playerPage.setVisibility(openList ? View.GONE : View.VISIBLE);
        playlistPage.setVisibility(openList ? View.VISIBLE : View.GONE);
        (openList ? playlistClose : playlistToggle).requestFocus();
    }
    private boolean consumeBack() {
        if (playlistPage.getVisibility() == View.VISIBLE) {
            setPlaylistOpen(false);
            return true;
        }
        return playRequested && moveTaskToBack(true);
    }

    private void handleBack() {
        if (consumeBack()) return;
        // 런처에서 연 루트 화면은 Android 기본 뒤로 가기 동작처럼 백그라운드로 보낸다.
        if (isTaskRoot() && Intent.ACTION_MAIN.equals(getIntent().getAction()) && moveTaskToBack(true)) return;
        finishAfterTransition();
    }

    @SuppressWarnings("deprecation") // Android 12 이하
    @Override public void onBackPressed() {
        if (!consumeBack()) super.onBackPressed();
    }
    private void refreshList() {
        rows.notifyDataSetChanged();
    }
    private void restoreSession(SeekBar volume) {
        PlayerSession saved = PlayerSession.read(sessionStore);
        if (saved == null) return;
        sessionActive = true;
        repeat = saved.repeat;
        loop.setSelected(repeat);
        hint(loop, repeat ? "한 곡 반복 켜짐" : "한 곡 반복 꺼짐");
        setListRepeat(saved.repeatAll);
        setShuffle(saved.shuffle);
        setPlaylistOpen(saved.listOpen);
        volume.setProgress(saved.volume);
        queue.entries.addAll(saved.entries);
        queue.played.addAll(saved.played);
        refreshList();
        if (queue.entries.isEmpty()) return;

        boolean hasCurrent = saved.current >= 0 && saved.current < queue.entries.size();
        Entry current = queue.entries.get(hasCurrent ? saved.current : 0);
        request(current, false, true, hasCurrent ? saved.cursor : new PlayerSession.Cursor(0, false));
        for (Entry entry : queue.entries) if (entry != current) inspect(entry);
    }
    private void saveSession(boolean force) {
        if (!sessionActive || (queue.current == null && waiting) || queue.current != reportedEntry) return;
        long now = SystemClock.elapsedRealtime();
        if (!force && now < nextSessionSave) return;
        nextSessionSave = now + 5000;
        double at = queue.current != null ? position : 0;
        PlayerSession.save(sessionStore, queue, new PlayerSession.Cursor(at, reportedPlaying && at < duration),
                volumePercent, repeat, playlistPage.getVisibility() == View.VISIBLE);
    }
    private void addUris(List<Uri> uris, Entry before, boolean playFirst) {
        addUris(uris, before, playFirst, false);
    }

    private void addUris(List<Uri> uris, Entry before, boolean playFirst, boolean checkName) {
        documentsWorker.execute(withProgress(() -> {
            ArrayList<Entry> entries = new ArrayList<>();
            boolean fromList = false;
            for (Uri uri : uris) {
                if (uri == null) continue;
                Entry e = documents.describe(uri);
                // 숫자 ID로 전달된 다운로드는 실제 파일명을 조회한 후에만 목록에 넣는다.
                if (checkName) {
                    int dot = e.name.lastIndexOf('.');
                    if (dot < 0 || !Arrays.asList(getString(R.string.player_extensions).split(" "))
                            .contains(e.name.substring(dot + 1).toLowerCase(Locale.ROOT))) {
                        runOnUiThread(() -> {
                            if (!isDestroyed()) showProblem(lang.tr("지원하지 않는 파일입니다") + " · " + e.name);
                        });
                        continue;
                    }
                }
                try { getContentResolver().takePersistableUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION); }
                catch (SecurityException ignored) {}
                if (PlaylistDocuments.isList(e.name)) {
                    try {
                        List<Entry> songs = documents.read(uri);
                        entries.clear();
                        entries.addAll(songs);
                        fromList = true;
                    } catch (Exception error) { runOnUiThread(() -> showProblem(error.getMessage() == null ? error.toString() : error.getMessage())); }
                } else entries.add(e);
            }
            final boolean interactive = !fromList;
            runOnUiThread(() -> {
                if (isDestroyed() || (entries.isEmpty() && interactive)) return;
                sessionActive = true;
                if (!interactive) {
                    queue.entries.clear();
                    queue.played.clear();
                    clearPlayback();
                    setPlaylistOpen(true);
                }
                int index = queue.entries.indexOf(before);
                queue.entries.addAll(index < 0 ? queue.entries.size() : index, entries);
                refreshList();
                if (entries.isEmpty()) return;
                if (playFirst || (queue.current == null && pending == null)) request(entries.get(0), interactive, true);
                else replan();
                for (Entry entry : entries) if (entry != pending) inspect(entry);
            });
        }));
    }
    private boolean acceptDrop(DragEvent event) {
        if (event.getLocalState() instanceof Entry) {
            return acceptReorder(event, (Entry) event.getLocalState());
        }
        if (event.getAction() == DragEvent.ACTION_DRAG_STARTED) return event.getClipDescription() != null;
        if (event.getAction() != DragEvent.ACTION_DROP) return true;
        ClipData clip = event.getClipData();
        if (clip == null) return false;
        ArrayList<Uri> uris = new ArrayList<>();
        addClipUris(uris, clip);
        if (uris.isEmpty()) return false;
        DragAndDropPermissions grant = requestDragAndDropPermissions(event);
        if (grant != null) dropPermissions.add(grant);
        float y = event.getY() - listView.getTop();
        boolean inside = playlistPage.getVisibility() == View.VISIBLE;
        int before = inside && y >= 0 && y < listView.getHeight() ? insertionIndex(y) : queue.entries.size();
        addUris(uris, before < queue.entries.size() ? queue.entries.get(before) : null, !inside);
        return true;
    }
    private int insertionIndex(float y) {
        int first = listView.getFirstVisiblePosition();
        for (int i = 0; i < listView.getChildCount(); i++) {
            View child = listView.getChildAt(i);
            if (y < child.getTop() + child.getHeight() / 2f) return first + i;
        }
        return Math.min(first + listView.getChildCount(), queue.entries.size());
    }
    private boolean acceptReorder(DragEvent event, Entry entry) {
        switch (event.getAction()) {
            case DragEvent.ACTION_DRAG_STARTED:
                return playlistPage.isShown();
            case DragEvent.ACTION_DRAG_EXITED:
            case DragEvent.ACTION_DRAG_ENDED:
                listView.getOverlay().remove(playlistInsertion);
                return true;
            case DragEvent.ACTION_DRAG_LOCATION:
            case DragEvent.ACTION_DROP:
                float y = event.getY() - listView.getTop();
                int height = listView.getHeight();
                if (y < 0 || y >= height) {
                    listView.getOverlay().remove(playlistInsertion);
                    return false;
                }
                int before = insertionIndex(y);
                if (event.getAction() == DragEvent.ACTION_DROP) {
                    listView.getOverlay().remove(playlistInsertion);
                    if (queue.moveBefore(entry, before)) {
                        refreshList();
                        replan();
                    }
                } else {
                    int childIndex = before - listView.getFirstVisiblePosition();
                    int count = listView.getChildCount();
                    int line = childIndex < count ? listView.getChildAt(childIndex).getTop()
                            : count > 0 ? listView.getChildAt(count - 1).getBottom() : 0;
                    int thickness = Math.min(dp(2), height);
                    int top = Math.max(0, Math.min(line, height - thickness));
                    playlistInsertion.setBounds(0, top, listView.getWidth(), top + thickness);
                    listView.getOverlay().add(playlistInsertion);
                    if (y < dp(24)) listView.scrollListBy(-dp(10));
                    else if (y > height - dp(24)) listView.scrollListBy(dp(10));
                }
                return true;
            default:
                return true;
        }
    }
    private void cancelLoad() {
        ++generation;
        cancelBankSelection();
        if (cachedHandle != 0) closeSong(cachedHandle);
        cachedHandle = 0; cachedInstall = null; pending = null; waiting = false;
        setSongLoading(false);
    }
    private void replan() {
        if (pending != null && !waiting) cancelLoad();
        if (nearEnd && pending == null) advance(false);
    }
    private void clearPlayback() {
        cancelLoad();
        queue.current = null;
        reportedEntry = null;
        reportedPlaying = false;
        nearEnd = false;
        playRequested = false;
        if (playback != null) playback.clear();
        worker.post(() -> {
            discardAudio();
            if (song != 0) closeSong(song);
            song = 0;
            installed = null;
        });
        info = null; lyricLines = null; lyricHeight = 0; lyric.setVisibility(View.GONE);
        duration = 0; slider.setProgress(0); slider.setEnabled(false);
        shownElapsed = shownRemaining = shownDuration = -2;
        title.setText(""); total.setText("0:00"); clock.setText("0:00 / 0:00");
        meters.names = new String[0]; meters.invalidate();
        refreshCaption();
        for (int i=0; i<transport.getChildCount(); i++) transport.getChildAt(i).setEnabled(false);
    }
    private void removeEntry(Entry entry) {
        int index = queue.entries.indexOf(entry);
        if (index < 0) return;
        queue.entries.remove(index); queue.played.remove(entry);
        if (entry == pending) {
            cancelLoad();
            if (!reportedPlaying) setPlaying(false);
        }
        if (entry == queue.current) {
            clearPlayback();
            if (!queue.entries.isEmpty()) request(queue.entries.get(Math.min(index,queue.entries.size()-1)),false,true);
        } else replan();
        refreshList();
    }
    private void finishTrack() {
        if (queue.current == null || waiting) return;
        nearEnd = false;
        worker.post(withProgress(() -> {
            if (song == 0) return;
            discardAudio();
            seek(song, length(song), null);
            publish();
        }));
        advance(true, true);
    }
    private void advance(boolean ended) {
        advance(ended, false);
    }
    private void advance(boolean ended, boolean explicitEnd) {
        if ((repeat && !explicitEnd) || (waiting && manualLoad)) return;
        if (explicitEnd) playRequested = true;
        if (pending == null) {
            Entry next = queue.next();
            if (next != null) request(next, false, ended);
            else if (ended) setPlaying(false);
        } else if (ended) {
            waiting = true;
            if (cachedInstall != null) activate();
            else setSongLoading(true);
        }
    }
    private void activate() {
        Entry entry = pending;
        Runnable install = cachedInstall;
        pending = null; cachedInstall = null; cachedHandle = 0; waiting = false; nearEnd = false;
        queue.started(entry); refreshList();
        install.run();
        setSongLoading(false);
    }
    private long decode(Entry entry, int token, boolean interactive, boolean probe, AtomicInteger progress) throws IOException {
        File temp = File.createTempFile("song-", ".tmp", getCacheDir());
        try {
            try (InputStream in = getContentResolver().openInputStream(documents.accessible(entry.uri));
                 OutputStream out = new FileOutputStream(temp)) {
                if (in == null) throw new IOException("파일 읽기 실패");
                byte[] buf = new byte[65536];
                long copied = 0;
                int n;
                while ((n = in.read(buf)) != -1) {
                    if (Thread.currentThread().isInterrupted() || (!probe && token != generation))
                        throw new InterruptedIOException();
                    out.write(buf, 0, n);
                    copied += n;
                    if (progress != null && entry.bytes > 0)
                        progress.set((int)Math.min(100, copied * 100.0 / entry.bytes));
                }
            }
            if (progress != null) progress.set(-1);
            BankResolver banks = new BankResolver(entry.uri, token, interactive);
            long handle = openSong(temp.getPath(), (entry.name + "\0").getBytes(StandardCharsets.UTF_8), banks, progress);
            if (banks.newerFormat) throw new IOException(PlaylistDocuments.UPDATE_MESSAGE);
            if (handle == 0) throw new IOException(banks.missing != null ? banks.missing : "지원하지 않거나 손상된 곡입니다.");
            return handle;
        } finally { temp.delete(); }
    }
    private void inspect(Entry entry) {
        probeWorker.execute(() -> {
            try {
                String name; double seconds;
                if (entry.name.toLowerCase(Locale.ROOT).endsWith(".amm")) {
                    try (ParcelFileDescriptor fd = getContentResolver().openFileDescriptor(documents.accessible(entry.uri),"r")) {
                        if (fd == null) return;
                        byte[] bytes = scoreSummary(fd.getFd());
                        if (bytes == null) return;
                        org.json.JSONArray result = new org.json.JSONArray(new String(bytes, StandardCharsets.UTF_8));
                        name = result.getString(0); seconds = result.getDouble(1);
                    }
                } else {
                    long handle = decode(entry,0,false,true,null);
                    try { name = new String(songTitle(handle),StandardCharsets.UTF_8); seconds = frame(handle)[2]; }
                    finally { closeSong(handle); }
                }
                runOnUiThread(() -> {
                    if (isDestroyed() || !queue.entries.contains(entry)) return;
                    entry.title = name; entry.seconds = seconds; rows.notifyDataSetChanged();
                });
            } catch (Exception ignored) { /* 실제 재생 시점에 다시 시도하고 행에 원인을 표시한다. */ }
        });
    }
    private void request(Entry entry, boolean interactive, boolean playNow) {
        request(entry, interactive, playNow, null);
    }
    private void request(Entry entry, boolean interactive, boolean playNow, PlayerSession.Cursor restore) {
        cancelLoad();
        int token = generation;
        pending = entry; waiting = playNow; manualLoad = interactive;
        if (playNow) playRequested = restore == null || restore.playing;
        if (interactive) entry.warning = null;
        AtomicInteger progress = new AtomicInteger(-1);
        songPercent = progress;
        setSongLoading(playNow);
        loader.execute(() -> {
            try {
                long loaded = decode(entry,token,interactive,false,progress);
                String name = entry.name;
                final org.json.JSONObject metadata;
                final org.json.JSONArray lines;
                try {
                    org.json.JSONObject decoded = new org.json.JSONObject(new String(songMetadata(loaded), StandardCharsets.UTF_8));
                    metadata = decoded.getJSONObject("song_info");
                    lines = decoded.getJSONArray("lyric_lines");
                } catch (org.json.JSONException e) { closeSong(loaded); throw new IOException("곡 정보를 읽지 못했습니다.", e); }
                // 실제 재생 및 선행 로딩에서만 복원용 색인을 만든다. 목록 정보 조회는 제외한다.
                PlayerOutput prepared = format;
                setOutput(loaded, prepared.channels, prepared.rate);
                setVolume(loaded, volumePercent);
                prepareCache(loaded, getCacheDir().getAbsolutePath());
                double end = length(loaded);
                if (restore != null && restore.position > 0)
                    seek(loaded, Math.min(end, restore.position), progress);
                runOnUiThread(() -> {
                    if (token != generation) { closeSong(loaded); return; }
                    cachedHandle = loaded;
                    entry.title = new String(songTitle(loaded),StandardCharsets.UTF_8);
                    entry.seconds = frame(loaded)[2]; rows.notifyDataSetChanged();
                    boolean atEnd = restore != null && restore.position >= end;
                    cachedInstall = () -> installAudio(atEnd, () -> {
                        discardAudio();
                        if (song != 0)
                            closeSong(song);
                        song = loaded;
                        installed = entry;
                        rewindRestoredEnd = atEnd;
                        // 곡을 미리 읽는 사이에 장치 설정이 바뀌었을 수도 있다.
                        if (prepared.rate != format.rate || prepared.channels != format.channels) {
                            setOutput(song, format.channels, format.rate);
                            if (restore != null && restore.position > 0)
                                seek(song, Math.min(end, restore.position), null);
                        }
                        setVolume(song, volumePercent);
                        String songName = new String(songTitle(song), StandardCharsets.UTF_8);
                        int count = (int) frame(song)[3];
                        String[] names = new String[count];
                        for (int i = 0; i < count; i++)
                            names[i] = new String(laneName(song, i), StandardCharsets.UTF_8);
                        runOnUiThread(() -> {
                            if (queue.current != entry || isDestroyed()) return;
                            duration = end;
                            meters.names = names;
                            info = metadata;
                            lyricLines = lines;
                            lastLyricFrame = null;
                            shownLyric = -2;
                            lyricHeight = 0;
                            shownRanges = new int[0];
                            lyric.setText("");
                            lyric.setVisibility(View.GONE);
                            title.setText(songName);
                            title.setContentDescription(songName);
                            title.setTooltipText(songName);
                            refreshCaption();
                            open.setIcon(Icon.OPEN);
                            hint(open, lang.tr("곡 열기") + " · " + name);
                            slider.setEnabled(end > 0 && Double.isFinite(end));
                            for (int i = 0; i < transport.getChildCount(); i++)
                                transport.getChildAt(i).setEnabled(true);
                        });
                    });
                    if (waiting) activate();
                });
            } catch (Exception e) {
                runOnUiThread(() -> {
                    if (token != generation) return;
                    boolean nextNow = waiting;
                    pending = null; waiting = false;
                    setSongLoading(false);
                    entry.warning = e.getMessage() == null ? e.toString() : e.getMessage();
                    refreshList();
                    if (interactive) showProblem(entry.warning);
                    else {
                        Entry next = queue.nextAfter(entry);
                        if (next != null && (!repeat || nextNow)) {
                            PlayerSession.Cursor nextCursor = nextNow ? new PlayerSession.Cursor(0, playRequested) : null;
                            request(next, false, nextNow, nextCursor);
                            return;
                        }
                    }
                    if (nextNow && !reportedPlaying) setPlaying(false);
                });
            }
        });
    }
    private void installAudio(boolean atEnd, Runnable install) {
        // 미리 읽기만 하는 곡은 포커스를 가져가지 않는다. 실제 교체 시점에만 시작한다.
        if (atEnd) playRequested = false;
        boolean ready = playRequested && preparePlayback();
        if (!playRequested && playback != null) playback.pause();
        worker.post(withProgress(() -> {
            install.run();
            if (ready && playRequested) playAudio();
            else publish();
        }));
    }
    private void suspendAudio() {
        worker.removeCallbacks(pump);
        if (output != null) output.pause();
        if (playing) resumeDecoder = pauseSong(song);
        playing = false;
    }

    private void pauseAudio() {
        // 일시정지 때는 미출력 PCM과 아직 쓰지 못한 블록 모두 보존한다.
        suspendAudio();
        publish();
    }

    private void discardAudio() {
        // 일시정지한 뒤 위치나 곡을 바꾸면 이전 위치의 잔음이 새 곡 앞에
        // 섞이지 않도록 출력 객체도 교체한다. 단순 재개는 이 경로를 거치지 않는다.
        boolean pausedBuffer = !playing && feed != null;
        suspendAudio();
        if (output != null) output.flush();
        feed = null;
        resumeDecoder = false;
        if (pausedBuffer) releaseOutput();
    }

    private void releaseOutput() {
        if (output != null) {
            output.release();
            output = null;
        }
    }

    private final PlaybackBuffer.Source decoder = new PlaybackBuffer.Source() {
        @Override public int render(float[] block) { return PlayerActivity.render(song, block, repeat); }
        @Override public float[] snapshot() { return frame(song); }
    };

    private PlayerTracks openTracks(PlayerOutput next) {
        return new PlayerTracks(next, next.devices, () -> {
            format = format.withDevices(output.devices());
            runOnUiThread(() -> showProblem("출력 설정을 적용할 수 없습니다."));
        });
    }

    private int writeAudio(float[] pcm, int offset, int count, boolean blocking) {
        return output.write(scratch, pcm, offset, count, blocking);
    }

    private void playAudio() {
        if (!playRequested || song == 0 || playing) return;
        try {
            if (output == null) {
                try { output = openTracks(format); }
                catch (RuntimeException e) {
                    if (format == PlayerOutput.DEFAULT || format.devices.length != 0) throw e;
                    // 저장했던 HDMI 장치 등이 사라졌으면 기본 출력으로 복구한다.
                    output = openTracks(PlayerOutput.DEFAULT);
                    float at = frame(song)[0];
                    rememberOutput(PlayerOutput.DEFAULT);
                    setOutput(song, format.channels, format.rate);
                    seek(song, at, null);
                    runOnUiThread(() -> showProblem("저장한 출력 형식을 사용할 수 없어 기본값으로 연결했습니다."));
                }
                coldOutput = true;
            }
            if (rewindRestoredEnd) {
                seek(song, 0, null);
                rewindRestoredEnd = false;
            }
            // 곡 끝부분을 미리 렌더링한 뒤 일시정지했다면 남은 PCM만 재생한다.
            if (feed == null || resumeDecoder) startSong(song);
            if (feed == null) {
                feed = new PlaybackBuffer(format.channels, format.rate, coldOutput, decoder, this::writeAudio);
                coldOutput = false;
                feed.prime(output.getBufferSizeInFrames());
            }
            if (!playRequested) {
                resumeDecoder = pauseSong(song);
                return;
            }
            output.play();
            playing = true;
            drainDeadline = 0;
            nextUpdate = 0;
            publish(true);
            worker.post(pump);
        } catch (RuntimeException e) {
            audioError(e);
        }
    }

    private void audioError(RuntimeException error) {
        android.util.Log.w("Amigo", "오디오 출력 실패", error);
        if (song != 0) pauseSong(song);
        playing = false;
        feed = null;
        releaseOutput();
        runOnUiThread(() -> {
            setPlaying(false);
            showProblem("오디오 출력 장치를 사용할 수 없습니다.");
        });
        publish();
    }

    private final Runnable pump = new Runnable() {
        public void run() {
            if (!playing) return;
            try {
                output.checkRoutes();
                boolean more = feed.pump(resumed);
                if (!more) output.drain(scratch);
                long now = SystemClock.elapsedRealtime();
                if (!more) {
                    // 마지막 블록이 스피커에 도달하기 전에 다음 곡이 큐를 비우지 않도록 한다.
                    if (drainDeadline == 0) drainDeadline = now + 1000;
                    if (feed.drained(output.getPlaybackHeadPosition()) || now >= drainDeadline) {
                        playing = false;
                        output.stop();
                        feed = null;
                        publish();
                        Entry ended = installed;
                        runOnUiThread(() -> {
                            if (!isDestroyed() && playRequested && queue.current == ended) advance(true);
                        });
                        return;
                    }
                }
                if (now >= nextUpdate) {
                    nextUpdate = now + (resumed ? 32 : 500);
                    publish();
                }
                if (more) worker.post(this);
                else worker.postDelayed(this, 10);
            } catch (RuntimeException e) {
                audioError(e);
            }
        }
    };
    // 오디오 프레임은 매초 수십 번 도착하지만 표시 문자열은 초가 바뀔 때만 만든다.
    private long shownElapsed = -2, shownRemaining = -2, shownDuration = -2;
    private static long clockSecond(double v) {
        return Double.isFinite(v) ? (long) Math.max(0, v) : -1;
    }
    static String time(double v) {
        return formatSecond(clockSecond(v));
    }
    private static String formatSecond(long t) {
        if (t < 0) return "∞";
        return t >= 3600 ? String.format(Locale.ROOT, "%d:%02d:%02d", t / 3600, t / 60 % 60, t % 60)
                         : String.format(Locale.ROOT, "%d:%02d", t / 60, t % 60);
    }
    private void updateLyric(float[] data) {
        lastLyricFrame = data;
        int index = (int) data[data.length - 1];
        int length = 2 * (int) data[data.length - 2];
        int offset = data.length - 2 - length;
        boolean changed = index != shownLyric || shownRanges.length != length;
        for (int i = 0; !changed && i < length; i++)
            changed = shownRanges[i] != (int) data[offset + i];
        if (!changed) return;

        if (shownRanges.length != length) shownRanges = new int[length];
        String text = index < 0 || lyricLines == null ? "" : lyricLines.optString(index);
        // A timed empty cue clears the caption and blocks lookahead across the pause.
        String next = lyricLines == null || (index >= 0 && text.trim().isEmpty())
                ? "" : lyricLines.optString(index + 1);
        if (next.trim().isEmpty()) next = "";
        String separator = text.isEmpty() || next.isEmpty() ? "" : "\n";
        android.text.SpannableString colored = new android.text.SpannableString(text + separator + next);
        if (!next.isEmpty())
            colored.setSpan(new android.text.style.ForegroundColorSpan(tone.muted),
                    text.length() + separator.length(), colored.length(), android.text.Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
        if (!next.isEmpty()) colored.setSpan(new android.text.style.RelativeSizeSpan(0.83f),
            text.length() + separator.length(), colored.length(), android.text.Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
        for (int i = 0; i < length; i += 2) {
            int start = shownRanges[i] = (int) data[offset + i];
            int end = shownRanges[i + 1] = (int) data[offset + i + 1];
            if (start < end && end <= text.length())
                colored.setSpan(new android.text.style.ForegroundColorSpan(tone.accent),
                        start, end, android.text.Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
        }
        lyric.setText(colored);
        if (index != shownLyric) lyric.scrollTo(0, 0);
        // 빈 구절에서는 텍스트만 숨긴다. 첫 가사가 나오기 전에는 공간을 예약하지 않는다.
        if (colored.length() > 0) lyric.setVisibility(View.VISIBLE);
        else lyric.setVisibility(lyricHeight > 0 ? View.INVISIBLE : View.GONE);
        shownLyric = index;
    }
    private void publish() {
        publish(false);
    }
    private void publish(boolean saveNow) {
        if (song == 0)
            return;
        // 가사·파형·세션 저장 위치는 선행 렌더 시점 대신 실제 재생 헤드를 따라간다.
        float[] data = feed == null ? frame(song) : feed.at(output.getPlaybackHeadPosition());
        boolean active = playing;
        Entry source = installed;
        runOnUiThread(() -> {
            if (exiting || queue.current != source || isDestroyed())
                return;
            nearEnd = active && data[2]-data[1] <= 15;
            if (nearEnd && pending == null) advance(false);
            boolean changed = reportedEntry != source || reportedPlaying != active;
            position = data[0];
            reportedEntry = source;
            reportedPlaying = active;
            saveSession(saveNow || changed);
            long now = SystemClock.elapsedRealtime();
            if (playback != null && (changed || saveNow || now >= nextMediaUpdate)) {
                nextMediaUpdate = now + 5000;
                playback.update(source.title.isEmpty() ? source.name : source.title,
                        Float.isFinite(data[2]) ? (long)(data[2] * 1000) : -1,
                        (long)(data[1] * 1000), active);
            }
            if (!resumed) return;
            meters.update(data, active);
            updateLyric(data);
            Icon glyph = active ? Icon.PAUSE : Icon.PLAY;
            if (play.icon() != glyph) {
                play.setIcon(glyph);
                hint(play, active ? "일시정지" : "재생");
            }
            long elapsed = clockSecond(data[1]);
            long remaining = clockSecond(data[2] - data[1]);
            long length = clockSecond(data[2]);
            if (shownElapsed != elapsed || shownRemaining != remaining) {
                shownElapsed = elapsed;
                shownRemaining = remaining;
                clock.setText(formatSecond(elapsed) + " / " + formatSecond(remaining));
            }
            if (shownDuration != length) {
                shownDuration = length;
                total.setText(formatSecond(length));
            }
            if (!dragging)
                slider.setProgress(
                    duration > 0 && Double.isFinite(duration) ? (int) (10000 * position / duration) : 0);
        });
    }
    @Override
    protected void onResume() {
        super.onResume();
        resumed = true;
        worker.post(this::publish);
    }
    @Override
    protected void onPause() {
        saveSession(true);
        resumed = false;
        super.onPause();
    }
    @Override
    protected void onDestroy() {
        playRequested = false;
        if (playback != null) playback.detach(this);
        if (bound) unbindService(connection);
        playback = null;
        cancelLoad();
        for (DragAndDropPermissions grant : dropPermissions) grant.release();
        documentsWorker.shutdownNow(); probeWorker.shutdownNow(); loader.shutdownNow();
        worker.post(() -> {
            playing = false;
            worker.removeCallbacks(pump);
            releaseOutput();
            if (song != 0)
                closeSong(song);
            outputThread.quitSafely();
        });
        super.onDestroy();
    }
}
