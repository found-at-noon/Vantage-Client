package org.polyfrost.oneconfig.api.notifications.v1;

/**
 * Minimal notification sink used by Polydium when a Vulkan-only feature is
 * requested on a non-Vulkan context.
 */
public final class Notifications {
    private Notifications() {
    }

    public static Notification info(String title, String content, float duration) {
        return new Notification();
    }

    public static Notification info(String title, String content, long duration) {
        return new Notification();
    }
}
