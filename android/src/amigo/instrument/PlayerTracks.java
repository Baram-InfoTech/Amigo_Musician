package amigo.instrument;

import android.media.AudioDeviceInfo;
import android.media.AudioTrack;
import android.os.SystemClock;
import java.nio.ByteBuffer;
import java.util.ArrayList;

/** 재생 스레드 전용. 기준 장치가 실제로 받아들인 PCM만 나머지 출력에도 보낸다. */
final class PlayerTracks {
    private final PlayerOutput format;
    private final ArrayList<Port> ports = new ArrayList<>();
    private final Runnable warning;
    private long nextCheck, routeDeadline;

    private static final class Port {
        final AudioTrack track;
        final AudioDeviceInfo device;
        final float[] pending;
        int used;
        boolean ready;

        Port(AudioTrack track, AudioDeviceInfo device, int capacity) {
            this.track = track;
            this.device = device;
            this.pending = new float[capacity];
        }
    }

    PlayerTracks(PlayerOutput format, AudioDeviceInfo[] devices, Runnable warning) {
        this.format = format;
        this.warning = warning;
        try {
            for (int i = 0; i < Math.max(1, devices.length); i++) {
                AudioDeviceInfo device = devices.length == 0 ? null : devices[i];
                Port p = new Port(format.openTrack(), device, i == 0 ? 0 : PlaybackBuffer.BLOCK * 4 * format.channels);
                ports.add(p);
                if (device != null) {
                    if (!p.track.setPreferredDevice(device)) throw new IllegalStateException("Audio route rejected");
                    // 기기가 같은 스피커로 합쳐 버리더라도 실제 경로가 확인될 때까지 소리를 중복 출력하지 않는다.
                    p.track.setVolume(0);
                }
            }
        } catch (RuntimeException e) {
            release();
            throw e;
        }
    }

    AudioDeviceInfo[] devices() {
        if (ports.get(0).device == null) return new AudioDeviceInfo[0];
        AudioDeviceInfo[] result = new AudioDeviceInfo[ports.size()];
        for (int i = 0; i < result.length; i++) result[i] = ports.get(i).device;
        return result;
    }

    AudioDeviceInfo getRoutedDevice() { return ports.get(0).track.getRoutedDevice(); }
    int getPlaybackHeadPosition() { return ports.get(0).track.getPlaybackHeadPosition(); }
    int getBufferSizeInFrames() {
        int size = Integer.MAX_VALUE;
        for (Port p : ports) size = Math.min(size, p.track.getBufferSizeInFrames());
        return size;
    }
    void play() {
        for (Port p : ports) {
            if (p.device != null) {
                p.ready = false;
                p.track.setVolume(0);
            }
            p.track.play();
        }
        routeDeadline = SystemClock.elapsedRealtime() + 180;
        nextCheck = 0;
        checkRoutes();
    }
    void pause() { for (Port p : ports) p.track.pause(); }
    void flush() { for (Port p : ports) { p.track.flush(); p.used = 0; } }
    void stop() { for (Port p : ports) { p.track.stop(); p.used = 0; } }
    void release() {
        for (Port p : ports) p.track.release();
        ports.clear();
    }

    // setPreferredDevice의 성공만으로는 실제 라우팅을 보장할 수 없다.
    void checkRoutes() {
        if (ports.get(0).device == null) return;
        long now = SystemClock.elapsedRealtime();
        if (now < nextCheck) return;
        nextCheck = now + 50;
        for (int i = ports.size()-1; i >= 0; i--) {
            Port p = ports.get(i);
            AudioDeviceInfo routed = p.track.getRoutedDevice();
            if (routed != null && routed.getId() == p.device.getId()) {
                if (!p.ready) p.track.setVolume(1);
                p.ready = true;
            } else if (p.ready || now >= routeDeadline) {
                if (ports.size() == 1) throw new IllegalStateException("Selected audio device unavailable");
                remove(i);
            }
        }
    }

    private void remove(int index) {
        ports.remove(index).track.release();
        warning.run();
    }

    int write(ByteBuffer scratch, float[] pcm, int offset, int count, boolean blocking) {
        int n;
        while (true) {
            Port first = ports.get(0);
            // 기준 장치가 분리되면 다음 출력에 남아 있던 프레임부터 이어서 쓴다.
            while (first.used > 0) {
                drain(first, scratch, blocking);
                if (!blocking && first.used > 0) return 0;
            }
            n = format.write(first.track, scratch, pcm, offset, count,
                    blocking ? AudioTrack.WRITE_BLOCKING : AudioTrack.WRITE_NON_BLOCKING);
            if (n >= 0 || ports.size() == 1) break;
            remove(0);
        }
        if (n <= 0) return n;
        for (int i = ports.size()-1; i > 0; i--) {
            Port p = ports.get(i);
            // 느린 보조 장치가 기준 장치를 멈추지 않게 한다. 부분 쓰기의 나머지는
            // 다음 블록 앞에서 재시도하고, 오랫동안 받지 못한 장치만 분리한다.
            try {
                drain(p, scratch, false);
                if (p.used + n > p.pending.length) throw new IllegalStateException("Audio output stalled");
                System.arraycopy(pcm, offset, p.pending, p.used, n);
                p.used += n;
                drain(p, scratch, false);
            } catch (RuntimeException e) {
                remove(i);
            }
        }
        return n;
    }

    private void drain(Port p, ByteBuffer scratch, boolean blocking) {
        if (p.used == 0) return;
        int count = Math.min(p.used, PlaybackBuffer.BLOCK * format.channels);
        int sent = format.write(p.track, scratch, p.pending, 0, count,
                blocking ? AudioTrack.WRITE_BLOCKING : AudioTrack.WRITE_NON_BLOCKING);
        if (sent < 0 || (blocking && sent == 0) || sent % format.channels != 0) throw new IllegalStateException("AudioTrack.write: " + sent);
        p.used -= sent;
        if (sent > 0 && p.used > 0) System.arraycopy(p.pending, sent, p.pending, 0, p.used);
    }
    void drain(ByteBuffer scratch) {
        for (int i = ports.size()-1; i >= 0; i--) {
            try { drain(ports.get(i), scratch, false); }
            catch (RuntimeException e) {
                if (ports.size() == 1) throw e;
                remove(i);
            }
        }
    }
}
