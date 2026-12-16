package amigo.instrument;

// Android 장치 없이 출력 큐의 첫 프레임, 부분 쓰기, 마지막 프레임을 검사한다.
// javac -d /tmp/amigo-tests android/src/amigo/instrument/PlaybackBuffer.java tools/tests/PlaybackBufferTest.java
// java -ea -cp /tmp/amigo-tests amigo.instrument.PlaybackBufferTest
public final class PlaybackBufferTest implements PlaybackBuffer.Source, PlaybackBuffer.Sink {
    private final int channels, rate, length, lead, capacity;
    private int rendered, sent;
    private boolean started;

    private PlaybackBufferTest(int channels, int frames, boolean cold, int capacity) {
        this.channels = channels;
        this.rate = frames > 100 ? frames : 48000;
        this.length = frames * channels;
        this.lead = cold ? (rate / 4) * channels : 0;
        this.capacity = capacity * channels;
    }

    @Override public int render(float[] pcm) {
        int count = Math.min(PlaybackBuffer.BLOCK * channels, length - rendered);
        for (int i = 0; i < count; i++) pcm[i] = ++rendered;
        return count;
    }

    @Override public float[] snapshot() {
        return new float[]{rendered / channels};
    }

    @Override public int write(float[] pcm, int offset, int length, boolean blocking) {
        assert blocking == started;
        // 장치가 임의의 프레임 경계에서 쓰기를 끊어도 순서와 좌우 채널을 보존한다.
        int n = Math.min(length, started ? 137 * channels : capacity - sent);
        for (int i = 0; i < n; ++i) {
            int sample = sent++ - lead;
            int expected = sample < 0 || sample >= this.length ? 0 : sample + 1;
            assert pcm[offset + i] == expected : "sample " + sample;
        }
        return n;
    }

    private void check() {
        PlaybackBuffer buffer = new PlaybackBuffer(channels, rate, lead != 0, this, this);
        buffer.prime(capacity / channels);
        assert sent == capacity;
        assert buffer.at(0)[0] == 0;
        if (lead >= capacity) {
            // 출력 큐가 무음보다 짧아도 첫 음은 준비되고 재생 위치는 그대로여야 한다.
            assert rendered == Math.min(length, PlaybackBuffer.BLOCK * channels);
            assert buffer.at(capacity / channels)[0] == 0;
        }
        started = true;
        while (buffer.pump(true)) {
            int head = (sent - capacity) / channels;
            assert buffer.at(head)[0] <= Math.max(0, head - lead / channels);
        }
        int end = (length + lead) / channels;
        assert sent == Math.max(capacity, length + lead);
        assert !buffer.drained(end - 1);
        assert buffer.drained(end);
    }

    public static void main(String[] args) {
        for (int channels : new int[]{1, 2, 4, 6, 8}) {
            for (boolean cold : new boolean[]{false, true}) {
                new PlaybackBufferTest(channels, 48000, cold, 8192).check();
                new PlaybackBufferTest(channels, 44100, cold, 4360).check();
                new PlaybackBufferTest(channels, 96000, cold, 237).check();
                new PlaybackBufferTest(channels, 93, cold, 8192).check();
                new PlaybackBufferTest(channels, 93, cold, 16384).check();
            }
        }
        java.nio.ByteBuffer scratch = java.nio.ByteBuffer.allocateDirect(32);
        for (int bytes = 1; bytes <= 4; bytes++) {
            PlaybackBuffer.encode(scratch, new float[]{-2, -1, 0, 1, 2}, 1, 3, bytes);
            assert scratch.remaining() == 3 * bytes;
            assert scratch.get(bytes - 1) == (bytes == 1 ? 0 : -128);
            assert scratch.get(2 * bytes - 1) == (bytes == 1 ? -128 : 0);
            assert scratch.get(3 * bytes - 1) == (bytes == 1 ? -1 : 127);
        }
        System.out.println("50 playback buffer checks and 4 PCM formats passed");
    }
}
