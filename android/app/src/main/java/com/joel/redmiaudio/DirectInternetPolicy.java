package com.joel.redmiaudio;

/** A local-only request can replace Internet Wi-Fi on single-STA Android devices. */
final class DirectInternetPolicy {
    private DirectInternetPolicy() {}

    static boolean canJoin(boolean preserve, boolean validatedWifi, boolean concurrentLocalWifi) {
        return !preserve || !validatedWifi || concurrentLocalWifi;
    }
}
