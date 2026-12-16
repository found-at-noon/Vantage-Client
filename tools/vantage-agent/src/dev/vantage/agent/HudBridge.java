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
    private static final boolean[] INPUT_STATES = new boolean[8];
    private static boolean visible = true;
    private static boolean lastKeyDown;
    private static boolean lastGameValid;
    private static long lastLayoutModified = Long.MIN_VALUE;
    private static long lastGamePollNanos;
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
        if (ENABLED) {
            String nonce = System.getProperty("vantage.hud.nonce");
            if (nonce != null && !nonce.isEmpty()) {
                try {
                    nativeStartIpc(nonce);
                } catch (Throwable ignored) {
                    // Layout file polling remains the fallback.
                }
            }
        }
    }

    private HudBridge() {}

    private static void updateInput(int key, boolean pressed) {
        if (!ENABLED || key < 0 || key >= INPUT_STATES.length) {
            return;
        }
        if (INPUT_STATES[key] == pressed) {
            return;
        }
        INPUT_STATES[key] = pressed;
        try {
            nativeInput(key, pressed);
        } catch (Throwable ignored) {
            // Never let input telemetry break a frame.
        }
    }

    /** LWJGL 2/3 keyboard/mouse state as a boolean. */
    public static void inputBool(int key, boolean pressed) {
        updateInput(key, pressed);
    }

    /** LWJGL 3 GLFW state as an int (non-zero means pressed). */
    public static void inputInt(int key, int state) {
        updateInput(key, state != 0);
    }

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

    private static void updateGameState() {
        long now = System.nanoTime();
        if (now - lastGamePollNanos < 75_000_000L) {
            return;
        }
        lastGamePollNanos = now;
        try {
            float[] state = GameStateProbe.read();
            if (state != null) {
                lastGameValid = true;
                nativeGameState(
                        true,
                        state[0],
                        state[1],
                        state[2],
                        (int) state[3],
                        (int) state[4],
                        state[5]);
            } else if (lastGameValid) {
                lastGameValid = false;
                nativeGameState(false, 0.0f, 0.0f, 0.0f, 0, 0, 0.0f);
            }
        } catch (Throwable ignored) {
            // Game-state widgets stay hidden if the adapter cannot read them.
        }
    }

    public static void frame() {
        if (!ENABLED) {
            return;
        }
        refreshLayout();
        updateGameState();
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
        updateGameState();
        try {
            nativeFrameOverlay(FrameCounters.currentFps(), visible);
        } catch (Throwable ignored) {
            // Never let the overlay break a frame.
        }
    }

    /**
     * Reads coordinates, armor and entity reach from Fabric's intermediary
     * client classes. Returns null when unavailable (other loaders or menus).
     */
    private static final class GameStateProbe {
        private static boolean initialized;
        private static boolean unavailable;
        private static long nextRetryNanos;
        private static java.lang.reflect.Method getInstance;
        private static java.lang.reflect.Field playerField;
        private static java.lang.reflect.Field worldField;
        private static java.lang.reflect.Field crosshairField;
        private static java.lang.reflect.Method getX;
        private static java.lang.reflect.Method getY;
        private static java.lang.reflect.Method getZ;
        private static java.lang.reflect.Method getEyeY;
        private static java.lang.reflect.Method getArmor;
        private static java.lang.reflect.Method getEquippedStack;
        private static java.lang.reflect.Field[] armorSlotFields;
        private static java.lang.reflect.Method stackEmpty;
        private static java.lang.reflect.Method stackMaxDamage;
        private static java.lang.reflect.Method stackDamage;
        private static Class<?> entityHitResultClass;
        private static java.lang.reflect.Method hitResultPos;
        private static java.lang.reflect.Field vecX;
        private static java.lang.reflect.Field vecY;
        private static java.lang.reflect.Field vecZ;

        private GameStateProbe() {}

        private static Class<?> load(String name, ClassLoader loader) {
            try {
                return Class.forName(name, false, loader);
            } catch (Throwable ignored) {
                return null;
            }
        }

        private static boolean initialize() {
            try {
                ClassLoader loader = Thread.currentThread().getContextClassLoader();
                if (loader == null) {
                    loader = ClassLoader.getSystemClassLoader();
                }
                Class<?> clientClass = load("net.minecraft.class_310", loader);
                if (clientClass == null) {
                    loader = ClassLoader.getSystemClassLoader();
                    clientClass = load("net.minecraft.class_310", loader);
                }
                if (clientClass == null) {
                    return false;
                }
                Class<?> playerClass = Class.forName("net.minecraft.class_746", false, loader);
                Class<?> hitResultClass = Class.forName("net.minecraft.class_239", false, loader);
                Class<?> entityHitResult =
                        Class.forName("net.minecraft.class_3966", false, loader);
                Class<?> vecClass = Class.forName("net.minecraft.class_243", false, loader);
                Class<?> slotClass = Class.forName("net.minecraft.class_1304", false, loader);
                Class<?> stackClass = Class.forName("net.minecraft.class_1799", false, loader);
                getInstance = clientClass.getMethod("method_1551");
                playerField = clientClass.getField("field_1724");
                worldField = clientClass.getField("field_1687");
                crosshairField = clientClass.getField("field_1765");
                getX = playerClass.getMethod("method_23317");
                getY = playerClass.getMethod("method_23318");
                getZ = playerClass.getMethod("method_23321");
                getEyeY = playerClass.getMethod("method_23320");
                getArmor = playerClass.getMethod("method_6014");
                getEquippedStack = playerClass.getMethod("method_6118", slotClass);
                armorSlotFields =
                        new java.lang.reflect.Field[] {
                            slotClass.getField("field_6166"), // feet
                            slotClass.getField("field_6172"), // legs
                            slotClass.getField("field_6174"), // chest
                            slotClass.getField("field_6169") // head
                        };
                stackEmpty = stackClass.getMethod("method_7960");
                stackMaxDamage = stackClass.getMethod("method_7936");
                stackDamage = stackClass.getMethod("method_7919");
                entityHitResultClass = entityHitResult;
                hitResultPos = hitResultClass.getMethod("method_17784");
                vecX = vecClass.getField("field_1352");
                vecY = vecClass.getField("field_1351");
                vecZ = vecClass.getField("field_1350");
                initialized = true;
                return true;
            } catch (Throwable ignored) {
                return false;
            }
        }

        static float[] read() {
            long now = System.nanoTime();
            if (unavailable && now < nextRetryNanos) {
                return null;
            }
            unavailable = false;
            try {
                if (!initialized && !initialize()) {
                    unavailable = true;
                    nextRetryNanos = now + 5_000_000_000L;
                    return null;
                }
                Object client = getInstance.invoke(null);
                if (client == null) {
                    return null;
                }
                Object world = worldField.get(client);
                Object player = playerField.get(client);
                if (world == null || player == null) {
                    return null;
                }
                double px = ((Number) getX.invoke(player)).doubleValue();
                double py = ((Number) getY.invoke(player)).doubleValue();
                double pz = ((Number) getZ.invoke(player)).doubleValue();
                double eyeY = ((Number) getEyeY.invoke(player)).doubleValue();
                int armorPoints = ((Number) getArmor.invoke(player)).intValue();
                int durability = 0;
                for (java.lang.reflect.Field slotField : armorSlotFields) {
                    Object slot = slotField.get(null);
                    Object stack = getEquippedStack.invoke(player, slot);
                    if (stack == null || ((Boolean) stackEmpty.invoke(stack)).booleanValue()) {
                        continue;
                    }
                    int maxDamage = ((Number) stackMaxDamage.invoke(stack)).intValue();
                    if (maxDamage <= 0) {
                        continue;
                    }
                    int damage = ((Number) stackDamage.invoke(stack)).intValue();
                    durability += Math.max(0, maxDamage - damage);
                }
                float reach = 0.0f;
                Object hit = crosshairField.get(client);
                if (hit != null && entityHitResultClass.isInstance(hit)) {
                    Object pos = hitResultPos.invoke(hit);
                    if (pos != null) {
                        double hx = ((Number) vecX.get(pos)).doubleValue();
                        double hy = ((Number) vecY.get(pos)).doubleValue();
                        double hz = ((Number) vecZ.get(pos)).doubleValue();
                        double dx = hx - px;
                        double dy = hy - eyeY;
                        double dz = hz - pz;
                        reach = (float) Math.sqrt(dx * dx + dy * dy + dz * dz);
                    }
                }
                return new float[] {
                    (float) Math.floor(px),
                    (float) Math.floor(py),
                    (float) Math.floor(pz),
                    (float) armorPoints,
                    (float) durability,
                    reach
                };
            } catch (Throwable ignored) {
                return null;
            }
        }
    }

    private static native void nativeConfigure(byte[] layout);

    private static native void nativeGameState(
            boolean valid,
            float x,
            float y,
            float z,
            int armor,
            int durability,
            float reach);

    private static native void nativeStartIpc(String nonce);

    private static native void nativeInput(int key, boolean pressed);

    private static native void nativeFrame(float fps, boolean visible);

    private static native void nativeFrameOverlay(float fps, boolean visible);

    private static native boolean nativeRightShiftDown();
}
