package com.joel.redmiaudio;

import android.content.Context;
import android.net.ConnectivityManager;
import android.net.LinkAddress;
import android.net.LinkProperties;
import android.net.Network;
import android.net.NetworkCapabilities;
import android.net.NetworkRequest;
import android.net.RouteInfo;
import android.net.Uri;
import android.net.wifi.WifiManager;
import android.net.wifi.WifiNetworkSpecifier;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import java.net.Inet4Address;
import java.net.InetAddress;
import java.net.HttpURLConnection;
import java.net.Proxy;
import java.net.URL;

/** Keeps the local-only network available to the audio service while the app is in the background. */
final class DirectWifi {
    record Credentials(String token, String ssid, String password) {
        static Credentials from(Uri uri) {
            String token = uri.getLastPathSegment();
            String ssid = uri.getQueryParameter("ssid");
            String password = uri.getQueryParameter("key");
            if (!P2pPairing.isValid(token, "") || ssid == null || !ssid.matches("DIRECT-ReExAudio-[0-9a-f]{8}")
                    || password == null || !password.matches("[0-9a-f]{32}")) {
                throw new IllegalArgumentException("Escanea un QR válido de ReExAudio para Windows.");
            }
            return new Credentials(token, ssid, password);
        }
    }

    private record Link(Network network, String pairing) {}
    private static final Handler MAIN = new Handler(Looper.getMainLooper());
    private static ConnectivityManager manager;
    private static ConnectivityManager.NetworkCallback callback;
    private static volatile Link link;
    private static Link checking;
    private static Runnable internetCheck;
    static Credentials credentials;
    static String status = "";
    static volatile boolean internetRestricted;
    private static boolean temporaryConnection;

    private DirectWifi() {}

    static String pairing() { Link current = link; return current == null ? "" : current.pairing(); }

    static Network networkFor(String pairing) {
        Link current = link;
        return current != null && current.pairing().equals(pairing) ? current.network() : null;
    }

    static void disconnect() {
        releaseRequest();
        credentials = null;
        status = "";
        internetRestricted = false;
    }

    private static void releaseRequest() {
        temporaryConnection = false;
        if (internetCheck != null) {
            MAIN.removeCallbacks(internetCheck);
            internetCheck = null;
        }
        if (callback != null) {
            try { manager.unregisterNetworkCallback(callback); }
            catch (IllegalArgumentException ignored) {
                // A request can expire before its onUnavailable callback runs.
            }
            callback = null;
        }
        link = null;
        checking = null;
    }

    static void connect(Context context) {
        connect(context, false);
    }

    static void connect(Context context, boolean allowWithoutInternet) {
        releaseRequest();
        internetRestricted = false;
        Credentials target = credentials;
        if (target == null) return;
        manager = context.getApplicationContext().getSystemService(ConnectivityManager.class);
        try {
            boolean preserve = !allowWithoutInternet && context.getSharedPreferences("connectivity", Context.MODE_PRIVATE)
                    .getBoolean("preserveInternet", true);
            WifiManager wifi = context.getApplicationContext().getSystemService(WifiManager.class);
            boolean concurrent = Build.VERSION.SDK_INT >= 31 && wifi != null
                    && wifi.isStaConcurrencyForLocalOnlyConnectionsSupported();
            if (!DirectInternetPolicy.canJoin(preserve, hasInternet(true), concurrent)) {
                status = "Este teléfono no puede mantener dos redes Wi-Fi a la vez. "
                        + "Usa Wi-Fi local en el PC para conservar Internet.";
                internetRestricted = true;
                return;
            }
            final boolean watchInternet = preserve && hasInternet(false);
            status = "Conectando a la red del PC… Acepta el aviso de Android si aparece.";
            WifiNetworkSpecifier specifier = new WifiNetworkSpecifier.Builder()
                    .setSsid(target.ssid()).setWpa2Passphrase(target.password()).build();
            NetworkRequest request = new NetworkRequest.Builder()
                    .addTransportType(NetworkCapabilities.TRANSPORT_WIFI)
                    .removeCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
                    .setNetworkSpecifier(specifier).build();
            ConnectivityManager.NetworkCallback pending = new ConnectivityManager.NetworkCallback() {
                @Override public void onAvailable(Network network) {
                    if (callback == this && watchInternet) monitorInternet(this);
                }

                @Override public void onLinkPropertiesChanged(Network network, LinkProperties properties) {
                    if (callback != this) return;
                    String address = pcAddress(properties);
                    if (address == null) {
                        link = null;
                        checking = null;
                        status = "Conectado a la red directa. Esperando la dirección del PC…";
                        return;
                    }
                    Link candidate = new Link(network, "http://" + address + ":53317/" + target.token());
                    if (candidate.equals(link) || candidate.equals(checking)) return;
                    link = null;
                    checking = candidate;
                    status = "Red directa conectada. Comprobando ReExAudio en el PC…";
                    checkServer(candidate);
                }

                @Override public void onLost(Network network) {
                    if (callback != this) return;
                    if (link != null && !link.network().equals(network)) return;
                    if (temporaryConnection) {
                        releaseRequest();
                        status = "La red directa se desconectó. Puedes volver a intentar el emparejamiento.";
                        return;
                    }
                    link = null;
                    checking = null;
                    status = "Se perdió la red del PC. Acerca el teléfono y vuelve a escanear o pulsa Reintentar.";
                }

                @Override public void onUnavailable() {
                    if (callback != this) return;
                    // Android releases timed-out network requests automatically.
                    callback = null;
                    temporaryConnection = false;
                    if (internetCheck != null) MAIN.removeCallbacks(internetCheck);
                    internetCheck = null;
                    link = null;
                    checking = null;
                    status = "Android no pudo unirse a la red del PC. Mantén abierto el QR y reintenta.";
                }
            };
            manager.requestNetwork(request, pending, MAIN, 35_000);
            callback = pending;
            temporaryConnection = allowWithoutInternet;
            if (allowWithoutInternet) {
                MAIN.postDelayed(() -> {
                    if (callback != pending || link != null) return;
                    releaseRequest();
                    status = "No se pudo enlazar el PC a tiempo. La red directa se desconectó.";
                }, 45_000);
            }
        } catch (RuntimeException error) {
            status = "No se pudo solicitar la red directa. Comprueba el Wi-Fi y los permisos de ReExAudio.";
        }
    }

