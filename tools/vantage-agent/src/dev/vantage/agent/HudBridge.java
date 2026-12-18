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
    private static final boolean DEBUG = Boolean.getBoolean("vantage.hud.debug");
    private static final boolean HIDE_HUD = Boolean.getBoolean("vantage.benchmark.hideHud");
    private static final boolean BENCHMARK_TIMED =
            Long.getLong("vantage.benchmark.seconds", 0L) > 0L;
    private static final String AUTO_WORLD =
            System.getProperty("vantage.benchmark.autoWorld", "");
    private static final double CAMERA_WARMUP_SECONDS =
            Math.max(0L, Long.getLong("vantage.benchmark.warmup", 10L));
    private static final float[] CAMERA_PARAMS =
            cameraParamsFor(System.getProperty("vantage.benchmark.camera", ""));
    private static final ThreadLocal<Boolean> GAME_FRAME_THREAD =
            ThreadLocal.withInitial(() -> false);
    private static final float CAMERA_DURATION_SECONDS =
            (float)
                    Math.max(
                            1L,
                            Long.getLong("vantage.benchmark.warmup", 10L)
                                    + Long.getLong("vantage.benchmark.seconds", 90L));
    private static final File LAYOUT_FILE;
    private static final boolean[] INPUT_STATES = new boolean[8];
    private static boolean visible = true;
    private static boolean lastKeyDown;
    private static boolean lastGameValid;
    private static long lastLayoutModified = Long.MIN_VALUE;
    private static long lastGamePollNanos;
    private static int framesUntilLayoutCheck;
    private static long lastBenchmarkStatsNanos;
    private static boolean benchmarkStatsValid;
    private static float benchmarkAvgFps;
    private static float benchmarkP1LowFps;
    private static float benchmarkPeakFps;
    private static float benchmarkP95Ms;
    private static float benchmarkP99Ms;
    private static float benchmarkSlowPct;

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

    /** Asks the native helper to post WM_CLOSE to the game window. */
    public static boolean requestClose() {
        if (!ENABLED) {
            return false;
        }
        try {
            return nativeRequestClose();
        } catch (Throwable ignored) {
            return false;
        }
    }

    /** Records the class loader that owns the running game's classes. */
    public static void observeGameClass(Class<?> gameClass) {
        if (gameClass != null) {
            GameStateProbe.setGameLoader(gameClass.getClassLoader());
        }
    }

    /**
     * Starts Forge's game event bus before quick-play starts the integrated
     * server. Forge otherwise starts it only when the loading overlay finishes,
     * dropping the server's reload event and leaving its loot modifier manager
     * uninitialized.
     */
    public static void startForgeEventBus(Class<?> forgeClass) {
        if (forgeClass == null) {
            return;
        }
        observeGameClass(forgeClass);
        try {
            Object bus = forgeClass.getField("EVENT_BUS").get(null);
            if (bus == null) {
                return;
            }
            java.lang.reflect.Method start = bus.getClass().getMethod("start");
            start.invoke(bus);
            if (DEBUG) {
                System.err.println("[Vantage] started Forge event bus for quick-play");
            }
        } catch (Throwable error) {
            if (DEBUG) {
                System.err.println("[Vantage] Forge event bus early start failed: " + error);
            }
        }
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

    private static boolean inEarlyDisplay() {
        for (StackTraceElement frame : Thread.currentThread().getStackTrace()) {
            if (frame.getClassName().startsWith("net.minecraftforge.fml.earlydisplay")) {
                return true;
            }
        }
        return false;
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
                FrameCounters.notifyWorldReady();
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

    private static void updateCamera() {
        if (CAMERA_PARAMS == null) {
            return;
        }
        float elapsed = FrameCounters.benchmarkElapsedSeconds();
        if (elapsed < 0.0f) {
            return;
        }
        GameStateProbe.applyCamera(elapsed, CAMERA_PARAMS, CAMERA_DURATION_SECONDS);
    }

    private static boolean updateBenchmarkOverlay() {
        if (!BENCHMARK_TIMED) {
            return false;
        }
        float elapsed = FrameCounters.benchmarkElapsedSeconds();
        if (elapsed < 0.0f) {
            benchmarkStatsValid = false;
            lastBenchmarkStatsNanos = 0L;
            if (ENABLED) {
                try {
                    nativeBenchmark(
                            false, false, 0.0f, 0.0f,
                            0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, false);
                } catch (Throwable ignored) {
                    // Overlay support is optional.
                }
            }
            return false;
        }
        float warmup = FrameCounters.benchmarkWarmupSeconds();
        float total = FrameCounters.benchmarkTotalSeconds();
        boolean recording = elapsed >= warmup;
        float remaining =
                recording
                        ? Math.max(0.0f, total - elapsed)
                        : Math.max(0.0f, warmup - elapsed);
        long now = System.nanoTime();
        if (!recording) {
            benchmarkStatsValid = false;
            lastBenchmarkStatsNanos = 0L;
        } else if (now - lastBenchmarkStatsNanos >= 500_000_000L) {
            lastBenchmarkStatsNanos = now;
            float[] stats = FrameCounters.benchmarkLiveStats();
            if (stats != null && stats.length >= 6) {
                benchmarkAvgFps = stats[0];
                benchmarkP1LowFps = stats[1];
                benchmarkPeakFps = stats[2];
                benchmarkP95Ms = stats[3];
                benchmarkP99Ms = stats[4];
                benchmarkSlowPct = stats[5];
                benchmarkStatsValid = true;
            }
        }
        if (ENABLED) {
            try {
                // Whole-second timer text keeps Vulkan layered-window redraws
                // tied to visible changes instead of every rendered frame.
                float displayRemaining = Math.max(0.0f, (float) Math.ceil(remaining));
                nativeBenchmark(
                        true,
                        recording,
                        displayRemaining,
                        FrameCounters.currentFps(),
                        benchmarkAvgFps,
                        benchmarkP1LowFps,
                        benchmarkPeakFps,
                        benchmarkP95Ms,
                        benchmarkP99Ms,
                        benchmarkSlowPct,
                        benchmarkStatsValid);
            } catch (Throwable ignored) {
                // Overlay support is optional.
            }
        }
        return true;
    }

    /**
     * Camera orbit parameters:
     * {centerX, centerZ, startRadius, endRadius, startY, rise, targetY}.
     * Warm-up moves smoothly from the saved spawn point to the elevated orbit;
     * the recording window then completes one full orbit around the scene.
     */
    private static float[] cameraParamsFor(String scene) {
        switch (scene) {
            case "village":
            case "village-1214":
            case "village-1204":
                return new float[] {-272.0f, 160.0f, 30.0f, 34.0f, 90.0f, 4.0f, 80.0f};
            case "reef":
            case "reef-1214":
            case "reef-1204":
                return new float[] {64.0f, 128.0f, 9.0f, 11.0f, 60.0f, 0.0f, 53.0f};
            case "cherry":
            case "cherry-1214":
            case "cherry-1204":
                return new float[] {-258.0f, -226.0f, 24.0f, 28.0f, 130.0f, 4.0f, 116.0f};
            case "meadow":
            case "meadow-1214":
            case "meadow-1204":
                return new float[] {-78.0f, -405.0f, 26.0f, 30.0f, 118.0f, 4.0f, 100.0f};
            default:
                return null;
        }
    }

    public static void frame() {
        if (!GAME_FRAME_THREAD.get()) {
            if (inEarlyDisplay()) {
                return;
            }
            GAME_FRAME_THREAD.set(true);
        }
        GameStateProbe.maybeAutoOpenWorld();
        updateGameState();
        updateCamera();
        boolean benchmarkActive = updateBenchmarkOverlay();
        if (!ENABLED) {
            return;
        }
        refreshLayout();
        try {
            nativeFrame(
                    FrameCounters.currentFps(),
                    (visible && !HIDE_HUD) || benchmarkActive);
        } catch (Throwable ignored) {
            // Never let the overlay break a frame.
        }
    }

    /** Vulkan present hooks: draw through the click-through Win32 overlay. */
    public static void frameVulkan() {
        if (!GAME_FRAME_THREAD.get()) {
            if (inEarlyDisplay()) {
                return;
            }
            GAME_FRAME_THREAD.set(true);
        }
        updateGameState();
        updateCamera();
        boolean benchmarkActive = updateBenchmarkOverlay();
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
            nativeFrameOverlay(
                    FrameCounters.currentFps(),
                    (visible && !HIDE_HUD) || benchmarkActive);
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
        private static boolean failureLogged;
        private static long nextRetryNanos;
        private static volatile ClassLoader gameLoader;
        private static boolean autoWorldAttempted;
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
        private static java.lang.reflect.Method setPos;
        private static java.lang.reflect.Method setYRot;
        private static java.lang.reflect.Method setXRot;
        private static java.lang.reflect.Method setDeltaMovement;
        private static java.lang.reflect.Field prevX;
        private static java.lang.reflect.Field prevY;
        private static java.lang.reflect.Field prevZ;
        private static java.lang.reflect.Field prevYRot;
        private static java.lang.reflect.Field prevXRot;
        private static boolean ornithe;
        private static java.lang.reflect.Field ornithePosX;
        private static java.lang.reflect.Field ornithePosY;
        private static java.lang.reflect.Field ornithePosZ;
        private static java.lang.reflect.Field ornitheInventoryField;
        private static java.lang.reflect.Field ornitheArmorArrayField;
        private static java.lang.reflect.Method ornitheStackItem;
        private static java.lang.reflect.Method ornitheStackMaxDamage;
        private static java.lang.reflect.Method ornitheStackDamage;
        private static java.lang.reflect.Field ornitheHitEntityField;
        private static java.lang.reflect.Field ornitheHitVecField;

        private GameStateProbe() {}

        static void setGameLoader(ClassLoader loader) {
            if (loader != null) {
                gameLoader = loader;
            }
        }

        /**
         * Test-only contributor harness hook: opens the named singleplayer
         * world from the vanilla 1.8.9 main menu so manual timed benchmarks
         * can be verified without UI input automation. Inert unless
         * {@code -Dvantage.benchmark.autoWorld=<folder>} is set.
         */
        static void maybeAutoOpenWorld() {
            if (AUTO_WORLD.isEmpty() || autoWorldAttempted) {
                return;
            }
            try {
                Class<?> clientClass = loadAny("ave");
                Class<?> menuClass = loadAny("aya");
                Class<?> settingsClass = loadAny("adp");
                if (clientClass == null || menuClass == null || settingsClass == null) {
                    return;
                }
                Object client = clientClass.getMethod("A").invoke(null);
                if (client == null) {
                    return;
                }
                Object screen = clientClass.getField("m").get(client);
                if (screen == null || !menuClass.isInstance(screen)) {
                    return;
                }
                autoWorldAttempted = true;
                clientClass
                        .getMethod("a", String.class, String.class, settingsClass)
                        .invoke(client, AUTO_WORLD, AUTO_WORLD, null);
                if (DEBUG) {
                    System.err.println(
                            "[Vantage] opening benchmark world from main menu: " + AUTO_WORLD);
                }
            } catch (Throwable error) {
                autoWorldAttempted = true;
                if (DEBUG) {
                    Throwable cause =
                            error instanceof java.lang.reflect.InvocationTargetException
                                            && error.getCause() != null
                                    ? error.getCause()
                                    : error;
                    System.err.println("[Vantage] benchmark auto-world failed: " + cause);
                }
            }
        }

        private static Class<?> load(String name, ClassLoader loader) {
            if (loader == null) {
                return null;
            }
            try {
                return Class.forName(name, false, loader);
            } catch (Throwable ignored) {
                return null;
            }
        }

        private static Class<?> loadAny(String name) {
            Class<?> found = load(name, gameLoader);
            if (found != null) {
                return found;
            }
            found = load(name, Thread.currentThread().getContextClassLoader());
            if (found != null) {
                return found;
            }
            found = load(name, ClassLoader.getSystemClassLoader());
            if (found != null) {
                return found;
            }
            return load(name, GameStateProbe.class.getClassLoader());
        }

        private static boolean bind(
                Class<?> clientClass,
                Class<?> playerClass,
                Class<?> hitResultClass,
                Class<?> entityHitResult,
                Class<?> vecClass,
                Class<?> slotClass,
                Class<?> stackClass,
                String getInstanceName,
                String playerFieldName,
                String worldFieldName,
                String crosshairFieldName,
                String getXName,
                String getYName,
                String getZName,
                String getEyeYName,
                String getArmorName,
                String getEquippedStackName,
                String[] slotNames,
                String emptyName,
                String maxDamageName,
                String damageName,
                String hitPosName,
                String vecXName,
                String vecYName,
                String vecZName,
                String setPosName,
                String setYRotName,
                String setXRotName,
                String setDeltaMovementName,
                String prevXName,
                String prevYName,
                String prevZName,
                String prevYRotName,
                String prevXRotName) {
            try {
                getInstance = clientClass.getMethod(getInstanceName);
                playerField = clientClass.getField(playerFieldName);
                worldField = clientClass.getField(worldFieldName);
                crosshairField = clientClass.getField(crosshairFieldName);
                getX = playerClass.getMethod(getXName);
                getY = playerClass.getMethod(getYName);
                getZ = playerClass.getMethod(getZName);
                getEyeY = playerClass.getMethod(getEyeYName);
                getArmor = playerClass.getMethod(getArmorName);
                getEquippedStack = playerClass.getMethod(getEquippedStackName, slotClass);
                armorSlotFields = new java.lang.reflect.Field[slotNames.length];
                for (int i = 0; i < slotNames.length; i++) {
                    armorSlotFields[i] = slotClass.getField(slotNames[i]);
                }
                stackEmpty = stackClass.getMethod(emptyName);
                stackMaxDamage = stackClass.getMethod(maxDamageName);
                stackDamage = stackClass.getMethod(damageName);
                entityHitResultClass = entityHitResult;
                hitResultPos = hitResultClass.getMethod(hitPosName);
                vecX = vecClass.getField(vecXName);
                vecY = vecClass.getField(vecYName);
                vecZ = vecClass.getField(vecZName);
                try {
                    setPos =
                            playerClass.getMethod(
                                    setPosName, double.class, double.class, double.class);
                    setYRot = playerClass.getMethod(setYRotName, float.class);
                    setXRot = playerClass.getMethod(setXRotName, float.class);
                    setDeltaMovement =
                            playerClass.getMethod(
                                    setDeltaMovementName,
                                    double.class,
                                    double.class,
                                    double.class);
                } catch (Throwable error) {
                    setPos = null;
                    setYRot = null;
                    setXRot = null;
                    setDeltaMovement = null;
                    if (DEBUG) {
                        System.err.println("[Vantage] benchmark camera bind failed: " + error);
                    }
                }
                try {
                    prevX = playerClass.getField(prevXName);
                    prevY = playerClass.getField(prevYName);
                    prevZ = playerClass.getField(prevZName);
                    prevYRot = playerClass.getField(prevYRotName);
                    prevXRot = playerClass.getField(prevXRotName);
                } catch (Throwable error) {
                    prevX = null;
                    prevY = null;
                    prevZ = null;
                    prevYRot = null;
                    prevXRot = null;
                    if (DEBUG) {
                        System.err.println("[Vantage] benchmark camera prev bind failed: " + error);
                    }
                }
                initialized = true;
                return true;
            } catch (Throwable error) {
                if (DEBUG) {
                    System.err.println("[Vantage] HUD game-state bind failed: " + error);
                }
                return false;
            }
        }

        private static boolean initialize() {
            if (initializeFabric()) {
                return true;
            }
            if (initializeOfficial()) {
                return true;
            }
            if (initializeObfuscated()) {
                return true;
            }
            return initializeOrnithe();
        }

        /**
         * Vanilla Mojang jars keep obfuscated class/member names (no Fabric
         * intermediary names and no Forge/Mojmap names). The benchmark scenes
         * ship fixed worlds for these versions, so the reflected surface is
         * pinned to the verified per-version obfuscated table.
         */
        private static boolean initializeObfuscated() {
            String version = System.getProperty("vantage.game.version", "");
            switch (version) {
                case "1.20.4":
                    return bindObfuscated(
                            "evi",
                            "fsj",
                            "elr",
                            "elq",
                            "elt",
                            "bma",
                            "cmy",
                            "O",
                            "s",
                            "r",
                            "v",
                            "dr",
                            "dt",
                            "dx",
                            "dv",
                            "fq",
                            "c",
                            "b",
                            "l",
                            "k",
                            "e",
                            "c",
                            "d",
                            "e",
                            "a_",
                            "r",
                            "s",
                            "o",
                            "K",
                            "L",
                            "M",
                            "N",
                            "O");
                case "1.21.4":
                    return bindObfuscated(
                            "flk",
                            "gkx",
                            "faz",
                            "fay",
                            "fbb",
                            "buu",
                            "cwq",
                            "Q",
                            "t",
                            "s",
                            "w",
                            "dA",
                            "dC",
                            "dG",
                            "dE",
                            "fC",
                            "a",
                            "f",
                            "p",
                            "o",
                            "g",
                            "d",
                            "e",
                            "f",
                            "a_",
                            "v",
                            "w",
                            "n",
                            "K",
                            "L",
                            "M",
                            "N",
                            "O");
                case "1.21.11":
                    return bindObfuscated(
                            "gfj",
                            "hnh",
                            "ftk",
                            "ftj",
                            "ftm",
                            "cgv",
                            "dlt",
                            "V",
                            "s",
                            "r",
                            "u",
                            "dP",
                            "dR",
                            "dV",
                            "dT",
                            "gc",
                            "a",
                            "f",
                            "p",
                            "o",
                            "g",
                            "g",
                            "h",
                            "i",
                            "a_",
                            "v",
                            "w",
                            "m",
                            "Y",
                            "Z",
                            "aa",
                            "ab",
                            "ac");
                default:
                    return false;
            }
        }

        private static boolean bindObfuscated(
                String clientName,
                String playerName,
                String hitResultName,
                String entityHitResultName,
                String vecName,
                String slotName,
                String stackName,
                String getInstanceName,
                String playerFieldName,
                String worldFieldName,
                String crosshairFieldName,
                String getXName,
                String getYName,
                String getZName,
                String getEyeYName,
                String getArmorName,
                String getEquippedStackName,
                String emptyName,
                String maxDamageName,
                String damageName,
                String hitPosName,
                String vecXName,
                String vecYName,
                String vecZName,
                String setPosName,
                String setYRotName,
                String setXRotName,
                String setDeltaMovementName,
                String prevXName,
                String prevYName,
                String prevZName,
                String prevYRotName,
                String prevXRotName) {
            Class<?> clientClass = loadAny(clientName);
            Class<?> playerClass = loadAny(playerName);
            Class<?> hitResultClass = loadAny(hitResultName);
            Class<?> entityHitResult = loadAny(entityHitResultName);
            Class<?> vecClass = loadAny(vecName);
            Class<?> slotClass = loadAny(slotName);
            Class<?> stackClass = loadAny(stackName);
            if (clientClass == null
                    || playerClass == null
                    || hitResultClass == null
                    || entityHitResult == null
                    || vecClass == null
                    || slotClass == null
                    || stackClass == null) {
                return false;
            }
            return bind(
                    clientClass,
                    playerClass,
                    hitResultClass,
                    entityHitResult,
                    vecClass,
                    slotClass,
                    stackClass,
                    getInstanceName,
                    playerFieldName,
                    worldFieldName,
                    crosshairFieldName,
                    getXName,
                    getYName,
                    getZName,
                    getEyeYName,
                    getArmorName,
                    getEquippedStackName,
                    new String[] {"c", "d", "e", "f"},
                    emptyName,
                    maxDamageName,
                    damageName,
                    hitPosName,
                    vecXName,
                    vecYName,
                    vecZName,
                    setPosName,
                    setYRotName,
                    setXRotName,
                    setDeltaMovementName,
                    prevXName,
                    prevYName,
                    prevZName,
                    prevYRotName,
                    prevXRotName);
        }

        private static boolean initializeFabric() {
            Class<?> clientClass = loadAny("net.minecraft.class_310");
            if (clientClass == null) {
                return false;
            }
            Class<?> playerClass = loadAny("net.minecraft.class_746");
            Class<?> hitResultClass = loadAny("net.minecraft.class_239");
            Class<?> entityHitResult = loadAny("net.minecraft.class_3966");
            Class<?> vecClass = loadAny("net.minecraft.class_243");
            Class<?> slotClass = loadAny("net.minecraft.class_1304");
            Class<?> stackClass = loadAny("net.minecraft.class_1799");
            if (playerClass == null
                    || hitResultClass == null
                    || entityHitResult == null
                    || vecClass == null
                    || slotClass == null
                    || stackClass == null) {
                return false;
            }
            return bind(
                    clientClass,
                    playerClass,
                    hitResultClass,
                    entityHitResult,
                    vecClass,
                    slotClass,
                    stackClass,
                    "method_1551",
                    "field_1724",
                    "field_1687",
                    "field_1765",
                    "method_23317",
                    "method_23318",
                    "method_23321",
                    "method_23320",
                    "method_6014",
                    "method_6118",
                    new String[] {"field_6166", "field_6172", "field_6174", "field_6169"},
                    "method_7960",
                    "method_7936",
                    "method_7919",
                    "method_17784",
                    "field_1352",
                    "field_1351",
                    "field_1350",
                    "method_5814",
                    "method_36456",
                    "method_36457",
                    "method_18800",
                    "field_6014",
                    "field_6036",
                    "field_5969",
                    "field_5982",
                    "field_6004");
        }

        private static boolean initializeOfficial() {
            Class<?> clientClass = loadAny("net.minecraft.client.Minecraft");
            if (clientClass == null) {
                return false;
            }
            Class<?> playerClass = loadAny("net.minecraft.client.player.LocalPlayer");
            Class<?> hitResultClass = loadAny("net.minecraft.world.phys.HitResult");
            Class<?> entityHitResult = loadAny("net.minecraft.world.phys.EntityHitResult");
            Class<?> vecClass = loadAny("net.minecraft.world.phys.Vec3");
            Class<?> slotClass = loadAny("net.minecraft.world.entity.EquipmentSlot");
            Class<?> stackClass = loadAny("net.minecraft.world.item.ItemStack");
            if (playerClass == null
                    || hitResultClass == null
                    || entityHitResult == null
                    || vecClass == null
                    || slotClass == null
                    || stackClass == null) {
                return false;
            }
            return bind(
                    clientClass,
                    playerClass,
                    hitResultClass,
                    entityHitResult,
                    vecClass,
                    slotClass,
                    stackClass,
                    "getInstance",
                    "player",
                    "level",
                    "hitResult",
                    "getX",
                    "getY",
                    "getZ",
                    "getEyeY",
                    "getArmorValue",
                    "getItemBySlot",
                    new String[] {"FEET", "LEGS", "CHEST", "HEAD"},
                    "isEmpty",
                    "getMaxDamage",
                    "getDamageValue",
                    "getLocation",
                    "x",
                    "y",
                    "z",
                    "setPos",
                    "setYRot",
                    "setXRot",
                    "setDeltaMovement",
                    "xo",
                    "yo",
                    "zo",
                    "yRotO",
                    "xRotO");
        }

        /**
         * Ornithe Gen 2 / Calamus intermediary runtime names for 1.8.9. The
         * generated mappings are fixed per version, so these names are stable
         * for the Ornithe 1.8.9 profile while remaining reflection-only.
         */
        private static boolean initializeOrnithe() {
            Class<?> clientClass = loadAny("net.minecraft.client.Minecraft");
            Class<?> playerClass = loadAny("net.minecraft.unmapped.C_57778754");
            Class<?> worldClass = loadAny("net.minecraft.unmapped.C_34399650");
            Class<?> hitResultClass = loadAny("net.minecraft.unmapped.C_24654288");
            Class<?> vecClass = loadAny("net.minecraft.unmapped.C_94584382");
            Class<?> inventoryClass = loadAny("net.minecraft.unmapped.C_87542771");
            Class<?> stackClass = loadAny("net.minecraft.unmapped.C_88708284");
            if (clientClass == null
                    || playerClass == null
                    || worldClass == null
                    || hitResultClass == null
                    || vecClass == null
                    || inventoryClass == null
                    || stackClass == null) {
                return false;
            }
            try {
                getInstance = clientClass.getMethod("m_20213497");
                playerField = clientClass.getField("f_28396371");
                worldField = clientClass.getField("f_26407825");
                crosshairField = clientClass.getField("f_81460813");
                ornithePosX = playerClass.getField("f_78826675");
                ornithePosY = playerClass.getField("f_31030949");
                ornithePosZ = playerClass.getField("f_97691941");
                getArmor = playerClass.getMethod("m_75145386");
                ornitheInventoryField = playerClass.getField("f_29439708");
                ornitheArmorArrayField = inventoryClass.getField("f_52412003");
                ornitheStackItem = stackClass.getMethod("m_23235460");
                ornitheStackMaxDamage = stackClass.getMethod("m_74550539");
                ornitheStackDamage = stackClass.getMethod("m_21098843");
                ornitheHitEntityField = hitResultClass.getField("f_38514196");
                ornitheHitVecField = hitResultClass.getField("f_94083482");
                vecX = vecClass.getField("f_96140729");
                vecY = vecClass.getField("f_95060918");
                vecZ = vecClass.getField("f_88390642");
                ornithe = true;
                initialized = true;
                if (DEBUG) {
                    System.err.println("[Vantage] Ornithe HUD game-state adapter bound");
                }
                return true;
            } catch (Throwable error) {
                if (DEBUG) {
                    System.err.println("[Vantage] Ornithe HUD game-state bind failed: " + error);
                }
                ornithe = false;
                return false;
            }
        }

        private static long lastCameraDebugNanos;
        private static boolean cameraDiagLogged;

        static void applyCamera(float elapsed, float[] params, float durationSeconds) {
            if (params == null) {
                return;
            }
            long now = System.nanoTime();
            try {
                if (!initialized) {
                    if (unavailable && now < nextRetryNanos) {
                        return;
                    }
                    unavailable = false;
                    if (!initialize()) {
                        unavailable = true;
                        nextRetryNanos = now + 5_000_000_000L;
                        if (DEBUG && !cameraDiagLogged) {
                            cameraDiagLogged = true;
                            System.err.println(
                                    "[Vantage] camera pending: game-state bind unavailable");
                        }
                        return;
                    }
                }
                if (setPos == null || setYRot == null || setXRot == null) {
                    if (DEBUG && !cameraDiagLogged) {
                        cameraDiagLogged = true;
                        System.err.println("[Vantage] camera pending: movement methods missing");
                    }
                    return;
                }
                Object client = getInstance.invoke(null);
                if (client == null) {
                    if (DEBUG && !cameraDiagLogged) {
                        cameraDiagLogged = true;
                        System.err.println("[Vantage] camera pending: client not ready");
                    }
                    return;
                }
                Object player = playerField.get(client);
                if (player == null) {
                    if (DEBUG && !cameraDiagLogged) {
                        cameraDiagLogged = true;
                        System.err.println("[Vantage] camera pending: player not ready");
                    }
                    return;
                }
                cameraDiagLogged = false;
                double total = Math.max(1.0, durationSeconds);
                double clampedElapsed = Math.max(0.0, Math.min(elapsed, total));
                double warmup = Math.min(total, CAMERA_WARMUP_SECONDS);
                double smooth;
                double angle;
                if (clampedElapsed < warmup) {
                    double w = warmup <= 0.0 ? 1.0 : clampedElapsed / warmup;
                    smooth = w * w * (3.0 - 2.0 * w);
                    angle = Math.PI / 2.0;
                } else {
                    smooth = 1.0;
                    double orbit =
                            Math.min(
                                    1.0,
                                    (clampedElapsed - warmup)
                                            / Math.max(0.001, total - warmup));
                    angle = Math.PI / 2.0 + orbit * Math.PI * 2.0;
                }
                double cx = params[0];
                double cz = params[1];
                double radius = params[2] + (params[3] - params[2]) * smooth;
                double x = cx + Math.cos(angle) * radius;
                double z = cz + Math.sin(angle) * radius;
                double y = params[4] + params[5] * smooth;
                double eyeY = y + 1.62;
                double dx = cx - x;
                double dy = params[6] - eyeY;
                double dz = cz - z;
                float yaw = (float) Math.toDegrees(Math.atan2(-dx, dz));
                float pitch =
                        (float)
                                (-Math.toDegrees(
                                        Math.atan2(dy, Math.sqrt(dx * dx + dz * dz))));
                setPos.invoke(player, x, y, z);
                setYRot.invoke(player, yaw);
                setXRot.invoke(player, pitch);
                if (setDeltaMovement != null) {
                    setDeltaMovement.invoke(player, 0.0, 0.0, 0.0);
                }
                // Keep previous-tick interpolation fields in sync with the
                // per-frame camera pose so the renderer never interpolates
                // between a stale tick position and the new frame position.
                if (prevX != null) {
                    prevX.setDouble(player, x);
                }
                if (prevY != null) {
                    prevY.setDouble(player, y);
                }
                if (prevZ != null) {
                    prevZ.setDouble(player, z);
                }
                if (prevYRot != null) {
                    prevYRot.setFloat(player, yaw);
                }
                if (prevXRot != null) {
                    prevXRot.setFloat(player, pitch);
                }
                if (DEBUG && now - lastCameraDebugNanos >= 1_000_000_000L) {
                    lastCameraDebugNanos = now;
                    System.err.println(
                            String.format(
                                    java.util.Locale.ROOT,
                                    "[Vantage] camera t=%.2f pos=(%.2f, %.2f, %.2f) yaw=%.2f pitch=%.2f",
                                    elapsed,
                                    x,
                                    y,
                                    z,
                                    yaw,
                                    pitch));
                }
            } catch (Throwable error) {
                if (DEBUG && !failureLogged) {
                    failureLogged = true;
                    System.err.println("[Vantage] benchmark camera update failed: " + error);
                }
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
                    if (DEBUG && !failureLogged) {
                        failureLogged = true;
                        System.err.println(
                                "[Vantage] HUD game-state adapter unavailable; coords/armor/reach stay hidden.");
                    }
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
                if (ornithe) {
                    return readOrnithe(client, player);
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
            } catch (Throwable error) {
                if (DEBUG && !failureLogged) {
                    failureLogged = true;
                    System.err.println("[Vantage] HUD game-state read failed: " + error);
                }
                return null;
            }
        }

        private static float[] readOrnithe(Object client, Object player) throws Exception {
            double px = ornithePosX.getDouble(player);
            double py = ornithePosY.getDouble(player);
            double pz = ornithePosZ.getDouble(player);
            double eyeY = py + 1.62;
            int armorPoints = ((Number) getArmor.invoke(player)).intValue();
            int durability = 0;
            Object inventory = ornitheInventoryField.get(player);
            if (inventory != null) {
                Object armor = ornitheArmorArrayField.get(inventory);
                if (armor instanceof Object[]) {
                    for (Object stack : (Object[]) armor) {
                        if (stack == null) {
                            continue;
                        }
                        Object item = ornitheStackItem.invoke(stack);
                        if (item == null) {
                            continue;
                        }
                        int maxDamage =
                                ((Number) ornitheStackMaxDamage.invoke(stack)).intValue();
                        if (maxDamage <= 0) {
                            continue;
                        }
                        int damage = ((Number) ornitheStackDamage.invoke(stack)).intValue();
                        durability += Math.max(0, maxDamage - damage);
                    }
                }
            }
            float reach = 0.0f;
            Object hit = crosshairField.get(client);
            if (hit != null) {
                Object entityHit = ornitheHitEntityField.get(hit);
                if (entityHit != null) {
                    Object pos = ornitheHitVecField.get(hit);
                    if (pos != null) {
                        double hx = vecX.getDouble(pos);
                        double hy = vecY.getDouble(pos);
                        double hz = vecZ.getDouble(pos);
                        double dx = hx - px;
                        double dy = hy - eyeY;
                        double dz = hz - pz;
                        reach = (float) Math.sqrt(dx * dx + dy * dy + dz * dz);
                    }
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
        }
    }

    private static native void nativeBenchmark(
            boolean active,
            boolean recording,
            float remaining,
            float fps,
            float avgFps,
            float p1LowFps,
            float peakFps,
            float p95Ms,
            float p99Ms,
            float slowPct,
            boolean statsValid);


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

    private static native boolean nativeRequestClose();
}
