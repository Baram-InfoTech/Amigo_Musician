package amigo.instrument;

import android.app.*;
import android.content.*;
import android.media.*;
import android.media.session.MediaSession;
import android.media.session.PlaybackState;
import android.os.*;

/** 화면의 표시 여부와 독립적으로 재생 중인 세션과 오디오 포커스를 관리한다. */
public final class PlaybackService extends Service {
    private static final String CHANNEL = "amigo.playback";
    private static final int NOTIFICATION = 1;
    private static final long ACTIONS = PlaybackState.ACTION_PLAY | PlaybackState.ACTION_PAUSE
            | PlaybackState.ACTION_PLAY_PAUSE | PlaybackState.ACTION_REWIND | PlaybackState.ACTION_FAST_FORWARD;

    // 앱 버튼, Android 13 이상 미디어 세션, 구버전 알림이 같은 명령을 사용한다.
    enum Command {
        START("처음으로", R.drawable.media_start),
        BACK("뒤로", R.drawable.media_back),
        PLAY("재생", android.R.drawable.ic_media_play),
        PAUSE("일시정지", android.R.drawable.ic_media_pause),
        FORWARD("앞으로", R.drawable.media_forward),
        END("끝으로 가기", R.drawable.media_end),
        EXIT("플레이어 종료", R.drawable.media_exit);

        final String label;
        final int icon;
        Command(String label, int icon) { this.label = label; this.icon = icon; }

        static Command[] buttons(boolean playing) {
            // 시스템은 최대 다섯 칸이다. 앞 세 칸은 축소 보기에서도 유지한다.
            return new Command[]{BACK, playing ? PAUSE : PLAY, FORWARD, playing ? END : START, EXIT};
        }
    }
    interface Controls {
        void setPlaying(boolean play);
        void transport(Command command);
        void seekToMillis(long millis);
    }
    final class LocalBinder extends Binder {
        PlaybackService service() { return PlaybackService.this; }
    }
    private final LocalBinder binder = new LocalBinder();
    private MediaSession session;
    private PendingIntent open;
    private PowerManager.WakeLock wake;
    private AudioManager audio;
    private AudioFocusRequest focus;
    private Controls controls;
    private String title = "";
    private boolean foreground, focused, resumeOnGain, publishedPlaying;
    private Languages lang;
    private String publishedLanguage;
    private long publishedDuration;
    private final BroadcastReceiver unplug = new BroadcastReceiver() {
        @Override public void onReceive(Context context, Intent intent) {
            if (AudioManager.ACTION_AUDIO_BECOMING_NOISY.equals(intent.getAction())) control(false);
        }
    };

