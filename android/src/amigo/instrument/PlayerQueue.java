package amigo.instrument;

import android.net.Uri;
import java.util.ArrayList;
import java.util.HashSet;

/** 한 파일을 여러 번 넣어도 재생과 경고 상태는 각 행에 귀속된다. UI 스레드에서 사용한다. */
final class PlayerQueue {
    static final class Entry {
        final Uri uri;
        final String name;
        final long bytes;
        String title = "", warning;
        double seconds = -1;
        Entry(Uri uri, String name, long bytes) {
            this.uri = uri;
            this.name = name;
            this.bytes = bytes;
        }
    }
    final ArrayList<Entry> entries = new ArrayList<>();
    final HashSet<Entry> played = new HashSet<>();
    Entry current;
    boolean repeatAll, shuffle;

    void started(Entry entry) {
        current = entry;
        played.add(entry);
    }
    boolean moveBefore(Entry entry, int before) {
        int from = entries.indexOf(entry);
        if (from < 0) return false;
        int to = before > from ? before - 1 : before;
        if (from == to) return false;
        entries.remove(from);
        entries.add(to, entry);
        return true;
    }
    Entry next() { return nextAfter(current); }
    Entry nextAfter(Entry after) {
        if (!shuffle) {
            int start = entries.indexOf(after) + 1;
            for (int i = start; i < entries.size(); ++i)
                if (entries.get(i).warning == null) return entries.get(i);
            if (repeatAll)
                for (Entry entry : entries) if (entry.warning == null) return entry;
            return null;
        }
        ArrayList<Entry> candidates = new ArrayList<>();
        for (Entry e : entries) if (e.warning == null && !played.contains(e)) candidates.add(e);
        if (candidates.isEmpty() && repeatAll) {
            played.clear();
            for (Entry e : entries) if (e.warning == null) candidates.add(e);
            if (candidates.size() > 1) candidates.remove(current);
        }
        return candidates.isEmpty() ? null : candidates.get(java.util.concurrent.ThreadLocalRandom.current().nextInt(candidates.size()));
    }
}
