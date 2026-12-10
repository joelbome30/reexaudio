package com.joel.redmiaudio;

/** A Windows QR has no peer MAC because Windows discovers and initiates the link. */
final class P2pPairing {
    private P2pPairing() {}

    static boolean isValid(String token, String peer) {
        return token != null && token.matches("[A-Za-z0-9_-]+")
                && peer != null
                && (peer.isEmpty() || peer.matches("(?i)[0-9a-f]{2}(:[0-9a-f]{2}){5}"));
    }
}
