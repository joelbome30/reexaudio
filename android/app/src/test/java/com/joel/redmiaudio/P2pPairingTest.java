package com.joel.redmiaudio;

import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import org.junit.Test;

public class P2pPairingTest {
    @Test public void windowsQrWithoutPeerStartsDiscovery() {
        assertTrue(P2pPairing.isValid("0123456789abcdef", ""));
    }

    @Test public void linuxQrWithPeerKeepsExplicitPairing() {
        assertTrue(P2pPairing.isValid("token_123", "AA:bb:CC:dd:EE:ff"));
    }

    @Test public void missingTokenOrMalformedPeerIsRejected() {
        assertFalse(P2pPairing.isValid("", ""));
        assertFalse(P2pPairing.isValid("bad/token", ""));
        assertFalse(P2pPairing.isValid("token", "not-a-mac"));
        assertFalse(P2pPairing.isValid("token", null));
    }
}
