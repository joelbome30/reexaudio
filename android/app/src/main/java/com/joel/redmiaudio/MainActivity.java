package com.joel.redmiaudio;

import android.Manifest;
import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.content.res.ColorStateList;
import android.view.Gravity;
import android.widget.AdapterView;
import android.widget.Switch;
import android.content.pm.PackageManager;
import android.media.projection.MediaProjectionManager;
import android.net.Uri;
import android.net.wifi.p2p.WifiP2pManager;
import android.net.wifi.p2p.WifiP2pConfig;
import android.net.wifi.p2p.WifiP2pDevice;
import android.net.wifi.WpsInfo;
import android.os.Bundle;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import android.view.View;
import android.view.ViewGroup;
import android.widget.Button;
import android.widget.EditText;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.SeekBar;
import android.widget.ScrollView;
import android.widget.Spinner;
import android.widget.ArrayAdapter;
import android.widget.TextView;
import android.widget.Toast;
import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.io.IOException;
import java.net.ServerSocket;
import java.net.Socket;

public class MainActivity extends Activity {
    private static final int REQUEST_RECORD = 100;
    private static final int REQUEST_PROJECTION = 101;
    private static final int REQUEST_P2P = 102;
    private static final int REQUEST_QR_SCAN = 103;
    private String pairing;
    private String p2pToken;
    private String p2pPeer;
    private WifiP2pManager p2pManager;
    private WifiP2pManager.Channel p2pChannel;
    private final Handler p2pHandler = new Handler(Looper.getMainLooper());
    private String p2pStatus = "";
    private String pendingAction;
    private AppStyle style;
    private ScrollView scroller;
    private final LinearLayout[] pages = new LinearLayout[3];
    private final int[] tabScroll = new int[3];
    private BottomNavigation navigation;
    private int selectedTab;
    private Button connectShortcut;
    private TextView deviceState;
    private TextView directionLabel;
    private android.widget.ProgressBar audioMeter;
    private LinearLayout miniPlayer;
    private TextView miniTitle;
    private Button miniPause;
    private Button forgetDevice;
    private Button retryButton;
    private Button connectWithoutInternet;
    private TextView connectionLabel;
    private TextView status;
    private Spinner bufferSpinner;
    private SeekBar volumeBar;
    private volatile ServerSocket p2pServer;
    private int p2pGeneration;
    private final Handler audioHandler = new Handler(Looper.getMainLooper());
    private boolean audioRequested;

    @Override public void onCreate(Bundle state) {
        style = new AppStyle(this);
        style.apply();
        super.onCreate(state);
        if (state != null) {
            selectedTab = Math.max(0, Math.min(pages.length - 1, state.getInt("selectedTab", 0)));
            int[] offsets = state.getIntArray("tabScroll");
            if (offsets != null && offsets.length == tabScroll.length)
                System.arraycopy(offsets, 0, tabScroll, 0, tabScroll.length);
        }
        pairing = getPreferences(MODE_PRIVATE).getString("pairing", "");
        p2pToken = getPreferences(MODE_PRIVATE).getString("p2pToken", "");
        p2pPeer = getPreferences(MODE_PRIVATE).getString("p2pPeer", "");
        if (!p2pToken.isEmpty()) pairing = AudioService.activePairing;
        if (DirectWifi.credentials != null) pairing = DirectWifi.pairing();

        buildInterface();
        if (DirectWifi.credentials == null && !p2pToken.isEmpty()
                && pairing.isEmpty() && "Detenido".equals(AudioService.mode)) startP2p();
    }

