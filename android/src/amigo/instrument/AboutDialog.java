package amigo.instrument;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Intent;
import android.net.Uri;
import android.webkit.*;
import android.widget.Toast;
import java.io.*;
import java.util.zip.ZipEntry;
import java.util.zip.ZipInputStream;

/** 외부 링크는 시스템 브라우저에 넘기고, 고지 원문은 APK에서만 가져온다. */
final class AboutDialog {
    private static final String ORIGIN = "amigo-about.local";
    private AboutDialog() {}

    static void show(Activity activity, String app, Languages lang) {
        WebView page = new WebView(activity);
        page.getSettings().setJavaScriptEnabled(true);
        page.getSettings().setAllowFileAccess(false);
        page.getSettings().setAllowContentAccess(false);
        page.setWebViewClient(new WebViewClient() {
            @Override public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest req) {
                Uri uri = req.getUrl();
                if (ORIGIN.equals(uri.getHost())) return false;
                boolean mail = "mailto".equals(uri.getScheme());
                if (!req.isForMainFrame() || !(mail || "https".equals(uri.getScheme())
                        || "http".equals(uri.getScheme()))) return true;
                String address = mail ? uri.getSchemeSpecificPart() : uri.toString();
                try {
                    activity.getSystemService(ClipboardManager.class)
                        .setPrimaryClip(ClipData.newPlainText("주소", address));
                } catch (SecurityException e) {
                    Toast.makeText(activity, "주소를 복사하지 못했습니다.", Toast.LENGTH_SHORT).show();
                }
                try {
                    activity.startActivity(new Intent(mail ? Intent.ACTION_SENDTO : Intent.ACTION_VIEW, uri));
                } catch (ActivityNotFoundException e) {
                    Toast.makeText(activity, mail ? "메일 앱을 찾을 수 없습니다." :
                        "링크를 열 브라우저가 없습니다.", Toast.LENGTH_SHORT).show();
                }
                return true;
            }
            @Override public WebResourceResponse shouldInterceptRequest(WebView view, WebResourceRequest req) {
                Uri uri = req.getUrl();
                String path = uri.getPath();
                try {
                    if (!ORIGIN.equals(uri.getHost()) || path == null || path.contains("..")) throw new IOException();
                    if (path.startsWith("/about/notices/")) {
                        String entry = path.substring("/about/notices/".length());
                        ZipInputStream zip = new ZipInputStream(activity.getAssets().open("about/notices.zip"));
                        try {
                            ZipEntry next;
                            while ((next = zip.getNextEntry()) != null) {
                                if (entry.equals(next.getName())) {
                                    return new WebResourceResponse(entry.endsWith(".json") ? "application/json" : "text/plain", "UTF-8", zip);
                                }
                            }
                        } catch (IOException e) { zip.close(); throw e; }
                        zip.close();
                        throw new FileNotFoundException(entry);
                    }
                    String type = path.endsWith(".js") ? "text/javascript" : path.endsWith(".json") ? "application/json" :
                        path.endsWith(".css") ? "text/css" : path.endsWith(".svg") ? "image/svg+xml" : "text/html";
                    return new WebResourceResponse(type, "UTF-8", activity.getAssets().open(path.substring(1)));
                } catch (IOException e) {
                    return new WebResourceResponse("text/plain","UTF-8",404,"Unavailable",null,new ByteArrayInputStream(new byte[0]));
                }
            }
        });
        String version;
        try { version = activity.getPackageManager().getPackageInfo(activity.getPackageName(), 0).versionName; }
        catch (android.content.pm.PackageManager.NameNotFoundException e) { throw new IllegalStateException(e); }
        android.util.TypedValue light = new android.util.TypedValue();
        activity.getTheme().resolveAttribute(android.R.attr.isLightTheme, light, true);
        page.loadUrl("https://" + ORIGIN + "/about/index.html?native=1&lang=" + lang.code() + "&app=" + app + "&tone=" + (light.data == 0 ? "dark" : "light") + "&version=" + Uri.encode(version));
        AlertDialog dialog = new AlertDialog.Builder(activity).setTitle(lang.tr("앱 정보")).setView(page)
            .setPositiveButton(lang.tr("닫기"), null).create();
        dialog.setOnDismissListener(d -> page.destroy());
        dialog.show();
    }
}
