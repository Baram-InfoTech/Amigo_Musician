package amigo.instrument;

import android.app.Activity;
import android.content.ClipData;
import android.content.Intent;
import android.database.Cursor;
import android.net.Uri;
import android.provider.OpenableColumns;
import android.view.DragAndDropPermissions;
import android.view.DragEvent;
import android.webkit.WebResourceResponse;
import android.webkit.WebView;
import org.json.JSONObject;
import java.io.*;
import java.util.*;
import java.util.concurrent.*;
import java.util.concurrent.atomic.AtomicInteger;

/** SAF와 드래그가 위임한 URI만 WebView에서 한 번 읽을 수 있게 한다. */
final class InstrumentImports {
    private final Activity activity;
    private final WebView web;
    private final Map<String,Entry> available = new ConcurrentHashMap<>();
    private final List<String> waiting = new ArrayList<>();
    private final ExecutorService metadata = Executors.newSingleThreadExecutor();
    private boolean ready, closed;

    private static final class Entry {
        final Uri uri;
        final Runnable release;
        Entry(Uri uri, Runnable release) { this.uri=uri; this.release=release; }
    }

    InstrumentImports(Activity activity, WebView web) {
        this.activity=activity;
        this.web=web;
        web.setOnDragListener((view,event)->{
            switch (event.getAction()) {
                case DragEvent.ACTION_DRAG_STARTED:
                    return event.getClipDescription()!=null;
                case DragEvent.ACTION_DROP:
                    ClipData clip=event.getClipData();
                    if (clip==null) return false;
                    List<Uri> uris=new ArrayList<>();
                    for (int i=0;i<clip.getItemCount();i++) {
                        Uri uri=clip.getItemAt(i).getUri();
                        if (isContent(uri)) uris.add(uri);
                    }
                    if (uris.isEmpty()) return false;
                    DragAndDropPermissions grant=activity.requestDragAndDropPermissions(event);
                    AtomicInteger remaining=new AtomicInteger(uris.size());
                    String mime=clip.getDescription().getMimeType(0);
                    for (Uri uri:uris) enqueue(uri,mime,()->{
                        if (remaining.decrementAndGet()==0 && grant!=null) activity.runOnUiThread(grant::release);
                    });
                    return true;
                default: return true;
            }
        });
    }

    private static boolean isContent(Uri uri) { return uri!=null && "content".equals(uri.getScheme()); }

    void receive(Intent intent) {
        if (intent!=null && Intent.ACTION_VIEW.equals(intent.getAction()) && isContent(intent.getData()))
            enqueue(intent.getData(),intent.getType(),()->{});
    }

    private void enqueue(Uri uri,String hint,Runnable release) {
        String token=UUID.randomUUID().toString().replace("-","");
        available.put(token,new Entry(uri,release));
        metadata.execute(()->{
            String name=uri.getLastPathSegment(), type=hint;
            try {
                String resolved=activity.getContentResolver().getType(uri);
                if (resolved!=null && (type==null || !"application/octet-stream".equals(resolved))) type=resolved;
            } catch (RuntimeException ignored) { /* 인텐트 또는 드롭의 MIME을 사용한다. */ }
            try (Cursor row=activity.getContentResolver().query(uri,new String[]{OpenableColumns.DISPLAY_NAME},null,null,null)) {
                if (row!=null && row.moveToFirst() && !row.isNull(0)) name=row.getString(0);
            } catch (RuntimeException ignored) { /* 일부 제공자는 표시 이름을 생략한다. */ }
            String script="window.queueInstrumentFile("+JSONObject.quote(token)+","+
                JSONObject.quote(name==null?"파일":name)+","+JSONObject.quote(type==null?"":type)+")";
            activity.runOnUiThread(()->{
                if (closed) return;
                if (ready) web.evaluateJavascript(script,null); else waiting.add(script);
            });
        });
    }

    void pageReady() {
        ready=true;
        for (String script:waiting) web.evaluateJavascript(script,null);
        waiting.clear();
    }

    WebResourceResponse read(String token) throws IOException {
        Entry entry=available.remove(token);
        if (entry==null) throw new FileNotFoundException();
        try {
            InputStream in=activity.getContentResolver().openInputStream(entry.uri);
            if (in==null) throw new FileNotFoundException();
            return new WebResourceResponse("application/octet-stream",null,200,"OK",
                Collections.singletonMap("Cache-Control","no-store"),new FilterInputStream(in) {
                    private boolean released;
                    @Override public synchronized void close() throws IOException {
                        if (!released) {released=true; try {super.close();} finally {entry.release.run();}}
                    }
                });
        } catch (IOException | RuntimeException e) {entry.release.run(); throw new IOException(e);}
    }

    void close() {
        closed=true;
        metadata.shutdownNow();
        for (String token:available.keySet()) {
            Entry entry=available.remove(token);
            if (entry!=null) entry.release.run();
        }
        waiting.clear();
    }
}