    private void buildInterface() {
        if (scroller != null) tabScroll[selectedTab] = scroller.getScrollY();
        style = new AppStyle(this);
        style.apply();
        boolean bubble = getSharedPreferences("appearance", MODE_PRIVATE).getBoolean("bubbleNavigation", true);
        LinearLayout shell = style.column();
        shell.setBackgroundColor(style.background);
        LinearLayout chrome = style.column();
        int gutter = Math.max(18, (getResources().getConfiguration().screenWidthDp - 680) / 2);
        chrome.setPadding(dp(gutter), dp(12), dp(gutter), dp(6));
        shell.addView(chrome, new LinearLayout.LayoutParams(-1, -2));

        LinearLayout layout = style.column();
        layout.setPadding(dp(gutter), 0, dp(gutter), dp(18));
        scroller = new ScrollView(this);
        scroller.setFillViewport(true);
        scroller.setClipToPadding(false);
        scroller.addView(layout);
        shell.addView(scroller, new LinearLayout.LayoutParams(-1, 0, 1));
        for (int i = 0; i < pages.length; i++) {
            pages[i] = style.column();
            layout.addView(pages[i], new LinearLayout.LayoutParams(-1, -2));
        }
        miniPlayer = new LinearLayout(this);
        miniPlayer.setGravity(Gravity.CENTER_VERTICAL);
        miniPlayer.setPadding(dp(12), dp(3), dp(5), dp(3));
        miniPlayer.setBackground(style.shape(style.surface, 18));
        LinearLayout.LayoutParams miniParams = new LinearLayout.LayoutParams(-1, -2);
        miniParams.setMargins(dp(gutter), dp(4), dp(gutter), dp(5));
        shell.addView(miniPlayer, miniParams);
        miniTitle = style.label("", 14, false);
        miniPlayer.addView(miniTitle, new LinearLayout.LayoutParams(0, -2, 1));
        miniPause = style.button("Pausar", false, this::togglePause);
        miniPause.setMinHeight(dp(48));
        miniPlayer.addView(miniPause);
        Button miniStop = style.button("Detener", false, this::stopAudio);
        miniStop.setMinHeight(dp(48));
        LinearLayout.LayoutParams stopParams = new LinearLayout.LayoutParams(-2, -2);
        stopParams.setMarginStart(dp(4));
        miniPlayer.addView(miniStop, stopParams);
        navigation = new BottomNavigation(style, bubble, this::selectTab);
        LinearLayout.LayoutParams navParams = new LinearLayout.LayoutParams(-1, dp(bubble ? 66 : 65));
        if (bubble) navParams.setMargins(dp(14), dp(4), dp(14), dp(10));
        shell.addView(navigation, navParams);
        getWindow().setNavigationBarColor(bubble ? style.background : style.surface);
        setContentView(shell);

        LinearLayout header = new LinearLayout(this);
        header.setOrientation(LinearLayout.HORIZONTAL);
        header.setGravity(Gravity.CENTER_VERTICAL);
        header.setPadding(0, 0, 0, dp(12));
        chrome.addView(header);
        ImageView logo = new ImageView(this);
        logo.setImageResource(com.joel.redmiaudio.R.drawable.reexaudio_logo);
        logo.setScaleType(ImageView.ScaleType.FIT_CENTER);
        logo.setBackground(style.shape(0xFFFFFFFF, 12));
        logo.setPadding(dp(5), dp(5), dp(5), dp(5));
        header.addView(logo, new LinearLayout.LayoutParams(dp(46), dp(46)));
        LinearLayout heading = style.column();
        LinearLayout.LayoutParams headingParams = new LinearLayout.LayoutParams(0, -2, 1);
        headingParams.setMarginStart(dp(12));
        header.addView(heading, headingParams);
        heading.addView(style.title("ReExAudio", 27));
        TextView subtitle = style.label("Audio entre dispositivos", 13, true);
        subtitle.setPadding(0, dp(4), 0, 0);
        heading.addView(subtitle);
        status = style.label("", 15, false);
        status.setTextColor(style.onContainer);
        status.setPadding(dp(14), dp(10), dp(14), dp(10));
        status.setBackground(style.shape(style.container, 18));
        status.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);
        chrome.addView(status, new LinearLayout.LayoutParams(-1, -2));

        LinearLayout connection = style.card(pages[1], "Conectar al PC",
                "Escanea el QR de la ventana de ReExAudio para enlazar tus dispositivos.");
        connectionLabel = style.label("", 13, true);
        connection.addView(connectionLabel);
        style.addButton(connection, "Escanear QR del PC", true, this::openQrCamera);
        style.addButton(connection, "Pegar enlace o código", false, this::pastePairing);
        retryButton = style.addButton(connection, "Reintentar Wi-Fi Direct", false, this::startP2p);
        connectWithoutInternet = style.addButton(connection, "Conectar de todos modos", false,
                this::confirmConnectionWithoutInternet);

        forgetDevice = style.addButton(connection, "Olvidar conexión", false, this::forgetPairing);

