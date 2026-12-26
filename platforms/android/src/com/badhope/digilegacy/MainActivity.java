package com.badhope.digilegacy;

import android.app.Activity;
import android.app.AlertDialog;
import android.app.DownloadManager;
import android.content.ContentValues;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.res.ColorStateList;
import android.graphics.Color;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Environment;
import android.os.Message;
import android.provider.MediaStore;
import android.text.InputType;
import android.util.Base64;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.Window;
import android.view.WindowManager;
import android.webkit.DownloadListener;
import android.webkit.JavascriptInterface;
import android.webkit.ValueCallback;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceRequest;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.Button;
import android.widget.CheckBox;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.security.SecureRandom;
import java.util.Map;

/**
 * DigiLegacy Android shell.
 *
 * Two real modes:
 *  - Local: starts the bundled arm64 Rust server on 127.0.0.1 (data stays in the app sandbox)
 *    and opens the real Web console.
 *  - Remote: connects to a DigiLegacy server on a PC/LAN/domain, or a family handoff link.
 *
 * No mock data, no analytics, no third-party SDKs.
 */
public class MainActivity extends Activity {
    private static final String PREFS = "digilegacy";
    private static final String VERSION_NAME = "0.0.48";
    private static final int VERSION_CODE = 48;
    private static final int FILE_PICK = 101;
    private static final int INK = Color.parseColor("#1e241f");
    private static final int PAPER = Color.parseColor("#f5f2ea");
    private static final int ACCENT = Color.parseColor("#405d44");
    private static final int MUTED = Color.parseColor("#5f685f");

    private SharedPreferences prefs;
    private FrameLayout content;
    private LinearLayout topBar;
    private ScrollView setupView;
    private WebView webView;
    private TextView statusView;
    private TextView titleView;
    private EditText serverInput;
    private EditText tokenInput;
    private CheckBox rememberToken;
    private Button localButton;
    private Button connectButton;
    private Button familyButton;
    private ValueCallback<Uri[]> fileCallback;

    private Process serverProcess;
    private int localPort = 0;
    private boolean localMode = false;
    private String activeBase = "";

