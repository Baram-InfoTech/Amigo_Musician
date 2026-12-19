package amigo.instrument;

import java.util.ArrayDeque;

/** 오디오 스레드 전용. 출력 장치에 넘긴 위치와 실제 재생된 위치를 구분한다. */
final class PlaybackBuffer {
    static final int BLOCK = 512;
    static final int CAPACITY = 16 * BLOCK;
    private static final float[] SILENCE = new float[BLOCK * 8];

    interface Source {
        int render(float[] pcm);
        float[] snapshot();
    }
    interface Sink {
        int write(float[] pcm, int offset, int length, boolean blocking);
    }

    private static final class Marker {
        final int position;
        final float[] data;
        Marker(int position, float[] data) { this.position = position; this.data = data; }
    }
    private final ArrayDeque<Marker> markers = new ArrayDeque<>();
    private final float[] pcm;
    private final Source source;
    private final Sink sink;
    private final int channels;
    private int offset, limit, submitted, nextMarker, lead;
    private float[] heard;
    private boolean ended;

    PlaybackBuffer(int channels, int rate, boolean cold, Source source, Sink sink) {
        this.channels = channels;
        this.pcm = new float[BLOCK * channels];
        this.source = source;
        this.sink = sink;
        // 새 출력 경로가 깨어나는 첫 250ms 동안은 곡의 시작 위치를 유지한다.
        // 같은 장치에서 곡을 넘기거나 탐색·재개할 때는 이 구간을 추가하지 않는다.
        lead = cold ? rate / 4 : 0;
        heard = source.snapshot();
    }

    // Android PCM은 8비트만 무부호다. 24비트는 패딩 없이 3바이트씩 쓴다.
    static void encode(java.nio.ByteBuffer dest, float[] pcm, int offset, int count, int bytes) {
        dest.clear();
        long scale = 1L << (8 * bytes - 1);
        for (int i = offset; i < offset + count; i++) {
            long value = Math.max(-scale, Math.min(scale - 1, Math.round((double) pcm[i] * scale)));
            if (bytes == 1) value += 128;
            for (int n = 0; n < bytes; n++) dest.put((byte)(value >> (8 * n)));
        }
        dest.flip();
    }

    void prime(int capacity) {
        // 정지 상태에서는 출력 큐가 비워지지 않으므로 절대 쓰기를 기다리지 않는다.
        while (submitted < capacity && !ended) {
            if (!writeBlock(false, true)) break;
        }
        // 짧은 효과음도 장치의 시작 임계량을 채운다. 끝 위치는 음악 길이로 유지한다.
        if (ended && submitted < capacity) {
            int remaining = (capacity - submitted) * channels;
            while (remaining > 0) {
                int count = Math.min(remaining, BLOCK * channels);
                int n = sink.write(SILENCE, 0, count, false);
                if (n < 0) throw new IllegalStateException("AudioTrack.write: " + n);
                if (n < count) break;
                remaining -= n;
            }
        }
    }

    boolean pump(boolean visible) {
        writeBlock(true, visible);
        return !ended;
    }

    private boolean writeBlock(boolean blocking, boolean visible) {
        if (ended) return false;
        if (offset == limit) {
            offset = 0;
            // 장치 큐 전체가 준비 무음으로 채워져도 재생 전에 첫 음악 블록을 준비한다.
            limit = source.render(pcm);
            if (limit == 0) {
                ended = true;
                return false;
            }
        }
        // 일부만 수락한 장치에서는 같은 PCM의 남은 부분부터 이어 쓴다.
        int count = lead > 0 ? Math.min(lead, BLOCK) * channels : limit - offset;
        int n = lead > 0 ? sink.write(SILENCE, 0, count, blocking)
                         : sink.write(pcm, offset, count, blocking);
        if (n < 0 || (n == 0 && blocking) || n % channels != 0)
            throw new IllegalStateException("AudioTrack.write: " + n);
        submitted += n / channels;
        if (lead > 0) {
            lead -= n / channels;
            return n == count;
        }
        offset += n;
        if (offset == limit && submitted - nextMarker >= 0) {
            markers.addLast(new Marker(submitted, source.snapshot()));
            nextMarker = submitted + (visible ? 3 : 20) * BLOCK;
        }
        return offset == limit;
    }

    // AudioTrack의 32비트 카운터가 한 바퀴 돌아도 짧은 큐 안의 차이는 유효하다.
    boolean drained(int head) { return ended && head - submitted >= 0; }

    float[] at(int head) {
        while (!markers.isEmpty() && head - markers.getFirst().position >= 0)
            heard = markers.removeFirst().data;
        return heard;
    }
}