    static void endTemporaryConnection() {
        if (!temporaryConnection) return;
        releaseRequest();
        status = "Red directa desconectada. Pulsa Reintentar para volver a conectarte.";
    }

    private static boolean hasInternet(boolean wifiOnly) {
        if (manager == null) return false;
        if (!wifiOnly) {
            Network active = manager.getActiveNetwork();
            return active != null && validated(manager.getNetworkCapabilities(active), false);
        }
        for (Network network : manager.getAllNetworks()) {
            if (validated(manager.getNetworkCapabilities(network), true)) return true;
        }
        return false;
    }

    private static boolean validated(NetworkCapabilities caps, boolean wifiOnly) {
        return caps != null && caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED)
                && (!wifiOnly || caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI));
    }

    private static void monitorInternet(ConnectivityManager.NetworkCallback request) {
        if (internetCheck != null) return;
        internetCheck = new Runnable() {
            private int missed;
            @Override public void run() {
                if (callback != request) { internetCheck = null; return; }
                missed = hasInternet(false) ? 0 : missed + 1;
                if (missed >= 2) {
                    status = "Android perdió Internet. Solté la red directa. Para conservar Internet, usa Wi-Fi local.";
                    internetRestricted = true;
                    releaseRequest();
                    return;
                }
                MAIN.postDelayed(this, 2500);
            }
        };
        MAIN.postDelayed(internetCheck, 2500);
    }

    private static void checkServer(Link candidate) {
        new Thread(() -> {
            boolean reachable = false;
            for (int attempt = 0; attempt < 3 && !reachable; attempt++) {
                HttpURLConnection connection = null;
                try {
                    connection = (HttpURLConnection) candidate.network().openConnection(
                            new URL(candidate.pairing()), Proxy.NO_PROXY);
                    connection.setInstanceFollowRedirects(false);
                    connection.setConnectTimeout(1500);
                    connection.setReadTimeout(1500);
                    connection.setRequestMethod("HEAD");
                    int code = connection.getResponseCode();
                    reachable = code == 200;
                    if (code == 404) break;
                } catch (java.io.IOException ignored) {
                    // The direct adapter may still be configuring its address.
                } finally {
                    if (connection != null) connection.disconnect();
                }
                if (!reachable && attempt < 2) android.os.SystemClock.sleep(400);
            }
            boolean ready = reachable;
            MAIN.post(() -> {
                if (checking != candidate) return;
                checking = null;
                if (ready) {
                    link = candidate;
                } else {
                    if (temporaryConnection) releaseRequest();
                    status = "ReExAudio no responde por la red directa. Comprueba que el audio esté iniciado y que Windows permita el acceso de la app a la red.";
                }
            });
        }, "ReExAudioDirectCheck").start();
    }

    private static String pcAddress(LinkProperties properties) {
        for (RouteInfo route : properties.getRoutes()) {
            InetAddress gateway = route.getGateway();
            if (route.isDefaultRoute() && gateway instanceof Inet4Address && !gateway.isAnyLocalAddress())
                return gateway.getHostAddress();
        }
        // Some versions of Android omit the default route from a local-only request.
        // Windows uses this subnet for its autonomous Wi-Fi Direct group.
        for (LinkAddress local : properties.getLinkAddresses()) {
            if (local.getPrefixLength() == 24
                    && local.getAddress() instanceof Inet4Address
                    && local.getAddress().getHostAddress().startsWith("192.168.137."))
                return "192.168.137.1";
        }
        return null;
    }
}