    private int dp(int value) {
        return Math.round(TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, value, getResources().getDisplayMetrics()));
    }

    private TextView text(String value, float sp, int color, boolean bold) {
        TextView view = new TextView(this);
        view.setText(value);
        view.setTextSize(sp);
        view.setTextColor(color);
        if (bold) view.setTypeface(android.graphics.Typeface.DEFAULT_BOLD);
        view.setLineSpacing(dp(2), 1f);
        return view;
    }

    private Button button(String label, boolean primary) {
        Button button = new Button(this);
        button.setText(label);
        button.setAllCaps(false);
        button.setTextSize(16f);
        button.setMinHeight(dp(52));
        button.setTextColor(primary ? Color.WHITE : ACCENT);
        button.setBackgroundTintList(ColorStateList.valueOf(primary ? ACCENT : Color.WHITE));
        return button;
    }

    private LinearLayout.LayoutParams lp(int width, int height) {
        return new LinearLayout.LayoutParams(width, height);
    }

    private LinearLayout.LayoutParams lpGap(int width, int height, int top) {
        LinearLayout.LayoutParams p = lp(width, height);
        p.topMargin = dp(top);
        return p;
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        prefs = getSharedPreferences(PREFS, MODE_PRIVATE);
        Window window = getWindow();
        window.setStatusBarColor(INK);
        window.setNavigationBarColor(INK);
        window.clearFlags(WindowManager.LayoutParams.FLAG_TRANSLUCENT_STATUS);
        window.addFlags(WindowManager.LayoutParams.FLAG_DRAWS_SYSTEM_BAR_BACKGROUNDS);

        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(PAPER);
        root.setFitsSystemWindows(true);
        setContentView(root);

        root.addView(buildTopBar(), lpGap(ViewGroup.LayoutParams.MATCH_PARENT, dp(54), 0));

        content = new FrameLayout(this);
        root.addView(content, lp(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        content.addView(buildSetupView(), new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        content.addView(buildWebView(), new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));

        serverInput.setText(prefs.getString("server", ""));
        tokenInput.setText(prefs.getString("token", ""));
        rememberToken.setChecked(prefs.getBoolean("remember_token", true));

        showSetupUi(false);
        if (prefs.getBoolean("prefer_local", false)) {
            startLocalServerAndOpen();
        }
    }

    private View buildTopBar() {
        topBar = new LinearLayout(this);
        topBar.setOrientation(LinearLayout.HORIZONTAL);
        topBar.setBackgroundColor(INK);
        topBar.setGravity(Gravity.CENTER_VERTICAL);
        topBar.setPadding(dp(16), 0, dp(8), 0);

        titleView = text("DigiLegacy", 18f, Color.parseColor("#f2f6ed"), true);
        topBar.addView(titleView, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        TextView refresh = text("刷新", 14f, Color.parseColor("#c9d7c2"), false);
        refresh.setPadding(dp(14), dp(12), dp(14), dp(12));
        refresh.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) { if (webView != null) webView.reload(); }
        });
        topBar.addView(refresh);

        TextView menu = text("切换", 14f, Color.parseColor("#c9d7c2"), false);
        menu.setPadding(dp(14), dp(12), dp(14), dp(12));
        menu.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) { showMenuDialog(); }
        });
        topBar.addView(menu);
        return topBar;
    }

    private View buildSetupView() {
        setupView = new ScrollView(this);
        setupView.setFillViewport(true);
        setupView.setBackgroundColor(PAPER);
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setPadding(dp(22), dp(24), dp(22), dp(30));
        setupView.addView(box, new ScrollView.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));

        box.addView(text("DigiLegacy", 30f, INK, true));
        box.addView(text("把数字资产整理成家人拿得走的交接包", 15f, MUTED, false), lpGap(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT, 4));
        box.addView(text("不存密码、不传云端；数据保存在你的手机或你自己的服务器。", 13f, MUTED, false), lpGap(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT, 8));

        localButton = button("一键开始（本机离线使用）", true);
        localButton.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) { startLocalServerAndOpen(); }
        });
        box.addView(localButton, lpGap(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT, 22));
        box.addView(text("内嵌真实 DigiLegacy 服务端（arm64）；体检、资产、家人演练、14 条官方路径和离线交接包都直接可用。", 12.5f, MUTED, false), lpGap(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT, 8));

        box.addView(text("或者连接电脑 / 服务器", 17f, INK, true), lpGap(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT, 28));
        box.addView(text("先在 Windows 电脑或 Linux 服务器启动 DigiLegacy，再填入它的地址；手机与服务器需要能互通。", 12.5f, MUTED, false), lpGap(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT, 4));

        serverInput = new EditText(this);
        serverInput.setHint("http://192.168.1.10:8787");
        serverInput.setSingleLine(true);
        serverInput.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
        serverInput.setTextSize(15f);
        box.addView(serverInput, lpGap(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT, 12));

        tokenInput = new EditText(this);
        tokenInput.setHint("本机写令牌（可选，只读体验可不填）");
        tokenInput.setSingleLine(true);
        tokenInput.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_PASSWORD);
        tokenInput.setTextSize(15f);
        box.addView(tokenInput, lpGap(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT, 8));

        rememberToken = new CheckBox(this);
        rememberToken.setText("在本应用私有存储中记住写令牌");
        rememberToken.setTextSize(13f);
        rememberToken.setTextColor(MUTED);
        rememberToken.setChecked(true);
        box.addView(rememberToken, lpGap(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT, 2));

        connectButton = button("连接服务器", false);
        connectButton.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) { connectRemote(); }
        });
        box.addView(connectButton, lpGap(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT, 8));

        familyButton = button("打开家人领取链接", false);
        familyButton.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) { showFamilyDialog(); }
        });
        box.addView(familyButton, lpGap(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT, 8));

        statusView = text("", 13.5f, MUTED, false);
        statusView.setVisibility(View.GONE);
        box.addView(statusView, lpGap(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT, 12));

        box.addView(text("隐私与边界：本应用不内置统计或广告 SDK，不向第三方上传数据。本机模式的签到/自动触发需要应用保持在前台运行；要长期在线或给异地家人发领取链接，请用 Windows/Linux 服务器模式，或导出离线家庭交接包当面/加密交付。", 11.5f, MUTED, false), lpGap(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT, 22));
        return setupView;
    }

    private View buildWebView() {
        webView = new WebView(this);
        webView.setVisibility(View.GONE);
        webView.setBackgroundColor(PAPER);
        WebSettings settings = webView.getSettings();
        settings.setJavaScriptEnabled(true);
        settings.setDomStorageEnabled(true);
        settings.setDatabaseEnabled(true);
        settings.setAllowFileAccess(false);
        settings.setAllowContentAccess(false);
        settings.setJavaScriptCanOpenWindowsAutomatically(false);
        // Official platform links use target="_blank"; route new windows to the
        // system browser so the user leaves the app for the platform's own site.
        settings.setSupportMultipleWindows(true);
        settings.setMediaPlaybackRequiresUserGesture(true);
        settings.setBuiltInZoomControls(false);
        settings.setDisplayZoomControls(false);
        settings.setTextZoom(100);
        if (Build.VERSION.SDK_INT >= 26) {
            settings.setSafeBrowsingEnabled(true);
        }
        webView.setWebViewClient(new WebViewClient() {
            @Override
            public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
                Uri uri = request.getUrl();
                if (uri == null) return false;
                String scheme = uri.getScheme() == null ? "" : uri.getScheme().toLowerCase();
                if ("http".equals(scheme) || "https".equals(scheme)) {
                    if (isSameOrigin(uri)) return false;
                    openExternal(uri);
                    return true;
                }
                if ("mailto".equals(scheme) || "tel".equals(scheme)) {
                    openExternal(uri);
                    return true;
                }
                return true;
            }

            @Override
            public void onPageFinished(WebView view, String url) {
                if (url != null && !url.startsWith("about:")) {
                    setWebUiVisible(true);
                }
            }
        });
        webView.setWebChromeClient(new WebChromeClient() {
            @Override
            public boolean onCreateWindow(WebView view, boolean isDialog, boolean isUserGesture, Message resultMsg) {
                WebView popup = new WebView(MainActivity.this);
                popup.getSettings().setJavaScriptEnabled(false);
                popup.setWebViewClient(new WebViewClient() {
                    @Override
                    public boolean shouldOverrideUrlLoading(WebView popupView, WebResourceRequest request) {
                        Uri uri = request == null ? null : request.getUrl();
                        if (uri != null) openExternal(uri);
                        return true;
                    }
                });
                WebView.WebViewTransport transport = (WebView.WebViewTransport) resultMsg.obj;
                transport.setWebView(popup);
                resultMsg.sendToTarget();
                return true;
            }

            @Override
            public boolean onShowFileChooser(WebView view, ValueCallback<Uri[]> callback, FileChooserParams params) {
                if (fileCallback != null) fileCallback.onReceiveValue(null);
                fileCallback = callback;
                try {
                    Intent intent = new Intent(Intent.ACTION_GET_CONTENT);
                    intent.addCategory(Intent.CATEGORY_OPENABLE);
                    intent.setType("*/*");
                    startActivityForResult(Intent.createChooser(intent, "选择要上传的文件"), FILE_PICK);
                    return true;
                } catch (Exception error) {
                    fileCallback = null;
                    toast("无法打开文件选择器：" + error.getMessage());
                    return false;
                }
            }
        });
        webView.addJavascriptInterface(new DownloadBridge(), "DigiLegacyAndroid");
        webView.setDownloadListener(new DownloadListener() {
            @Override
            public void onDownloadStart(String url, String userAgent, String contentDisposition, String mimeType, long contentLength) {
                if (url == null || url.startsWith("blob:")) return;
                try {
                    DownloadManager.Request request = new DownloadManager.Request(Uri.parse(url));
                    request.addRequestHeader("User-Agent", userAgent);
                    if (mimeType != null) request.setMimeType(mimeType);
                    String name = android.webkit.URLUtil.guessFileName(url, contentDisposition, mimeType);
                    if (Build.VERSION.SDK_INT >= 29) {
                        request.setDestinationInExternalPublicDir(Environment.DIRECTORY_DOWNLOADS, "DigiLegacy/" + name);
                    } else {
                        request.setDestinationInExternalFilesDir(MainActivity.this, Environment.DIRECTORY_DOWNLOADS, "DigiLegacy/" + name);
                    }
                    request.setNotificationVisibility(DownloadManager.Request.VISIBILITY_VISIBLE_NOTIFY_COMPLETED);
                    DownloadManager manager = (DownloadManager) getSystemService(Context.DOWNLOAD_SERVICE);
                    manager.enqueue(request);
                    toast("开始下载：" + name);
                } catch (Exception error) {
                    openExternal(Uri.parse(url));
                }
            }
        });
        return webView;
    }

    private boolean isSameOrigin(Uri uri) {
        if (activeBase == null || activeBase.isEmpty()) return false;
        Uri base = Uri.parse(activeBase);
        return equals(base.getScheme(), uri.getScheme()) && equals(base.getHost(), uri.getHost()) && base.getPort() == uri.getPort();
    }

    private static boolean equals(String a, String b) {
        return a == null ? b == null : a.equalsIgnoreCase(b);
    }

    private void openExternal(Uri uri) {
        try {
            startActivity(new Intent(Intent.ACTION_VIEW, uri));
        } catch (Exception error) {
            toast("没有可打开该链接的应用");
        }
    }

    private void toast(String message) {
        Toast.makeText(this, message, Toast.LENGTH_LONG).show();
    }

    private void setStatus(String message, boolean error) {
        statusView.setText(message);
        statusView.setTextColor(error ? Color.parseColor("#9a4e24") : MUTED);
        statusView.setVisibility(message == null || message.isEmpty() ? View.GONE : View.VISIBLE);
    }

    private void setSetupEnabled(boolean enabled) {
        localButton.setEnabled(enabled);
        connectButton.setEnabled(enabled);
        familyButton.setEnabled(enabled);
    }

    private void showSetupUi(boolean keepStatus) {
        if (!keepStatus) setStatus("", false);
        if (setupView != null) setupView.setVisibility(View.VISIBLE);
        if (webView != null) webView.setVisibility(View.GONE);
        if (topBar != null) topBar.setVisibility(View.GONE);
    }

    private void setWebUiVisible(boolean visible) {
        if (setupView != null) setupView.setVisibility(visible ? View.GONE : View.VISIBLE);
        if (webView != null) webView.setVisibility(visible ? View.VISIBLE : View.GONE);
        if (topBar != null) topBar.setVisibility(visible ? View.VISIBLE : View.GONE);
    }

    private String normalizeServer(String raw) {
        if (raw == null) return null;
        String value = raw.trim();
        if (value.isEmpty()) return null;
        if (!value.startsWith("http://") && !value.startsWith("https://")) value = "http://" + value;
        Uri uri = Uri.parse(value);
        String scheme = uri.getScheme();
        String authority = uri.getEncodedAuthority();
        if (scheme == null || authority == null || authority.isEmpty()) return null;
        if (!"http".equalsIgnoreCase(scheme) && !"https".equalsIgnoreCase(scheme)) return null;
        return scheme.toLowerCase() + "://" + authority;
    }

    private boolean healthOk(String base) {
        HttpURLConnection connection = null;
        try {
            URL url = new URL(base + "/api/v1/health");
            connection = (HttpURLConnection) url.openConnection();
            connection.setConnectTimeout(5000);
            connection.setReadTimeout(5000);
            connection.setRequestMethod("GET");
            int code = connection.getResponseCode();
            if (code != 200) return false;
            InputStream in = connection.getInputStream();
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buf = new byte[2048];
            int n;
            while ((n = in.read(buf)) > 0 && out.size() < 8192) out.write(buf, 0, n);
            in.close();
            String body = new String(out.toByteArray(), StandardCharsets.UTF_8);
            return body.contains("\"status\":\"ok\"") || body.contains("\"status\": \"ok\"");
        } catch (Exception error) {
            return false;
        } finally {
            if (connection != null) connection.disconnect();
        }
    }

    private void connectRemote() {
        final String base = normalizeServer(serverInput.getText().toString());
        final String token = tokenInput.getText().toString().trim();
        if (base == null) {
            setStatus("请填写有效的服务器地址，例如 http://192.168.1.10:8787", true);
            return;
        }
        setSetupEnabled(false);
        setStatus("正在检查服务器…", false);
        new Thread(new Runnable() {
            @Override public void run() {
                final boolean ok = healthOk(base);
                runOnUiThread(new Runnable() {
                    @Override public void run() {
                        setSetupEnabled(true);
                        if (!ok) {
                            setStatus("连不上 " + base + "。请确认电脑端 DigiLegacy 正在运行、手机和电脑在同一网络（或地址是公网 HTTPS），以及地址端口正确。", true);
                            return;
                        }
                        SharedPreferences.Editor editor = prefs.edit().putString("server", base).putBoolean("prefer_local", false).putBoolean("remember_token", rememberToken.isChecked());
                        if (rememberToken.isChecked()) editor.putString("token", token); else editor.remove("token");
                        editor.apply();
                        localMode = false;
                        openServer(base, token);
                    }
                });
            }
        }).start();
    }

    private void showFamilyDialog() {
        final EditText input = new EditText(this);
        input.setSingleLine(true);
        input.setHint("粘贴完整链接，或 /family/xxxxx");
        input.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
        input.setTextSize(15f);
        new AlertDialog.Builder(this)
                .setTitle("打开家人领取链接")
                .setMessage("家人领取页由你的 DigiLegacy 服务器提供，打开时服务器需要在线。")
                .setView(input)
                .setNegativeButton("取消", null)
                .setPositiveButton("打开", new android.content.DialogInterface.OnClickListener() {
                    @Override public void onClick(android.content.DialogInterface dialog, int which) {
                        openFamilyLink(input.getText().toString().trim());
                    }
                })
                .show();
    }

    private void openFamilyLink(String raw) {
        if (raw == null || raw.isEmpty()) return;
        String url = raw;
        if (!url.startsWith("http://") && !url.startsWith("https://")) {
            String base = normalizeServer(prefs.getString("server", ""));
            if (base == null) base = normalizeServer(serverInput.getText().toString());
            if (base == null) {
                toast("请先填写服务器地址，或粘贴完整的 http(s) 链接");
                return;
            }
            if (url.startsWith("/")) url = base + url;
            else if (url.contains("/")) url = base + "/" + url;
            else url = base + "/family/" + url;
        }
        Uri uri = Uri.parse(url);
        if (uri.getScheme() == null || uri.getEncodedAuthority() == null) {
            toast("链接格式不正确");
            return;
        }
        stopLocalServer();
        localMode = false;
        prefs.edit().putBoolean("prefer_local", false).apply();
        openUrl(url);
    }

    private void openServer(String base, String token) {
        String target = base + "/";
        if (token != null && !token.isEmpty()) target = base + "/#token=" + Uri.encode(token);
        openUrl(target);
    }

    private void openUrl(String url) {
        Uri uri = Uri.parse(url);
        activeBase = uri.getScheme() + "://" + uri.getEncodedAuthority();
        if (webView != null) {
            webView.clearHistory();
            webView.loadUrl(url);
        }
        setWebUiVisible(true);
    }

    private void showMenuDialog() {
        String[] items = new String[]{"重新连接 / 切换服务器", "打开家人领取链接", "回到首页", "关于与隐私"};
        new AlertDialog.Builder(this)
                .setTitle("DigiLegacy " + VERSION_NAME)
                .setItems(items, new android.content.DialogInterface.OnClickListener() {
                    @Override public void onClick(android.content.DialogInterface dialog, int which) {
                        if (which == 0) {
                            stopLocalServer();
                            localMode = false;
                            prefs.edit().putBoolean("prefer_local", false).apply();
                            showSetupUi(false);
                        } else if (which == 1) {
                            showFamilyDialog();
                        } else if (which == 2) {
                            if (activeBase != null && !activeBase.isEmpty()) webView.loadUrl(activeBase + "/");
                        } else {
                            showAbout();
                        }
                    }
                })
                .show();
    }

    private void showAbout() {
        String message = "DigiLegacy " + VERSION_NAME + "（Android arm64）\n\n"
                + "本机模式：内嵌真实 Rust 服务端，数据保存在应用私有目录；卸载应用会同时删除本机数据，请先在「交付」页导出离线家庭交接包备份。\n\n"
                + "服务器模式：连接你自托管的 Windows / Linux DigiLegacy，数据仍在你的服务器上。\n\n"
                + "下载：离线家庭交接包、第一天行动单、2 分钟体检应急行动卡、备份 JSON 与附件保存到「下载 / DigiLegacy」。\n\n"
                + "隐私：不内置统计或广告 SDK；只访问你填写或点击的地址。写令牌仅在本应用私有偏好中保存，不写入日志。";
        new AlertDialog.Builder(this)
                .setTitle("关于与隐私")
                .setMessage(message)
                .setPositiveButton("知道了", null)
                .show();
    }

    private String randomToken() {
        byte[] bytes = new byte[32];
        new SecureRandom().nextBytes(bytes);
        StringBuilder builder = new StringBuilder();
        for (byte b : bytes) builder.append(String.format("%02x", b & 0xff));
        return builder.toString();
    }

    private int freePort() throws IOException {
        ServerSocket socket = new ServerSocket(0, 1, InetAddress.getByName("127.0.0.1"));
        try {
            return socket.getLocalPort();
        } finally {
            socket.close();
        }
    }

    private void copyAssets(String source, File dest) throws IOException {
        String[] children = getAssets().list(source);
        if (children == null || children.length == 0) {
            InputStream in = getAssets().open(source);
            OutputStream out = new FileOutputStream(dest);
            byte[] buffer = new byte[8192];
            int read;
            while ((read = in.read(buffer)) > 0) out.write(buffer, 0, read);
            out.close();
            in.close();
            return;
        }
        if (!dest.exists() && !dest.mkdirs()) throw new IOException("无法创建目录 " + dest);
        for (String child : children) {
            String next = source.isEmpty() ? child : source + "/" + child;
            copyAssets(next, new File(dest, child));
        }
    }

    private void deleteTree(File file) {
        if (file == null || !file.exists()) return;
        File[] children = file.listFiles();
        if (children != null) for (File child : children) deleteTree(child);
        file.delete();
    }

    private boolean processAlive() {
        if (serverProcess == null) return false;
        try {
            serverProcess.exitValue();
            return false;
        } catch (IllegalThreadStateException alive) {
            return true;
        }
    }

    private String tailLog(File log) {
        try {
            long length = log.length();
            int want = (int) Math.min(length, 900);
            byte[] buffer = new byte[want];
            java.io.RandomAccessFile raf = new java.io.RandomAccessFile(log, "r");
            raf.seek(length - want);
            raf.readFully(buffer);
            raf.close();
            return new String(buffer, StandardCharsets.UTF_8).trim();
        } catch (Exception error) {
            return "";
        }
    }

    private void stopLocalServer() {
        if (serverProcess != null) {
            try { serverProcess.destroy(); } catch (Exception ignored) {}
            serverProcess = null;
        }
        localMode = false;
    }

    private void startLocalServerAndOpen() {
        setSetupEnabled(false);
        setStatus("正在启动本机服务（首次约 2–5 秒）…", false);
        new Thread(new Runnable() {
            @Override public void run() {
                String failure = null;
                File log = new File(getFilesDir(), "local-server.log");
                try {
                    boolean arm64 = false;
                    for (String abi : Build.SUPPORTED_64_BIT_ABIS) {
                        if ("arm64-v8a".equals(abi)) arm64 = true;
                    }
                    if (!arm64) throw new IOException("本机服务仅支持 64 位 ARM 手机；请使用「连接电脑/服务器」模式。");
                    File server = new File(getApplicationInfo().nativeLibraryDir, "libdigilegacy_server.so");
                    if (!server.isFile()) throw new IOException("缺少内嵌服务端文件（当前安装包可能未包含 arm64 架构）。");
                    if (!server.canExecute()) server.setExecutable(true, false);

                    File webDir = new File(getFilesDir(), "web");
                    if (prefs.getInt("web_version", 0) != VERSION_CODE || !new File(webDir, "index.html").isFile()) {
                        deleteTree(webDir);
                        copyAssets("web", webDir);
                        prefs.edit().putInt("web_version", VERSION_CODE).apply();
                    }

                    File dataDir = new File(getFilesDir(), "data");
                    File keysDir = new File(getFilesDir(), "keys");
                    if (!dataDir.exists()) dataDir.mkdirs();
                    if (!keysDir.exists()) keysDir.mkdirs();
                    String token = prefs.getString("local_token", "");
                    if (token.isEmpty()) {
                        token = randomToken();
                        prefs.edit().putString("local_token", token).apply();
                    }
                    int port = freePort();
                    File dbFile = new File(dataDir, "digilegacy.db");
                    ProcessBuilder builder = new ProcessBuilder(server.getAbsolutePath());
                    builder.directory(getFilesDir());
                    builder.redirectErrorStream(true);
                    builder.redirectOutput(log);
                    Map<String, String> env = builder.environment();
                    env.put("DIGILEGACY_DB", dbFile.getAbsolutePath());
                    env.put("DIGILEGACY_DB_KEY_FILE", new File(keysDir, "db.key").getAbsolutePath());
                    env.put("DIGILEGACY_CONFIG_KEY_FILE", new File(keysDir, "config.key").getAbsolutePath());
                    env.put("DIGILEGACY_BIND", "127.0.0.1:" + port);
                    env.put("DIGILEGACY_API_TOKEN", token);
                    env.put("DIGILEGACY_WEB_DIR", webDir.getAbsolutePath());
                    env.put("RUST_LOG", "info");
                    serverProcess = builder.start();

                    String base = "http://127.0.0.1:" + port;
                    boolean ready = false;
                    for (int attempt = 0; attempt < 80; attempt++) {
                        if (!processAlive()) break;
                        if (healthOk(base)) { ready = true; break; }
                        try { Thread.sleep(250); } catch (InterruptedException stop) { break; }
                    }
                    if (!ready) {
                        String tail = tailLog(log);
                        stopLocalServer();
                        throw new IOException("本机服务未能启动。" + (tail.isEmpty() ? "" : "\n" + tail));
                    }
                    final int readyPort = port;
                    final String readyToken = token;
                    runOnUiThread(new Runnable() {
                        @Override public void run() {
                            setSetupEnabled(true);
                            setStatus("", false);
                            localMode = true;
                            prefs.edit().putBoolean("prefer_local", true).apply();
                            openServer("http://127.0.0.1:" + readyPort, readyToken);
                        }
                    });
                } catch (final Exception error) {
                    failure = error.getMessage() == null ? error.toString() : error.getMessage();
                    final String message = failure;
                    runOnUiThread(new Runnable() {
                        @Override public void run() {
                            setSetupEnabled(true);
                            setStatus("本机服务启动失败：" + message, true);
                        }
                    });
                }
            }
        }).start();
    }

    private String sanitizeFileName(String name) {
        if (name == null) name = "";
        String safe = name.replaceAll("[\\\\/:*?\"<>|\\x00-\\x1f]", "_").trim();
        while (safe.startsWith(".")) safe = "_" + safe.substring(1);
        if (safe.isEmpty()) safe = "digilegacy-file";
        if (safe.length() > 120) safe = safe.substring(0, 120);
        return safe;
    }

    private class DownloadBridge {
        @JavascriptInterface
        public void saveBase64(String name, String mime, String base64) {
            try {
                byte[] data = Base64.decode(base64, Base64.DEFAULT);
                String safe = sanitizeFileName(name);
                String where;
                if (Build.VERSION.SDK_INT >= 29) {
                    ContentValues values = new ContentValues();
                    values.put(MediaStore.Downloads.DISPLAY_NAME, safe);
                    values.put(MediaStore.Downloads.MIME_TYPE, mime == null || mime.isEmpty() ? "application/octet-stream" : mime);
                    values.put(MediaStore.Downloads.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS + "/DigiLegacy");
                    Uri uri = getContentResolver().insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values);
                    if (uri == null) throw new IOException("系统没有返回下载文件位置");
                    OutputStream out = getContentResolver().openOutputStream(uri);
                    if (out == null) throw new IOException("无法写入下载文件");
                    out.write(data);
                    out.close();
                    where = "下载/DigiLegacy/" + safe;
                } else {
                    File dir = new File(getExternalFilesDir(Environment.DIRECTORY_DOWNLOADS), "DigiLegacy");
                    if (!dir.exists() && !dir.mkdirs()) throw new IOException("无法创建下载目录");
                    File target = new File(dir, safe);
                    FileOutputStream out = new FileOutputStream(target);
                    out.write(data);
                    out.close();
                    where = target.getAbsolutePath();
                }
                final String shown = where;
                runOnUiThread(new Runnable() {
                    @Override public void run() { toast("已保存：" + shown); }
                });
            } catch (final Exception error) {
                runOnUiThread(new Runnable() {
                    @Override public void run() { toast("保存失败：" + error.getMessage()); }
                });
            }
        }
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        if (requestCode == FILE_PICK) {
            if (fileCallback != null) {
                Uri[] result = WebChromeClient.FileChooserParams.parseResult(resultCode, data);
                fileCallback.onReceiveValue(result);
                fileCallback = null;
            }
            return;
        }
        super.onActivityResult(requestCode, resultCode, data);
    }

    @Override
    public void onBackPressed() {
        if (webView != null && webView.getVisibility() == View.VISIBLE && webView.canGoBack()) {
            webView.goBack();
            return;
        }
        super.onBackPressed();
    }

    @Override
    protected void onDestroy() {
        stopLocalServer();
        if (webView != null) {
            try {
                webView.stopLoading();
                webView.destroy();
            } catch (Exception ignored) {}
            webView = null;
        }
        super.onDestroy();
    }
}
