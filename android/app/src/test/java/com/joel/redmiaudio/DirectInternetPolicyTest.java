package com.joel.redmiaudio;

import org.junit.Test;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

public class DirectInternetPolicyTest {
    @Test public void singleStationKeepsInternetWifi() {
        assertFalse(DirectInternetPolicy.canJoin(true, true, false));
    }

    @Test public void concurrentPhoneCanUseBothLinks() {
        assertTrue(DirectInternetPolicy.canJoin(true, true, true));
    }

    @Test public void offlineUseAndExplicitOptOutStillWork() {
        assertTrue(DirectInternetPolicy.canJoin(true, false, false));
        assertTrue(DirectInternetPolicy.canJoin(false, true, false));
    }
}
