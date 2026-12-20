package amigo.instrument;

import android.content.ContentResolver;
import android.database.Cursor;
import android.net.Uri;
import android.provider.DocumentsContract;
import android.provider.OpenableColumns;
import java.io.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import org.json.JSONArray;
import org.json.JSONObject;
import org.json.JSONException;

/** 문서 제공자가 경로를 공개하면 상대 경로로, 그 밖에는 선택 권한이 있는 URI로 저장한다. */
final class PlaylistDocuments {
    // 빌드 번호와 별개인 AML 규격 번호를 읽기와 쓰기에 같이 사용한다.
    private static final int AML_VERSION = 1;
    static final String UPDATE_MESSAGE = "새 버전의 파일입니다. 앱을 업데이트해 주세요.";
    private final ContentResolver resolver;
    PlaylistDocuments(ContentResolver resolver) { this.resolver = resolver; }

    Uri accessible(Uri song) {
        if (!"com.android.externalstorage.documents".equals(song.getAuthority())) return song;
        String id = DocumentsContract.getDocumentId(song);
        for (android.content.UriPermission permission : resolver.getPersistedUriPermissions()) {
            Uri tree = permission.getUri();
            if (!permission.isReadPermission() || !song.getAuthority().equals(tree.getAuthority())
                    || !DocumentsContract.isTreeUri(tree)) continue;
            String root = DocumentsContract.getTreeDocumentId(tree);
            if (id.startsWith(root.endsWith(":") ? root : root + "/"))
                return DocumentsContract.buildDocumentUriUsingTree(tree,id);
        }
        return song;
    }
    PlayerQueue.Entry describe(Uri uri) {
        String name = uri.getLastPathSegment();
        if (name != null) name = name.substring(name.lastIndexOf('/') + 1);
        long size = -1;
        try (Cursor c = resolver.query(accessible(uri), new String[]{OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE}, null, null, null)) {
            if (c != null && c.moveToFirst()) {
                if (!c.isNull(0)) name = c.getString(0);
                if (!c.isNull(1)) size = c.getLong(1);
            }
        } catch (RuntimeException ignored) {}
        return new PlayerQueue.Entry(uri, name == null ? uri.toString() : name, size);
    }
    static boolean isList(String name) { return name.toLowerCase(Locale.ROOT).endsWith(".aml"); }

    static Uri relative(Uri base, String value) throws IOException {
        Uri given = Uri.parse(value);
        if ("content".equals(given.getScheme())) return given;
        if (!"com.android.externalstorage.documents".equals(base.getAuthority()))
            throw new IOException("이 문서 제공자는 상대 경로를 지원하지 않습니다.");
        String id = DocumentsContract.getDocumentId(base);
        int colon = id.indexOf(':');
        if (colon < 0) throw new IOException("문서 위치를 확인할 수 없습니다.");
        Path parent = Paths.get("/", id.substring(colon + 1)).getParent();
        if (parent == null) throw new IOException("상위 폴더를 확인할 수 없습니다.");
        Path target = parent.resolve(value).normalize();
        return DocumentsContract.buildDocumentUri(base.getAuthority(), id.substring(0, colon+1) + target.toString().substring(1));
    }
    private String reference(Uri base, Uri song) {
        if ("com.android.externalstorage.documents".equals(base.getAuthority()) && base.getAuthority().equals(song.getAuthority())) {
            String from = DocumentsContract.getDocumentId(base), to = DocumentsContract.getDocumentId(song);
            int colon = from.indexOf(':');
            if (colon >= 0 && to.startsWith(from.substring(0, colon+1))) {
                Path parent = Paths.get("/", from.substring(colon+1)).getParent();
                if (parent != null) return parent.relativize(Paths.get("/", to.substring(colon+1))).toString();
            }
        }
        return song.toString();
    }
    List<PlayerQueue.Entry> read(Uri uri) throws IOException, JSONException {
        StringBuilder text = new StringBuilder();
        try (InputStream in = resolver.openInputStream(accessible(uri))) {
            if (in == null) throw new IOException("목록을 열 수 없습니다.");
            Reader reader = new InputStreamReader(in, StandardCharsets.UTF_8);
            char[] buf = new char[8192];
            int n;
            while ((n = reader.read(buf)) != -1) text.append(buf, 0, n);
        }
        if (text.length() > 0 && text.charAt(0) == '\ufeff') text.deleteCharAt(0);
        JSONObject manifest = new JSONObject(text.toString());
        Object version = manifest.opt("version");
        if ((version instanceof Integer || version instanceof Long)
                && ((Number) version).longValue() > AML_VERSION)
            throw new IOException(UPDATE_MESSAGE);
        if (!Integer.valueOf(AML_VERSION).equals(version))
            throw new IOException("지원하지 않는 AML 버전입니다.");
        JSONArray array = manifest.getJSONArray("paths");
        List<PlayerQueue.Entry> result = new ArrayList<>(array.length());
        for (int i = 0; i < array.length(); i++) {
            Object value = array.get(i);
            if (!(value instanceof String) || ((String)value).isEmpty() || isList((String)value))
                throw new IOException("목록에는 음악 파일 경로를 입력해 주세요.");
            result.add(describe(relative(uri, (String)value)));
        }
        return result;
    }
    void write(Uri destination, List<PlayerQueue.Entry> entries) throws IOException, JSONException {
        JSONArray array = new JSONArray();
        for (PlayerQueue.Entry e : entries) array.put(reference(destination,e.uri));
        JSONObject manifest = new JSONObject().put("version", AML_VERSION).put("paths", array);
        byte[] bytes = manifest.toString(2).getBytes(StandardCharsets.UTF_8);
        try (OutputStream out = resolver.openOutputStream(destination, "wt")) {
            if (out == null) throw new IOException("목록을 저장할 수 없습니다.");
            out.write(bytes);
        }
    }
}