        LinearLayout audio = style.card(pages[0], "Audio", "");
        LinearLayout deviceRow = new LinearLayout(this);
        deviceRow.setGravity(Gravity.CENTER_VERTICAL);
        deviceRow.setPadding(0, dp(8), 0, dp(8));
        ImageView deviceIcon = new ImageView(this);
        deviceIcon.setImageResource(R.drawable.nav_connect);
        deviceIcon.setColorFilter(style.primary);
        deviceIcon.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);
        deviceRow.addView(deviceIcon, new LinearLayout.LayoutParams(dp(22), dp(22)));
        deviceState = style.label("", 14, true);
        LinearLayout.LayoutParams deviceText = new LinearLayout.LayoutParams(0, -2, 1);
        deviceText.setMarginStart(dp(9));
        deviceRow.addView(deviceState, deviceText);
        audio.addView(deviceRow);
        directionLabel = style.label("", 14, true);
        audio.addView(directionLabel);
        audioMeter = new android.widget.ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal);
        audioMeter.setMax(100);
        audioMeter.setProgressTintList(ColorStateList.valueOf(style.primary));
        audioMeter.setProgressBackgroundTintList(ColorStateList.valueOf(style.container));
        audioMeter.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);
        audio.addView(audioMeter, new LinearLayout.LayoutParams(-1, dp(9)));
        connectShortcut = style.addButton(audio, "Conectar un PC", false, () -> selectTab(1));
        style.addButton(audio, "Escuchar el PC", true, () -> begin(AudioService.PLAY));
        LinearLayout send = style.card(pages[0], "Compartir con el PC", "");
        style.addButton(send, "Enviar audio del celular", false, () -> begin(AudioService.SEND_INTERNAL));
        style.addButton(send, "Enviar micrófono", false, () -> begin(AudioService.SEND_MIC));
        LinearLayout volumeGroup = style.card(pages[0], "Volumen de escucha", "");

        LinearLayout settings = style.card(pages[2], "Ajustes de audio", "Ajusta el retardo y el volumen a tu gusto.");
        settings.addView(style.title("Perfil de latencia", 16));
        bufferSpinner = new Spinner(this);
        ArrayAdapter<String> adapter = new ArrayAdapter<String>(this, android.R.layout.simple_spinner_dropdown_item,
                new String[]{"Rendimiento", "Equilibrado", "Calidad"}) {
            private View color(View view) {
                TextView label = (TextView)view;
                label.setTextColor(style.text);
                label.setBackgroundColor(style.surface);
                label.setPadding(dp(12), dp(14), dp(12), dp(14));
                return label;
            }
            @Override public View getView(int position, View old, ViewGroup parent) {
                return color(super.getView(position, old, parent));
            }
            @Override public View getDropDownView(int position, View old, ViewGroup parent) {
                return color(super.getDropDownView(position, old, parent));
            }
        };
        bufferSpinner.setAdapter(adapter);
        bufferSpinner.setContentDescription("Perfil de latencia");
        bufferSpinner.setBackgroundTintList(ColorStateList.valueOf(style.primary));
        bufferSpinner.setSelection(Math.max(0, Math.min(2,
                getPreferences(MODE_PRIVATE).getInt("buffer", 1))));
        settings.addView(bufferSpinner, new LinearLayout.LayoutParams(-1, -2));
        TextView profileHint = style.label("", 13, true);
        settings.addView(profileHint);
        bufferSpinner.setOnItemSelectedListener(new AdapterView.OnItemSelectedListener() {
            public void onItemSelected(AdapterView<?> parent, View view, int position, long id) {
                getPreferences(MODE_PRIVATE).edit().putInt("buffer", position).apply();
                profileHint.setText(new String[]{"Menos retardo. Requiere una conexión estable.",
                        "Equilibrio entre retardo y tolerancia a cortes.",
                        "Más búfer para tolerar variaciones de la red."}[position]
                        + " Se aplica al iniciar el audio.");
            }
            public void onNothingSelected(AdapterView<?> parent) {}
        });
        TextView volumeValue = style.label("", 14, true);
        volumeGroup.addView(volumeValue);
        volumeBar = new SeekBar(this);
        volumeBar.setMax(100);
        volumeBar.setProgress(getPreferences(MODE_PRIVATE).getInt("volume", 100));
        volumeBar.setContentDescription("Volumen en el celular");
        volumeBar.setThumbTintList(ColorStateList.valueOf(style.primary));
        volumeBar.setProgressTintList(ColorStateList.valueOf(style.primary));
        volumeBar.setProgressBackgroundTintList(ColorStateList.valueOf(style.container));
        volumeValue.setText(volumeBar.getProgress() + " %");
        volumeGroup.addView(volumeBar, new LinearLayout.LayoutParams(-1, dp(48)));
        volumeBar.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener() {
            public void onProgressChanged(SeekBar bar, int progress, boolean user) {
                volumeValue.setText(progress + " %");
                if (user) {
                    getPreferences(MODE_PRIVATE).edit().putInt("volume", progress).apply();
                    AudioService.setVolume(progress / 100f);
                }
            }
            public void onStartTrackingTouch(SeekBar bar) {}
            public void onStopTrackingTouch(SeekBar bar) {}
        });

        LinearLayout connectivity = style.card(pages[2], "Conectividad", "");
        Switch preserveInternet = new Switch(this);
        preserveInternet.setText("Conservar Internet en Wi-Fi Direct");
        preserveInternet.setTextColor(style.text);
        preserveInternet.setMinHeight(dp(48));
        preserveInternet.setChecked(getSharedPreferences("connectivity", MODE_PRIVATE)
                .getBoolean("preserveInternet", true));
        preserveInternet.setOnCheckedChangeListener((button, checked) ->
                getSharedPreferences("connectivity", MODE_PRIVATE).edit()
                        .putBoolean("preserveInternet", checked).apply());
        connectivity.addView(preserveInternet);
        connectivity.addView(style.label("Se aplica al volver a conectar. En móviles con una sola red Wi-Fi, usa Wi-Fi local para seguir conectado a Internet.", 13, true));

        LinearLayout appearance = style.card(pages[2], "Apariencia", "");
        addThemeChoices(appearance);
        TextView accentLabel = style.title("Acento", 16);
        accentLabel.setPadding(0, dp(14), 0, 0);
        appearance.addView(accentLabel);
        LinearLayout accents = new LinearLayout(this);
        String[] names = {"Azul", "Verde", "Lila", "Coral"};
        for (int i = 0; i < names.length; i++) {
            final int selected = i;
            boolean active = style.accentIndex == i;
            Button button = style.button(names[i], active, () -> {
                getSharedPreferences("appearance", MODE_PRIVATE).edit().putInt("accent", selected).apply();
                buildInterface();
            });
            button.setContentDescription("Acento " + names[i] + (active ? ", seleccionado" : ""));
            LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(0, -2, 1);
            params.setMarginEnd(dp(i < names.length - 1 ? 5 : 0));
            button.setPadding(dp(5), dp(8), dp(5), dp(8));
            style.connected(button, active, i == 0, i == names.length - 1);
            params.topMargin = dp(12);
            accents.addView(button, params);
        }
        appearance.addView(accents);
        LinearLayout navigationSettings = style.card(pages[2], "Navegación", "Estilo de la barra inferior");
        LinearLayout variants = new LinearLayout(this);
        addNavigationStyle(variants, "Burbuja", true, bubble);
        addNavigationStyle(variants, "Bloque", false, bubble);
        navigationSettings.addView(variants);
        String version = "";
        try { version = getPackageManager().getPackageInfo(getPackageName(), 0).versionName; }
        catch (PackageManager.NameNotFoundException ignored) {}
        TextView footer = style.label("ReExAudio " + version, 12, true);
        footer.setGravity(Gravity.CENTER);
        footer.setPadding(0, dp(24), 0, 0);
        LinearLayout about = style.card(pages[2], "Acerca de", "");
        footer.setGravity(Gravity.START);
        footer.setPadding(0, dp(6), 0, 0);
        about.addView(footer);
        showSelectedTab(false);
        updateStatus();
    }

    private void addThemeChoices(LinearLayout parent) {
        String[] themes = {"Claro", "Oscuro", "AMOLED", "Sistema"};
        LinearLayout row = new LinearLayout(this);
        row.setPadding(0, dp(8), 0, 0);
        for (int i = 0; i < themes.length; i++) {
            final int theme = i;
            boolean selected = i == style.themeIndex;
            Button choice = style.button(themes[i], selected, () -> {
                if (theme == style.themeIndex) return;
                getSharedPreferences("appearance", MODE_PRIVATE).edit().putInt("theme", theme).apply();
                buildInterface();
            });
            style.connected(choice, selected, i == 0, i == themes.length - 1);
            choice.setPadding(dp(3), 0, dp(3), 0);
            choice.setTextSize(13);
            LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(0, dp(48), 1);
            if (i < themes.length - 1) params.setMarginEnd(dp(2));
            row.addView(choice, params);
        }
        parent.addView(row);
    }

    private void stopAudio() {
        audioRequested = false;
        audioHandler.removeCallbacksAndMessages(null);
        startService(new Intent(this, AudioService.class).setAction(AudioService.STOP));
        showStatus("Audio detenido");
        audioHandler.postDelayed(this::updateStatus, 250);
    }

    private void togglePause() {
        startService(new Intent(this, AudioService.class).setAction(AudioService.TOGGLE_PAUSE));
    }

    private void forgetPairing() {
        stopForNewPairing();
        DirectWifi.disconnect();
        stopP2pListener();
        pairing = "";
        p2pToken = "";
        p2pPeer = "";
        p2pStatus = "";
        getPreferences(MODE_PRIVATE).edit().remove("pairing").remove("p2pToken").remove("p2pPeer").apply();
        updateStatus();
        audioHandler.postDelayed(this::updateStatus, 250);
    }

    private void renderAudioControls() {
        String direction = AudioService.activeDirection;
        boolean active = !direction.isEmpty();
        boolean listening = AudioService.PLAY.equals(direction);
        String address = pairing.isEmpty() ? "" : Uri.parse(pairing).getHost();
        setChangedText(deviceState, address == null || address.isEmpty()
                ? "Sin dispositivo guardado" : "PC · " + address);
        String label = AudioService.playbackPaused ? "En pausa" : listening ? "PC → celular"
                : AudioService.SEND_MIC.equals(direction) ? "Micrófono → PC"
                : active ? "Celular → PC" : "Sin transmisión";
        setChangedText(directionLabel, label);
        miniPlayer.setVisibility(active ? View.VISIBLE : View.GONE);
        setChangedText(miniTitle, label);
        miniPause.setVisibility(listening ? View.VISIBLE : View.GONE);
        setChangedText(miniPause, AudioService.playbackPaused ? "Reanudar" : "Pausar");
        audioMeter.setVisibility(active ? View.VISIBLE : View.GONE);
        if (active && selectedTab == 0) {
            int level = AudioService.playbackPaused ? 0 : AudioService.audioLevel();
            if (level != audioMeter.getProgress()) audioMeter.setProgress(level, true);
        }
    }

    private static void setChangedText(TextView view, String value) {
        if (!value.contentEquals(view.getText())) view.setText(value);
    }

    private void addNavigationStyle(LinearLayout row, String title, boolean value, boolean current) {
        Button choice = style.button(title, current == value, () -> {
            if (current == value) return;
            getSharedPreferences("appearance", MODE_PRIVATE).edit().putBoolean("bubbleNavigation", value).apply();
            buildInterface();
        });
        choice.setSelected(current == value);
        LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(0, -2, 1);
        if (value) params.setMarginEnd(dp(8));
        row.addView(choice, params);
    }

    private void selectTab(int tab) {
        if (tab == selectedTab) return;
        tabScroll[selectedTab] = scroller.getScrollY();
        selectedTab = tab;
        showSelectedTab(true);
    }

    private void showSelectedTab(boolean animate) {
        for (int i = 0; i < pages.length; i++) {
            pages[i].animate().cancel();
            pages[i].setAlpha(1f);
            pages[i].setTranslationY(0f);
            pages[i].setVisibility(i == selectedTab ? View.VISIBLE : View.GONE);
        }
        navigation.select(selectedTab);
        renderAudioControls();
        scroller.scrollTo(0, 0);
        int tab = selectedTab;
        ScrollView current = scroller;
        current.post(() -> {
            if (scroller == current && selectedTab == tab) current.scrollTo(0, tabScroll[tab]);
        });
        if (animate) {
            pages[tab].setAlpha(.72f);
            pages[tab].setTranslationY(dp(5));
            pages[tab].animate().alpha(1f).translationY(0f).setDuration(165).start();
        }
    }

    @Override protected void onSaveInstanceState(Bundle state) {
        if (scroller != null) tabScroll[selectedTab] = scroller.getScrollY();
        state.putInt("selectedTab", selectedTab);
        state.putIntArray("tabScroll", tabScroll);
        super.onSaveInstanceState(state);
    }

    @Override public void onBackPressed() {
        if (selectedTab != 0) selectTab(0);
        else super.onBackPressed();
    }

    private int dp(int value) { return style.dp(value); }

    private void openQrCamera() {
        startActivityForResult(new Intent(this, QrScannerActivity.class), REQUEST_QR_SCAN);
    }

    private void pastePairing() {
        EditText input = new EditText(this);
        input.setSingleLine(true);
        input.setHint("Enlace o código del QR");
        input.setTextColor(style.text);
        input.setHintTextColor(style.muted);
        input.setBackgroundTintList(ColorStateList.valueOf(style.primary));
        LinearLayout dialogContent = style.column();
        dialogContent.setPadding(dp(24), dp(12), dp(24), dp(12));
        dialogContent.addView(input);
        AlertDialog dialog = new AlertDialog.Builder(this).setTitle("Conectar al PC")
                .setView(dialogContent)
                .setPositiveButton("Conectar", (window, which) -> processQr(input.getText().toString().trim()))
                .setNegativeButton("Cancelar", null).create();
        dialog.setOnShowListener(window -> {
            dialog.getWindow().setBackgroundDrawable(style.shape(style.surface, 28));
            dialog.getButton(AlertDialog.BUTTON_POSITIVE).setTextColor(style.primary);
            dialog.getButton(AlertDialog.BUTTON_NEGATIVE).setTextColor(style.primary);
        });
        dialog.show();
    }

    private void showStatus(String message) {
        setChangedText(status, message);
    }

    private void updateStatus() {
        connectShortcut.setVisibility(pairing.isEmpty() ? View.VISIBLE : View.GONE);
        boolean windowsDirect = DirectWifi.credentials != null;
        boolean restricted = windowsDirect && DirectWifi.internetRestricted;
        retryButton.setVisibility(!restricted && (!p2pToken.isEmpty() || windowsDirect)
                && pairing.isEmpty() ? View.VISIBLE : View.GONE);
        connectWithoutInternet.setVisibility(restricted ? View.VISIBLE : View.GONE);
        forgetDevice.setVisibility(!pairing.isEmpty() || windowsDirect || !p2pToken.isEmpty() ? View.VISIBLE : View.GONE);
        renderAudioControls();
        setChangedText(connectionLabel, restricted
                ? "Para conservar Internet, cambia el PC a Wi-Fi local y escanea el nuevo QR."
                : !p2pToken.isEmpty() || windowsDirect ? "Wi-Fi Direct · Sin router"
                : pairing.isEmpty() ? "Wi-Fi Direct o Wi-Fi local" : "Wi-Fi local · " + Uri.parse(pairing).getHost());
        if (audioRequested) {
            showStatus("Conectado".equals(AudioService.connectionStatus)
                    ? AudioService.playbackPaused ? "Pausado" : AudioService.mode : AudioService.connectionStatus);
            return;
        }
        showStatus(pairing.isEmpty() ?
                (windowsDirect ? DirectWifi.status : p2pToken.isEmpty() ? "Escanea el QR del PC para conectar." :
                        (p2pStatus.isEmpty() ? "P2P: esperando conexión directa del PC…" : p2pStatus)) :
                ((!p2pToken.isEmpty() || windowsDirect) ? "PC enlazado: " : "PC guardado: ") + Uri.parse(pairing).getHost());
    }

    private void confirmConnectionWithoutInternet() {
        DirectWifi.Credentials target = DirectWifi.credentials;
        if (target == null || !DirectWifi.internetRestricted) return;
        AlertDialog dialog = new AlertDialog.Builder(this)
                .setTitle("¿Conectar por Wi-Fi Direct?")
                .setMessage("El teléfono podría perder Internet durante esta conexión. "
                        + "El permiso solo se aplica a este intento.")
                .setNegativeButton("Cancelar", null)
                .setPositiveButton("Conectar", (window, which) -> {
                    if (target != DirectWifi.credentials || !DirectWifi.internetRestricted) return;
                    DirectWifi.connect(this, true);
                    p2pHandler.removeCallbacks(directRefresh);
                    refreshDirectWifi();
                }).create();
        dialog.setOnShowListener(window -> {
            dialog.getWindow().setBackgroundDrawable(style.shape(style.surface, 28));
            dialog.getButton(AlertDialog.BUTTON_POSITIVE).setTextColor(style.primary);
            dialog.getButton(AlertDialog.BUTTON_NEGATIVE).setTextColor(style.primary);
        });
        dialog.show();
    }

    private void setP2pStatus(String message) {
        p2pStatus = message;
        updateStatus();
    }

    private void begin(String action) {
        if (DirectWifi.credentials != null) pairing = DirectWifi.pairing();
        if (pairing.isEmpty()) {
            Toast.makeText(this, DirectWifi.credentials != null ? "Espera a que Android se una a la red del PC" :
                    p2pToken.isEmpty() ? "Primero escanea el QR del PC" :
                    "Busca y conecta este celular desde el PC", Toast.LENGTH_LONG).show();
            return;
        }
        pendingAction = action;
        if (!AudioService.PLAY.equals(action) && checkSelfPermission(Manifest.permission.RECORD_AUDIO)
                != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(new String[]{Manifest.permission.RECORD_AUDIO}, REQUEST_RECORD);
            return;
        }
        if (AudioService.SEND_INTERNAL.equals(action)) {
            MediaProjectionManager manager = getSystemService(MediaProjectionManager.class);
            startActivityForResult(manager.createScreenCaptureIntent(), REQUEST_PROJECTION);
            return;
        }
        startAudio(action, 0, null);
    }

    private void startAudio(String action, int resultCode, Intent projectionData) {
        getPreferences(MODE_PRIVATE).edit().putInt("buffer", bufferSpinner.getSelectedItemPosition()).apply();
        Intent intent = new Intent(this, AudioService.class).setAction(action);
        intent.putExtra("pairing", pairing);
        intent.putExtra("directNetwork", DirectWifi.credentials != null);
        intent.putExtra("buffer", bufferSpinner.getSelectedItemPosition());
        intent.putExtra("volume", volumeBar.getProgress() / 100f);
        if (projectionData != null) {
            intent.putExtra("projectionCode", resultCode);
            intent.putExtra("projectionData", projectionData);
        }
        audioRequested = true;
        AudioService.connectionStatus = "Conectando";
        startForegroundService(intent);
        showStatus("Conectando con el PC…");
        audioHandler.removeCallbacksAndMessages(null);
        audioHandler.postDelayed(this::refreshAudioStatus, 700);
    }

    private void refreshAudioStatus() {
        if (!audioRequested) return;
        String state = AudioService.connectionStatus;
        renderAudioControls();
        if ("Conectado".equals(state)) {
            showStatus(AudioService.playbackPaused ? "Pausado" : AudioService.mode);
        } else if ("Conectando".equals(state) || state.startsWith("Reconectando")) {
            showStatus(state);
        } else {
            showStatus(state);
            audioRequested = false;
            return;
        }
        audioHandler.postDelayed(this::refreshAudioStatus, selectedTab == 0 ? 160 : 700);
    }

    @Override protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode == REQUEST_QR_SCAN) {
            if (resultCode == RESULT_OK && data != null) {
                String text = data.getStringExtra("qr");
                if (text != null) processQr(text);
            }
            return;
        }
        if (requestCode == REQUEST_PROJECTION && resultCode == RESULT_OK && data != null) {
            startAudio(AudioService.SEND_INTERNAL, resultCode, data);
        }
    }

    private void processQr(String text) {
        Uri uri = Uri.parse(text);
        String profile = uri.isHierarchical() ? uri.getQueryParameter("profile") : null;
        if ("redmiaudio".equals(uri.getScheme()) && "p2p".equals(uri.getHost())
                && uri.getPathSegments().size() == 1) {
            if (uri.getQueryParameter("ssid") != null || uri.getQueryParameter("key") != null) {
                try {
                    DirectWifi.Credentials credentials = DirectWifi.Credentials.from(uri);
                    stopForNewPairing();
                    stopP2pListener();
                    p2pToken = "";
                    p2pPeer = "";
                    pairing = "";
                    getPreferences(MODE_PRIVATE).edit().remove("pairing")
                            .remove("p2pToken").remove("p2pPeer").apply();
                    DirectWifi.disconnect();
                    DirectWifi.credentials = credentials;
                    applyQrProfile(profile);
                    startP2p();
                } catch (IllegalArgumentException error) {
                    Toast.makeText(this, error.getMessage(), Toast.LENGTH_LONG).show();
                }
                return;
            }
            String token = uri.getLastPathSegment();
            String peer = uri.getQueryParameter("peer");
            if (peer == null) peer = "";
            if (!P2pPairing.isValid(token, peer)) {
                Toast.makeText(this, "Ese QR de Wi-Fi Direct no es válido", Toast.LENGTH_LONG).show();
                return;
            }
            stopForNewPairing();
            DirectWifi.disconnect();
            p2pToken = token;
            p2pPeer = peer;
            p2pStatus = "";
            pairing = "";
            getPreferences(MODE_PRIVATE).edit().putString("p2pToken", p2pToken)
                    .putString("p2pPeer", p2pPeer).remove("pairing").apply();
            applyQrProfile(profile);
            updateStatus();
            startP2p();
        } else if (("http".equals(uri.getScheme()) || "https".equals(uri.getScheme()))
                && uri.getHost() != null && uri.getPathSegments().size() == 1) {
            stopForNewPairing();
            DirectWifi.disconnect();
            stopP2pListener();
            pairing = uri.buildUpon().clearQuery().build().toString();
            p2pToken = "";
            p2pPeer = "";
            getPreferences(MODE_PRIVATE).edit().putString("pairing", pairing)
                    .remove("p2pToken").remove("p2pPeer").apply();
            applyQrProfile(profile);
            updateStatus();
        } else {
            Toast.makeText(this, "Ese QR no es de ReExAudio", Toast.LENGTH_LONG).show();
        }
    }

    private void applyQrProfile(String profile) {
        int index = "performance".equals(profile) ? 0 : "balanced".equals(profile) ? 1
                : "quality".equals(profile) ? 2 : -1;
        if (index >= 0) {
            getPreferences(MODE_PRIVATE).edit().putInt("buffer", index).apply();
            bufferSpinner.setSelection(index);
        }
    }

    private void stopForNewPairing() {
        if (!"Detenido".equals(AudioService.mode)) {
            stopService(new Intent(this, AudioService.class));
        }
        audioRequested = false;
        audioHandler.removeCallbacksAndMessages(null);
    }

    @Override public void onRequestPermissionsResult(int requestCode, String[] permissions, int[] results) {
        super.onRequestPermissionsResult(requestCode, permissions, results);
        if (requestCode == REQUEST_P2P && checkSelfPermission(p2pPermission()) == PackageManager.PERMISSION_GRANTED) {
            startP2p();
        } else if (requestCode == REQUEST_P2P) {
            String message = "Concede el permiso de Wi-Fi a ReExAudio y vuelve a intentar.";
            if (DirectWifi.credentials != null) DirectWifi.status = message;
            setP2pStatus(message);
        } else if (requestCode == REQUEST_RECORD && results.length > 0 && results[0] == PackageManager.PERMISSION_GRANTED) {
            begin(pendingAction);
        } else if (requestCode == REQUEST_RECORD) {
            Toast.makeText(this, "Se necesita permiso de audio para enviar sonido al PC", Toast.LENGTH_LONG).show();
        }
    }

    @Override protected void onResume() {
        super.onResume();
        if (status != null) {
            audioRequested = audioRequested || !"Detenido".equals(AudioService.mode);
            audioHandler.removeCallbacksAndMessages(null);
            updateStatus();
            if (audioRequested) audioHandler.postDelayed(this::refreshAudioStatus, 700);
            if (DirectWifi.credentials != null) {
                p2pHandler.removeCallbacks(directRefresh);
                refreshDirectWifi();
            }
        }
    }

    @Override protected void onPause() {
        audioHandler.removeCallbacksAndMessages(null);
        p2pHandler.removeCallbacks(directRefresh);
        super.onPause();
    }

    @Override protected void onDestroy() {
        stopP2pListener();
        if (p2pChannel != null) p2pChannel.close();
        super.onDestroy();
    }

    private void stopP2pListener() {
        ++p2pGeneration;
        p2pHandler.removeCallbacksAndMessages(null);
        ServerSocket server = p2pServer;
        p2pServer = null;
        if (server != null) try { server.close(); } catch (IOException ignored) {}
    }

    private final Runnable directRefresh = this::refreshDirectWifi;

    private void refreshDirectWifi() {
        if (DirectWifi.credentials == null) return;
        pairing = DirectWifi.pairing();
        updateStatus();
        p2pHandler.postDelayed(directRefresh, 750);
    }

    private void startP2p() {
        boolean windowsDirect = DirectWifi.credentials != null;
        if (!windowsDirect && !P2pPairing.isValid(p2pToken, p2pPeer)) {
            setP2pStatus("Escanea el QR del PC actualizado para conectar.");
            return;
        }
        String permission = p2pPermission();
        if (checkSelfPermission(permission) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(Build.VERSION.SDK_INT >= 33 ? new String[]{permission}
                    : new String[]{Manifest.permission.ACCESS_COARSE_LOCATION, permission}, REQUEST_P2P);
            return;
        }
        if (windowsDirect) {
            DirectWifi.connect(this);
            p2pHandler.removeCallbacks(directRefresh);
            refreshDirectWifi();
            return;
        }
        pairing = "";
        updateStatus();
        int generation = ++p2pGeneration;
        p2pHandler.removeCallbacksAndMessages(null);
        if (!startPairingServer()) return;
        try {
            if (p2pManager == null) p2pManager = getSystemService(WifiP2pManager.class);
            WifiP2pManager manager = p2pManager;
            if (manager == null) {
                setP2pStatus("Este celular no ofrece Wi‑Fi Direct. Usa Red local en el PC.");
                return;
            }
            if (p2pChannel == null) p2pChannel = manager.initialize(this, getMainLooper(), () -> {
                p2pChannel = null;
                ++p2pGeneration;
                p2pHandler.removeCallbacksAndMessages(null);
                setP2pStatus("Wi-Fi Direct se desconectó. Pulsa Reintentar.");
            });
            WifiP2pManager.Channel channel = p2pChannel;
            if (channel == null) {
                setP2pStatus("No se pudo iniciar Wi‑Fi Direct. Usa Red local en el PC.");
                return;
            }
            setP2pStatus("Preparando Wi-Fi Direct. Pulsa Buscar celular en el PC.");
            Runnable prepare = () -> manager.requestGroupInfo(channel, group -> {
                if (generation != p2pGeneration) return;
                if (group == null) {
                    discoverPc(manager, channel, generation);
                } else {
                    manager.removeGroup(channel, new WifiP2pManager.ActionListener() {
                        public void onSuccess() { discoverPc(manager, channel, generation); }
                        public void onFailure(int reason) {
                            if (generation == p2pGeneration)
                                setP2pStatus("No se pudo reiniciar Wi‑Fi Direct (" + reason + "). Reintenta.");
                        }
                    });
                }
            });
            manager.cancelConnect(channel, new WifiP2pManager.ActionListener() {
                public void onSuccess() { if (generation == p2pGeneration) prepare.run(); }
                public void onFailure(int reason) { if (generation == p2pGeneration) prepare.run(); }
            });
        } catch (RuntimeException error) {
            android.util.Log.e("ReExAudio", "Wi-Fi Direct failed", error);
            setP2pStatus("No se pudo iniciar Wi‑Fi Direct: " + error.getMessage());
        }
    }

    private boolean startPairingServer() {
        try {
            ServerSocket previous = p2pServer;
            if (previous != null) previous.close();
            ServerSocket server = new ServerSocket(53318);
            p2pServer = server;
            String token = p2pToken;
            new Thread(() -> {
                try {
                    while (!server.isClosed()) {
                        try (Socket client = server.accept()) {
                            client.setSoTimeout(5000);
                            String received = new BufferedReader(new InputStreamReader(client.getInputStream()))
                                    .readLine();
                            if (!token.equals(received)) continue;
                            String pcAddress = client.getInetAddress().getHostAddress();
                            client.getOutputStream().write("OK\n".getBytes());
                            runOnUiThread(() -> {
                                if (server != p2pServer) return;
                                pairing = "http://" + pcAddress + ":53317/" + token;
                                p2pHandler.removeCallbacksAndMessages(null);
                                updateStatus();
                            });
                        } catch (IOException error) {
                            if (server.isClosed()) break;
                            // An unrelated or stalled client must not stop pairing.
                        }
                    }
                } catch (Exception error) {
                    if (server == p2pServer)
                        runOnUiThread(() -> setP2pStatus("P2P: " + error.getMessage()));
                } finally {
                    if (server == p2pServer) p2pServer = null;
                    try { server.close(); } catch (IOException ignored) {}
                }
            }, "ReExAudioPairing").start();
            return true;
        } catch (IOException error) {
            setP2pStatus("No se pudo escuchar la conexión P2P: " + error.getMessage());
            return false;
        }
    }

    private void discoverPc(WifiP2pManager manager, WifiP2pManager.Channel channel,
                                int generation) {
        if (generation != p2pGeneration) return;
        if (checkSelfPermission(p2pPermission()) != PackageManager.PERMISSION_GRANTED) {
            setP2pStatus("Concede el permiso de Wi-Fi Direct y vuelve a intentar.");
            return;
        }
        // NetworkManager negotiates a new group (join=false). Creating an
        // autonomous group here prevents that negotiation on some phones.
        manager.discoverPeers(channel, new WifiP2pManager.ActionListener() {
            public void onSuccess() {
                if (generation != p2pGeneration) return;
                if (p2pPeer.isEmpty()) {
                    // The PC discovers and initiates the Wi-Fi Direct connection.
                    setP2pStatus("En el PC, pulsa Buscar celular, selecciona este teléfono y pulsa Conectar celular.");
                    pollGroup(manager, channel, generation, 0);
                } else {
                    setP2pStatus("Buscando el PC del QR. En el PC pulsa Buscar celular y luego Conectar celular.");
                    pollPc(manager, channel, generation, 0);
                }
            }
            public void onFailure(int reason) {
                if (generation == p2pGeneration)
                    setP2pStatus("No se pudo buscar el PC (" + reason + "). Activa Wi-Fi y Ubicación, y reintenta.");
            }
        });
    }

    private String p2pPermission() {
        return Build.VERSION.SDK_INT >= 33 ? Manifest.permission.NEARBY_WIFI_DEVICES :
                Manifest.permission.ACCESS_FINE_LOCATION;
    }

    private void pollPc(WifiP2pManager manager, WifiP2pManager.Channel channel,
                        int generation, int attempt) {
        if (generation != p2pGeneration || !pairing.isEmpty()) return;
        if (checkSelfPermission(p2pPermission()) != PackageManager.PERMISSION_GRANTED) {
            setP2pStatus("Se revocó el permiso de Wi-Fi Direct.");
            return;
        }
        if (attempt >= 40) {
            setP2pStatus("No encontré el PC del QR. Pulsa Buscar celular en el PC y Reintentar aquí.");
            return;
        }
        manager.requestPeers(channel, peers -> {
            if (generation != p2pGeneration || !pairing.isEmpty()) return;
            for (WifiP2pDevice peer : peers.getDeviceList()) {
                if (!p2pPeer.equalsIgnoreCase(peer.deviceAddress)) continue;
                WifiP2pConfig config = new WifiP2pConfig();
                config.deviceAddress = peer.deviceAddress;
                config.wps.setup = WpsInfo.PBC;
                config.groupOwnerIntent = 15;
                if (checkSelfPermission(p2pPermission()) != PackageManager.PERMISSION_GRANTED) {
                    setP2pStatus("Se revocó el permiso de Wi-Fi Direct.");
                    return;
                }
                manager.connect(channel, config, new WifiP2pManager.ActionListener() {
                    public void onSuccess() {
                        if (generation != p2pGeneration) return;
                        setP2pStatus("PC encontrado. Selecciona este teléfono y pulsa Conectar celular en el PC.");
                        pollGroup(manager, channel, generation, 0);
                    }
                    public void onFailure(int reason) {
                        if (generation == p2pGeneration)
                            setP2pStatus("No se pudo negociar con el PC (" + reason + "). Reintenta en ambos equipos.");
                    }
                });
                return;
            }
            p2pHandler.postDelayed(() -> pollPc(manager, channel, generation, attempt + 1), 1500);
        });
    }

    private void pollGroup(WifiP2pManager manager, WifiP2pManager.Channel channel,
                           int generation, int attempt) {
        if (generation != p2pGeneration || !pairing.isEmpty()) return;
        if (attempt >= 45) {
            setP2pStatus("El enlace no terminó. Pulsa Reintentar aquí y vuelve a conectar desde el PC.");
            return;
        }
        manager.requestConnectionInfo(channel, info -> {
            if (generation != p2pGeneration || !pairing.isEmpty()) return;
            if (info.groupFormed) {
                setP2pStatus("Enlace Wi-Fi Direct formado. Esperando confirmación del PC…");
            }
            p2pHandler.postDelayed(() -> pollGroup(manager, channel, generation, attempt + 1), 2000);
        });
    }
}
