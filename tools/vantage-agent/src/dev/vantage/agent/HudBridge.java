package dev.vantage.agent;

import java.io.File;
import java.nio.file.Files;

/**
 * Bridge between the injected frame hooks and the native `vantage-hud-core`
 * renderer. Loaded from the boot-classpath JAR so LWJGL and ModLauncher game
 * classloaders can reach it.
 */
public final class HudBridge {
    private static final boolean ENABLED;
    private static final File LAYOUT_FILE;
    private static boolean visible = true;
    private static boolean lastKeyDown;
    private static long lastLayoutModified = Long.MIN_VALUE;
    private static int framesUntilLayoutCheck;

    static {
        boolean loaded = false;
        String library = System.getProperty("vantage.hud.lib");
        if (library != null && !library.isEmpty()) {
            try {
                System.load(library);
                loaded = true;
            } catch (Throwable error) {
                System.err.println("[Vantage] HUD renderer failed to load: " + error);
            }
        }
        ENABLED = loaded;
        String layout = System.getProperty("vantage.hud.layout");
        LAYOUT_FILE = layout != null && !layout.isEmpty() ? new File(layout) : null;
    }

    private HudBridge() {}

    /** GLFW reports key state as an int (1 = pressed). */
    public static void keyHeld(int state) {
        keyHeld(state != 0);
    }

    /** LWJGL 2 reports key state as a boolean. */
    public static void keyHeld(boolean pressed) {
        if (!ENABLED) {
            return;
        }
        if (pressed && !lastKeyDown) {
            visible = !visible;
        }
        lastKeyDown = pressed;
    }

    private static void refreshLayout() {
        if (LAYOUT_FILE != null && --framesUntilLayoutCheck <= 0) {
            framesUntilLayoutCheck = 60;
            long modified = LAYOUT_FILE.lastModified();
            if (modified != lastLayoutModified) {
                lastLayoutModified = modified;
                try {
                    nativeConfigure(Files.readAllBytes(LAYOUT_FILE.toPath()));
                } catch (Throwable ignored) {
                    // Keep the previous layout if the launcher is mid-write.
                }
            }
        }
    }

    public static void frame() {
        if (!ENABLED) {
            return;
        }
        refreshLayout();
        try {
            nativeFrame(FrameCounters.currentFps(), visible);
        } catch (Throwable ignored) {
            // Never let the overlay break a frame.
        }
    }

    /** Vulkan present hooks: draw through the click-through Win32 overlay. */
    public static void frameVulkan() {
        if (!ENABLED) {
            return;
        }
        refreshLayout();
        boolean pressed = nativeRightShiftDown();
        if (pressed && !lastKeyDown) {
            visible = !visible;
        }
        lastKeyDown = pressed;
        try {
            nativeFrameOverlay(FrameCounters.currentFps(), visible);
        } catch (Throwable ignored) {
            // Never let the overlay break a frame.
        }
    }

    private static native void nativeConfigure(byte[] layout);

    private static native void nativeFrame(float fps, boolean visible);

    private static native void nativeFrameOverlay(float fps, boolean visible);

    private static native boolean nativeRightShiftDown();
}
