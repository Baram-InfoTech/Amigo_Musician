package amigo.instrument;

import android.app.Activity;
import android.os.Bundle;
import android.os.Build;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.content.Intent;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.net.Uri;
import android.webkit.*;
import org.json.JSONObject;
import java.io.*;
import java.net.*;
import java.util.UUID;
import java.util.concurrent.*;

public final class InstrumentActivity extends Activity {
    private WebView web;
    private InstrumentImports imports;
    private ValueCallback<Uri[]> bankPicker;
    private boolean playing;
    private volatile boolean resumed;
    private final ExecutorService writer = Executors.newSingleThreadExecutor();
    private Socket socket;
    private PrintWriter output;
    private volatile long generation;
    private volatile boolean livePads;
    private static String readFrame(BufferedReader reader, int max) throws IOException {
        StringBuilder frame = new StringBuilder();
        for(int i=0; i<max; i++) {
            int c=reader.read();
            if(c<0) throw new EOFException();
            if(c=='\n')return frame.toString();
            if(c!='\r')frame.append((char)c);
        }
        throw new IOException("Message too long");
    }
    private LanSearch search;
    private long searchGeneration;

    private synchronized void stopSearch() {
        searchGeneration++;
        if (search != null) { search.close(); search=null; }
    }
    private synchronized void startSearch() {
        stopSearch();
        if (!resumed) return;
        long token=searchGeneration;
        search=new LanSearch((list,error)->runOnUiThread(()->{
            synchronized (this) {
                if (token==searchGeneration && web!=null)
                    web.evaluateJavascript("window.studiosFound("+list+","+JSONObject.quote(error)+")",null);
            }
        }));
        search.start();
    }
    private static final String ORIGIN = "amigo.local";

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        if (Build.VERSION.SDK_INT >= 33) {
            getOnBackInvokedDispatcher().registerOnBackInvokedCallback(
                    android.window.OnBackInvokedDispatcher.PRIORITY_DEFAULT, this::handleBack);
        }
        web = new WebView(this);
        imports = new InstrumentImports(this,web);
        android.widget.FrameLayout root = new android.widget.FrameLayout(this);
        StudioTheme.insetContent(this, root);
        root.addView(web);
        setContentView(root);
        web.getSettings().setJavaScriptEnabled(true);
        web.getSettings().setDomStorageEnabled(true);
        web.getSettings().setAllowFileAccess(false);
        web.getSettings().setAllowContentAccess(false);
        web.setWebChromeClient(new WebChromeClient() {
            @Override public boolean onShowFileChooser(WebView view, ValueCallback<Uri[]> callback,
                                                       FileChooserParams params) {
                if (bankPicker != null) bankPicker.onReceiveValue(null);
                bankPicker = callback;
                Intent picker = new Intent(Intent.ACTION_OPEN_DOCUMENT)
                    .addCategory(Intent.CATEGORY_OPENABLE).setType("*/*");
                try {
                    startActivityForResult(picker, 2);
                } catch (android.content.ActivityNotFoundException e) {
                    bankPicker = null;
                    callback.onReceiveValue(null);
                    js("window.notice('파일 선택기를 열 수 없습니다')");
                }
                return true;
            }
        });
        web.setWebViewClient(new WebViewClient(){
            @Override public void onPageFinished(WebView view,String url){
                if (("https://"+ORIGIN+"/index.html").equals(url)) imports.pageReady();
            }
            @Override public boolean shouldOverrideUrlLoading(WebView v, WebResourceRequest r){return true;}
            @Override public WebResourceResponse shouldInterceptRequest(WebView v, WebResourceRequest r){
                Uri uri=r.getUrl();String path=uri.getPath();
                try {
                    if(!ORIGIN.equals(uri.getHost()) || path==null || path.contains("..")) throw new IOException();
                    if (path.startsWith("/imports/")) return imports.read(path.substring(9));
                    String type=path.endsWith(".otf")?"font/otf":path.endsWith(".js")?"text/javascript":path.endsWith(".css")?"text/css":path.endsWith(".ami")?"application/octet-stream":path.endsWith(".txt")?"text/plain":path.endsWith(".png")?"image/png":path.endsWith(".jpg")?"image/jpeg":"text/html";
                    InputStream in=path.startsWith("/user/") ? new FileInputStream(new File(getFilesDir(),new File(path).getName())) : getAssets().open(path.substring(1));
                    return new WebResourceResponse(type,null,in);
                } catch(IOException e){return new WebResourceResponse("text/plain","UTF-8",404,"Unavailable",null,new ByteArrayInputStream(new byte[0]));}
            }
        });
        web.addJavascriptInterface(new Bridge(),"Amigo");
        web.loadUrl("https://"+ORIGIN+"/index.html");
        if (state==null) imports.receive(getIntent());
    }
    @Override protected void onNewIntent(Intent intent){super.onNewIntent(intent); setIntent(intent); imports.receive(intent);}
    private void js(String code){runOnUiThread(()->{if(web!=null) web.evaluateJavascript(code,null);});}
    private synchronized void closeConnection(){
        generation++;output=null;livePads=false;
        if(socket!=null)try{socket.close();}catch(IOException ignored){}
        socket=null;
    }
    private synchronized long install(Socket s){closeConnection();socket=s;return generation;}
    private synchronized void reportClosed(long token,String why){
        if(token==generation){closeConnection();js("window.linkState(false,"+JSONObject.quote(why)+")");}
    }
    private static String linkFailure(Exception error, String stage) {
        String detail;
        if (error instanceof SocketTimeoutException) detail = "응답 시간 초과";
        else if (error instanceof UnknownHostException) detail = "주소를 찾을 수 없습니다.";
        else if (error instanceof NoRouteToHostException) detail = "네트워크 경로가 없습니다.";
        else if (error instanceof ConnectException) detail = "PC에 접속할 수 없습니다. 주소와 포트를 확인하세요.";
        else if (error instanceof EOFException) detail = "PC가 연결을 닫았습니다.";
        else if (error instanceof SocketException) detail = "네트워크 연결이 끊겼습니다.";
        else detail = error.getMessage() == null ? "통신 오류" : error.getMessage();
        return stage + " · " + detail;
    }
    private void updateSystemBars() {
        if (Build.VERSION.SDK_INT >= 30) {
            WindowInsetsController bars = getWindow().getInsetsController();
            if (bars == null) return;
            if (playing) {
                bars.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
                bars.hide(WindowInsets.Type.systemBars());
            } else {
                bars.show(WindowInsets.Type.systemBars());
            }
        } else {
            updateLegacyBars();
        }
    }

    @SuppressWarnings("deprecation") // API 26~29에는 WindowInsetsController가 없다.
    private void updateLegacyBars() {
        getWindow().getDecorView().setSystemUiVisibility(playing
            ? View.SYSTEM_UI_FLAG_FULLSCREEN | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                | View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
            : View.SYSTEM_UI_FLAG_VISIBLE);
    }

    @Override public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(focused);
        if (focused && playing) updateSystemBars();
    }
    @Override public void onConfigurationChanged(android.content.res.Configuration configuration) {
        super.onConfigurationChanged(configuration);
        js("window.applyTone && applyTone()");
    }

    public final class Bridge{
        @JavascriptInterface public boolean systemDark() { return StudioTheme.systemDark(InstrumentActivity.this); }
        @JavascriptInterface public void setDark(boolean dark) {
            runOnUiThread(() -> (dark ? StudioTheme.DARK : StudioTheme.LIGHT).applyWindow(InstrumentActivity.this));
        }
        @JavascriptInterface public void tapFeedback() {
            runOnUiThread(() -> {
                if(web!=null && livePads)
                    web.performHapticFeedback(android.view.HapticFeedbackConstants.KEYBOARD_TAP);
            });
        }
        @JavascriptInterface public boolean autoRotateSurface() { return true; }
        @JavascriptInterface public void showAbout(String code){runOnUiThread(() -> AboutDialog.show(InstrumentActivity.this, "instrument", new Languages(InstrumentActivity.this, code)));}
        @JavascriptInterface public void setPlaying(boolean active) {
            runOnUiThread(() -> {
                if (playing == active) return;
                playing = active;
                updateSystemBars();
            });
        }
        @JavascriptInterface public void photo(){runOnUiThread(()->{
            Intent intent=new Intent(Intent.ACTION_OPEN_DOCUMENT).setType("image/*").addCategory(Intent.CATEGORY_OPENABLE);
            startActivityForResult(intent,1);});}
        @JavascriptInterface public void discover(boolean enabled) {
            if (enabled) startSearch(); else stopSearch();
        }
        @JavascriptInterface public void requestStudio(String address) {
            synchronized (InstrumentActivity.this) {
                if (search==null || search.lookup(address)==null) {
                    js("window.linkState(false,'목록에서 PC를 다시 선택하세요.')"); return;
                }
                String code=String.format(java.util.Locale.ROOT,"%06d",new java.security.SecureRandom().nextInt(1000000));
                js("window.waitForApproval("+JSONObject.quote(code)+")");
                openLink(address,"AMIGO-PAIR/3 "+search.nonce+" "+code,true);
            }
        }
        @JavascriptInterface public void connect(String address,String pin) {
            if (pin.matches("[0-9]{6}")) openLink(address,"AMIGO/3 "+pin,false);
        }
        private void openLink(String address,String hello,boolean approval){
            Socket first=new Socket();
            long token=install(first);
            new Thread(()->runLink(address,hello,approval,first,token),"amigo-link").start();
        }

        // generation이 바뀌면 사용자가 직접 종료했거나 다른 연결을 선택한 것이다.
        private void runLink(String address,String hello,boolean approval,Socket first,long token){
            android.content.SharedPreferences store=getSharedPreferences("input-slot",MODE_PRIVATE);
            String key=store.getString("id",null);
            if(key==null){
                key=UUID.randomUUID().toString().replace("-","");
                store.edit().putString("id",key).apply();
            }
            String resume=null;
            long deadline=0;
            int backoff=1000;
            int retries=0;
            Socket next=first;
            while(token==generation){
                String stage="PC 접속";
                String failure;
                try(Socket s=next){
                    int sep=address.lastIndexOf(':');
                    if(sep<1)throw new IOException("IP:포트 입력");
                    s.connect(new InetSocketAddress(address.substring(0,sep),Integer.parseInt(address.substring(sep+1))),3500);
                    s.setTcpNoDelay(true);
                    s.setSoTimeout(approval && resume==null?35000:5000);
                    stage=resume!=null?"재연결 인증":approval?"PC 승인":"연결 코드 확인";
                    BufferedReader reader=new BufferedReader(new InputStreamReader(s.getInputStream(),"UTF-8"));
                    PrintWriter w=new PrintWriter(new OutputStreamWriter(s.getOutputStream(),"UTF-8"),true);
                    w.println((resume==null?hello:"AMIGO-RESUME/3 "+resume)+" "+key);
                    String reply=readFrame(reader,512);
                    if("DENIED".equals(reply)){
                        reportClosed(token, resume!=null ? "재연결 승인이 만료되었거나 거절됐습니다. 다시 연결하세요."
                            : approval ? "PC에서 승인을 거절했거나 승인 시간이 지났습니다." : "연결 코드가 일치하지 않습니다.");
                        return;
                    }
                    if("BUSY".equals(reply))throw new IOException("대기 중인 요청이 많습니다. 잠시 후 다시 시도하세요.");
                    if(reply==null)throw new EOFException();
                    String[] fields=reply.split(" ",3);
                    if(fields.length!=3||!"OK".equals(fields[0])||!fields[1].matches("[0-9a-f]{32}"))
                        throw new IOException("잘못된 승인 응답");
                    resume=fields[1];
                    stage="연결 확인";
                    s.setSoTimeout(5000);
                    // 승인 직후 끊기는 경우에도 재시도 제한이 매번 초기화되지 않게 한다.
                    boolean ready=false;
                    while(token==generation){
                        boolean live=ready && livePads;
                        w.println(live?"PING LIVE":"PING");
                        if(w.checkError())throw new IOException("확인 메시지 전송 실패");
                        String ack=readFrame(reader,live?128000:512);
                        if(ack==null)throw new EOFException();
                        if("CLOSED".equals(ack)){reportClosed(token,"뮤지션에서 연결을 닫았습니다.");return;}
                        if(live && ack.startsWith("PONG ")){
                            String frame=JSONObject.quote(ack.substring(5));
                            runOnUiThread(()->{
                                if(token==generation && livePads && web!=null)
                                    web.evaluateJavascript("window.liveFrame("+frame+")",null);
                            });
                        } else if(!"PONG".equals(ack))throw new IOException("잘못된 연결 확인 응답");
                        if(!ready){
                            synchronized(InstrumentActivity.this){
                                if(token!=generation)return;
                                output=w;
                                js("window.linkState(true,"+JSONObject.quote(fields[2])+")");
                            }
                            ready=true;
                            retries=0;
                            deadline=0;
                            backoff=1000;
                        }
                        for(int i=0; i<10 && token==generation; i++){Thread.sleep(120); if(livePads) break;}
                    }
                    return;
                }catch(Exception e){
                    failure=linkFailure(e,stage);
                    if(resume==null){reportClosed(token,failure);return;}
                }
                synchronized(InstrumentActivity.this){
                    if(token!=generation)return;
                    output=null;
                    if(deadline==0){
                        deadline=android.os.SystemClock.elapsedRealtime()+60000;
                    }
                    js("window.linkRetry("+JSONObject.quote(failure)+","+(++retries)+")");
                }
                long left=deadline-android.os.SystemClock.elapsedRealtime();
                if(left<=backoff){reportClosed(token,"재연결 시간 초과 · "+failure);return;}
                android.os.SystemClock.sleep(backoff);
                backoff=Math.min(8000,backoff*2);
                synchronized(InstrumentActivity.this){
                    if(token!=generation)return;
                    socket=next=new Socket();
                }
            }
        }
        @JavascriptInterface public void disconnect(){closeConnection();js("window.linkState(false,'연결 해제',false)");}
        @JavascriptInterface public void send(String frame){
            if(frame.length() >= 512)return;
            if(frame.equals("LIVE ON") || frame.equals("LIVE OFF")){
                livePads=frame.equals("LIVE ON");
                return;
            }
            if(!frame.matches("SURFACE (?:none|keypad|keys|strings|wind|drums(?: (?:[0-9]|[1-9][0-9]|1[01][0-9]|12[0-7])){0,128})")
                && !frame.matches("LIVE [0-9]{1,10} GAIN [0-9]{1,5} (?:[0-9]{1,2}|100)")
                && !frame.matches("LIVE [0-9]{1,10} (?:-|[0-9]{1,5}) (?:-|[0-9]{1,5})")
                && !frame.matches("KEYPAD (?:[1-9]|[1-9][0-9]|1[01][0-9]|12[0-8]) (?:(?:press|toggle) [01]|fader (?:0(?:[.][0-9]{1,8})?|1(?:[.]0{1,8})?))")
                && !frame.matches("((?:CTRL (?:1|2|11|64|74|119)|PRESSURE) (?:0(?:[.][0-9]{1,9})?|1(?:[.]0{1,9})?)|NOTE [0-9]{1,10} [0-9]{1,3} (?:0|1)(?:[.][0-9]{1,9})?|UP [0-9]{1,10})"))return;
            long token=generation;
            writer.execute(()->{synchronized(InstrumentActivity.this){if(token==generation&&output!=null)output.println(frame);}});
        }
    }
    @Override protected void onActivityResult(int rq,int res,Intent data){
        super.onActivityResult(rq,res,data);
        if (rq == 2) {
            if (bankPicker != null) {
                Uri uri = res == RESULT_OK && data != null ? data.getData() : null;
                bankPicker.onReceiveValue(uri != null && "content".equals(uri.getScheme()) ? new Uri[]{uri} : null);
                bankPicker = null;
            }
            return;
        }
        if(rq!=1||res!=RESULT_OK||data==null||data.getData()==null)return;
        Uri uri=data.getData();
        new Thread(()->{try{
            BitmapFactory.Options opt=new BitmapFactory.Options();opt.inJustDecodeBounds=true;
            try(InputStream in=getContentResolver().openInputStream(uri)){BitmapFactory.decodeStream(in,null,opt);}
            opt.inJustDecodeBounds=false;opt.inSampleSize=1;while(Math.max(opt.outWidth,opt.outHeight)/opt.inSampleSize>2300)opt.inSampleSize*=2;
            Bitmap bitmap;try(InputStream in=getContentResolver().openInputStream(uri)){bitmap=BitmapFactory.decodeStream(in,null,opt);}
            if(bitmap==null)throw new IOException("사진 읽기 실패");
            String name=UUID.randomUUID()+".jpg";try(FileOutputStream out=openFileOutput(name,MODE_PRIVATE)){bitmap.compress(Bitmap.CompressFormat.JPEG,90,out);}bitmap.recycle();
            js("window.photoPicked("+JSONObject.quote("user/"+name)+")");
        }catch(Exception e){js("window.notice('사진을 읽을 수 없습니다')");}}).start();
    }
    @Override protected void onPause(){
        super.onPause();resumed=false;stopSearch();
        js("window.resetExitPrompt?.();window.cancelTouches?.()");
        synchronized(this){
            if(socket!=null){
                closeConnection();
                js("window.linkState?.(false,'앱이 백그라운드로 이동해 연결을 닫았습니다.')");
            }
        }
    }
    @Override protected void onResume(){super.onResume();resumed=true;js("window.resumeDiscovery?.()");}
    @SuppressWarnings("deprecation") // Android 12 이하
    @Override public void onBackPressed() { handleBack(); }

    private void handleBack() {
        web.evaluateJavascript("window.handleAndroidBack?.()", result -> {
            if (resumed && "false".equals(result)) finish();
        });
    }
    @Override protected void onDestroy(){if(bankPicker!=null){bankPicker.onReceiveValue(null);bankPicker=null;}stopSearch();closeConnection();writer.shutdownNow();imports.close();web.destroy();web=null;super.onDestroy();}
}