    @Override public void onCreate() {
        super.onCreate();
        lang = Languages.player(this);
        getSystemService(NotificationManager.class).createNotificationChannel(
                new NotificationChannel(CHANNEL, lang.tr("아미고 플레이어"), NotificationManager.IMPORTANCE_LOW));
        wake = getSystemService(PowerManager.class).newWakeLock(
                PowerManager.PARTIAL_WAKE_LOCK, "amigo:playback");
        audio = getSystemService(AudioManager.class);
        focus = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
                .setAudioAttributes(new AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA)
                        .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC).build())
                .setOnAudioFocusChangeListener(this::focusChanged)
                .setWillPauseWhenDucked(true).build();
        open = PendingIntent.getActivity(this, 0, new Intent(this, PlayerActivity.class)
                .setAction(Intent.ACTION_MAIN), PendingIntent.FLAG_IMMUTABLE);
        session = new MediaSession(this, "Amigo Player");
        session.setSessionActivity(open);
        session.setCallback(new MediaSession.Callback() {
            @Override public void onPlay() { control(true); }
            @Override public void onPause() { control(false); }
            @Override public void onStop() { control(false); }
            @Override public void onRewind() { dispatch(Command.BACK); }
            @Override public void onFastForward() { dispatch(Command.FORWARD); }
            @Override public void onSkipToPrevious() { dispatch(Command.START); }
            @Override public void onSkipToNext() { dispatch(Command.END); }
            @Override public void onSeekTo(long pos) {
                if (controls != null && publishedDuration > 0) controls.seekToMillis(pos);
            }
            @Override public void onCustomAction(String action, Bundle extras) { dispatch(action); }
        });
    }

    @Override public IBinder onBind(Intent intent) { return binder; }
    @Override public int onStartCommand(Intent intent, int flags, int startId) {
        String action = intent == null ? null : intent.getAction();
        if (action != null) {
            dispatch(action);
            if (!foreground) stopSelf(startId);
        }
        return START_NOT_STICKY;
    }

    void attach(Controls target) { controls = target; }
    void detach(Controls target) {
        if (controls != target) return;
        controls = null;
        clear();
    }

    private void control(boolean play) {
        dispatch(play ? Command.PLAY : Command.PAUSE);
    }
    private void dispatch(String action) {
        for (Command command : Command.values()) {
            if (command.name().equals(action)) {
                dispatch(command);
                return;
            }
        }
    }
    private void dispatch(Command command) {
        if (command == Command.PLAY || command == Command.PAUSE || command == Command.EXIT)
            resumeOnGain = false;
        if (controls != null) controls.transport(command);
    }
    private void focusChanged(int change) {
        if (!focused || controls == null) return;
        if (change == AudioManager.AUDIOFOCUS_GAIN) {
            if (resumeOnGain) control(true);
        } else if (change == AudioManager.AUDIOFOCUS_LOSS) {
            control(false);
        } else if (foreground) {
            resumeOnGain = true;
            controls.setPlaying(false);
        }
    }

    // 재생 요청 시에만 승격한다. 다음 곡 준비 중에는 기존 서비스를 그대로 사용한다.
    boolean begin() {
        resumeOnGain = false;
        if (foreground) return true;
        try {
            startForegroundService(new Intent(this, PlaybackService.class));
            startForeground(NOTIFICATION, notification(true));
            registerReceiver(unplug, new IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY));
            foreground = true;
            wake.acquire();
            if (!focused) focused = audio.requestAudioFocus(focus) == AudioManager.AUDIOFOCUS_REQUEST_GRANTED;
            if (focused) return true;
        } catch (IllegalStateException | SecurityException denied) {
            android.util.Log.w("Amigo", "재생 서비스 시작 실패", denied);
        }
        if (foreground) pause();
        else stopSelf();
        stopForeground(STOP_FOREGROUND_REMOVE);
        return false;
    }

    void pause() {
        if (!resumeOnGain && focused) {
            focused = false;
            audio.abandonAudioFocusRequest(focus);
        }
        if (!foreground) return;
        foreground = false;
        unregisterReceiver(unplug);
        if (wake.isHeld()) wake.release();
        stopForeground(STOP_FOREGROUND_DETACH);
        stopSelf();
    }

    void clear() {
        resumeOnGain = false;
        pause();
        session.setActive(false);
        getSystemService(NotificationManager.class).cancel(NOTIFICATION);
        title = "";
    }

    void update(String name, long duration, long position, boolean playing) {
        boolean changed = !lang.code().equals(publishedLanguage) || !session.isActive() || !name.equals(title)
                || publishedDuration != duration || publishedPlaying != playing;
        publishedLanguage = lang.code();
        publishedPlaying = playing;
        publishedDuration = duration;
        title = name;
        if (changed) {
            MediaMetadata.Builder metadata = new MediaMetadata.Builder()
                    .putString(MediaMetadata.METADATA_KEY_TITLE, name)
                    .putString(MediaMetadata.METADATA_KEY_ARTIST, lang.tr("아미고 플레이어"));
            if (duration > 0) metadata.putLong(MediaMetadata.METADATA_KEY_DURATION, duration);
            session.setMetadata(metadata.build());
        }
        PlaybackState.Builder state = new PlaybackState.Builder()
                .setActions(duration > 0 ? ACTIONS | PlaybackState.ACTION_SEEK_TO : ACTIONS)
                .setState(playing ? PlaybackState.STATE_PLAYING : PlaybackState.STATE_PAUSED,
                        position, playing ? 1f : 0f);
        // 재생/일시정지는 시스템이 그린다. 나머지 네 칸을 순서대로 채운다.
        for (Command command : Command.buttons(playing)) {
            if (command != Command.PLAY && command != Command.PAUSE)
                state.addCustomAction(command.name(), lang.tr(command.label), command.icon);
        }
        session.setPlaybackState(state.build());
        session.setActive(true);
        if (changed) getSystemService(NotificationManager.class).notify(NOTIFICATION, notification(playing));
    }

    private Notification notification(boolean active) {
        Notification.Builder builder = new Notification.Builder(this, CHANNEL)
                .setSmallIcon(android.R.drawable.ic_media_play)
                .setContentTitle(title.isEmpty() ? lang.tr("아미고 플레이어") : title)
                .setContentIntent(open).setOnlyAlertOnce(true).setShowWhen(false)
                .setCategory(Notification.CATEGORY_TRANSPORT).setOngoing(active);
        for (Command command : Command.buttons(active)) {
            PendingIntent intent = PendingIntent.getService(this, 0, new Intent(this, PlaybackService.class)
                    .setAction(command.name()), PendingIntent.FLAG_IMMUTABLE);
            builder.addAction(new Notification.Action.Builder(
                    android.graphics.drawable.Icon.createWithResource(this, command.icon),
                    lang.tr(command.label), intent).build());
        }
        return builder.setStyle(new Notification.MediaStyle().setMediaSession(session.getSessionToken())
                .setShowActionsInCompactView(0, 1, 2)).build();
    }

    @Override public void onDestroy() {
        clear();
        session.release();
        super.onDestroy();
    }
}
