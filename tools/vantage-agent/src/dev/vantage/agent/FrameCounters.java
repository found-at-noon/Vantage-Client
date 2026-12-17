package dev.vantage.agent;

import java.io.File;
import java.io.FileOutputStream;
import java.io.OutputStreamWriter;
import java.io.RandomAccessFile;
import java.io.Writer;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/**
 * Counts frames from the present-call hooks and keeps a millisecond histogram,
 * so a session summary can be written without retaining every frame time. It
 * also watches the game's latest.log for multiplayer connection lines so active
 * time can be attributed to the server being played. All state stays in the
 * game process and the log is read locally.
 */
public final class FrameCounters {
    private static final int MAX_MS = 1000;
    private static final int[] HISTOGRAM = new int[MAX_MS + 1];
    private static final Map<String, Long> SERVER_ACTIVE_NANOS = new LinkedHashMap<>();
    private static final long BENCHMARK_WARMUP_NANOS =
            Math.max(0L, Long.getLong("vantage.benchmark.warmup", 10L)) * 1_000_000_000L;
    private static final long BENCHMARK_WINDOW_NANOS =
            Math.max(0L, Long.getLong("vantage.benchmark.seconds", 0L)) * 1_000_000_000L;
    private static final boolean BENCHMARK_ENABLED = BENCHMARK_WINDOW_NANOS > 0L;
    private static final boolean BENCHMARK_AUTO_EXIT =
            Boolean.getBoolean("vantage.benchmark.autoExit");

    private static long firstNanos;
    private static long lastNanos;
    private static long windowStartNanos;
    private static long activeNanos;
    private static int windowFrames;
    private static int frames;
    private static int intervals;
    private static int peakFps;
    private static int lastWindowFps;
    private static String activeServer;
    private static long activeServerStartNanos;
    private static long benchmarkLoadedAtNanos;
    private static long benchmarkStartNanos;
    private static long benchmarkDeadlineNanos;
    private static boolean benchmarkWindowEnded;
    private static boolean benchmarkExitScheduled;

    private FrameCounters() {}

    static {
        String output = System.getProperty("vantage.stats.file");
        if (output != null && !output.isEmpty()) {
            if (Boolean.getBoolean("vantage.stats.debug")) {
                System.err.println("[Vantage] frame counters initializing → " + output);
            }
            Runtime.getRuntime()
                    .addShutdownHook(new Thread(new Report(output), "vantage-stats"));
            Thread flusher = new Thread(new Flusher(output), "vantage-stats-flush");
            flusher.setDaemon(true);
            flusher.start();
            File logFile = deriveLogFile(output);
            if (logFile != null) {
                Thread watcher =
                        new Thread(new ServerLogWatcher(logFile), "vantage-server-log");
                watcher.setDaemon(true);
                watcher.start();
            }
        }
    }

    private static File deriveLogFile(String statsOutput) {
        File statsFile = new File(statsOutput).getAbsoluteFile();
        File vantageDir = statsFile.getParentFile();
        File gameDir = vantageDir == null ? null : vantageDir.getParentFile();
        if (gameDir == null) {
            return null;
        }
        return new File(new File(gameDir, "logs"), "latest.log");
    }

    /** Marks the moment the benchmark world/player is ready to be measured. */
    public static synchronized void notifyWorldReady() {
        if (!BENCHMARK_ENABLED
                || benchmarkLoadedAtNanos != 0L
                || benchmarkWindowEnded
                || benchmarkExitScheduled) {
            return;
        }
        benchmarkLoadedAtNanos = System.nanoTime();
        if (Boolean.getBoolean("vantage.stats.debug")) {
            System.err.println("[Vantage] benchmark world ready; warmup starting");
        }
    }

    /** Seconds since the benchmark world became ready, or -1 when not timing. */
    public static synchronized float benchmarkElapsedSeconds() {
        if (!BENCHMARK_ENABLED || benchmarkLoadedAtNanos == 0L || benchmarkWindowEnded) {
            return -1.0f;
        }
        return (System.nanoTime() - benchmarkLoadedAtNanos) / 1_000_000_000.0f;
    }

    public static float benchmarkWarmupSeconds() {
        return BENCHMARK_ENABLED ? BENCHMARK_WARMUP_NANOS / 1_000_000_000.0f : 0.0f;
    }

    public static float benchmarkTotalSeconds() {
        return BENCHMARK_ENABLED
                ? (BENCHMARK_WARMUP_NANOS + BENCHMARK_WINDOW_NANOS) / 1_000_000_000.0f
                : 0.0f;
    }

    /**
     * Live recording metrics for the in-game benchmark overlay. Called at most
     * twice per second by the bridge, so scanning the millisecond histogram
     * stays negligible next to frame rendering.
     */
    public static synchronized float[] benchmarkLiveStats() {
        if (!BENCHMARK_ENABLED
                || benchmarkStartNanos == 0L
                || benchmarkWindowEnded
                || intervals <= 0
                || activeNanos <= 0L) {
            return null;
        }
        double activeSeconds = activeNanos / 1_000_000_000.0;
        double avgFps = intervals / activeSeconds;
        int slowFrames = Math.max(1, (int) Math.ceil(intervals * 0.01));
        int remaining = slowFrames;
        long slowMillis = 0L;
        for (int ms = MAX_MS; ms >= 0 && remaining > 0; ms--) {
            int count = HISTOGRAM[ms];
            int take = Math.min(count, remaining);
            if (take > 0) {
                slowMillis += (long) take * Math.max(1, ms);
                remaining -= take;
            }
        }
        double p1LowFps =
                remaining == 0
                        ? 1000.0 / (slowMillis / (double) slowFrames)
                        : Math.round(avgFps);
        int peak = peakFps > 0 ? peakFps : (int) Math.round(avgFps);
        double p95FrameMs = percentileMillis(intervals, 0.95);
        double p99FrameMs = percentileMillis(intervals, 0.99);
        double slowFramePct = slowFrameCount() * 100.0 / intervals;
        return new float[] {
            (float) avgFps,
            (float) p1LowFps,
            (float) peak,
            (float) p95FrameMs,
            (float) p99FrameMs,
            (float) slowFramePct
        };
    }

    private static void beginBenchmarkWindow(long now) {
        java.util.Arrays.fill(HISTOGRAM, 0);
        firstNanos = 0L;
        lastNanos = 0L;
        windowStartNanos = 0L;
        activeNanos = 0L;
        windowFrames = 0;
        frames = 0;
        intervals = 0;
        peakFps = 0;
        lastWindowFps = 0;
        SERVER_ACTIVE_NANOS.clear();
        activeServer = null;
        activeServerStartNanos = 0L;
        benchmarkStartNanos = now;
        benchmarkDeadlineNanos = now + BENCHMARK_WINDOW_NANOS;
        if (Boolean.getBoolean("vantage.stats.debug")) {
            System.err.println("[Vantage] benchmark recording started");
        }
    }

    /** Called once per presented frame on the render thread. */
    public static synchronized void hit() {
        long now = System.nanoTime();
        if (BENCHMARK_ENABLED) {
            if (benchmarkWindowEnded || benchmarkExitScheduled) {
                return;
            }
            if (benchmarkStartNanos == 0L) {
                if (benchmarkLoadedAtNanos == 0L
                        || now - benchmarkLoadedAtNanos < BENCHMARK_WARMUP_NANOS) {
                    return;
                }
                beginBenchmarkWindow(now);
            }
            if (now >= benchmarkDeadlineNanos) {
                benchmarkWindowEnded = true;
                if (BENCHMARK_AUTO_EXIT && !benchmarkExitScheduled) {
                    benchmarkExitScheduled = true;
                    if (Boolean.getBoolean("vantage.stats.debug")) {
                        System.err.println("[Vantage] benchmark window complete; exiting");
                    }
                    Thread exit =
                            new Thread(
                                    () -> {
                                        try {
                                            Thread.sleep(250L);
                                        } catch (InterruptedException ignored) {
                                            // Exit promptly.
                                        }
                                        // Persist the final benchmark summary first,
                                        // then ask the window to close normally so
                                        // GLFW/Minecraft release the GL context and
                                        // exit cleanly. If no native closer is
                                        // available, halt instead of running
                                        // Minecraft shutdown hooks mid-frame.
                                        String output = System.getProperty("vantage.stats.file");
                                        if (output != null && !output.isEmpty()) {
                                            Snapshot snapshot = snapshot();
                                            if (snapshot != null) {
                                                write(output, snapshot);
                                            }
                                        }
                                        if (HudBridge.requestClose()) {
                                            try {
                                                Thread.sleep(15_000L);
                                            } catch (InterruptedException ignored) {
                                                // Fall through to halt.
                                            }
                                        }
                                        Runtime.getRuntime().halt(0);
                                    },
                                    "vantage-benchmark-exit");
                    exit.setDaemon(true);
                    exit.start();
                }
                return;
            }
        }
        if (firstNanos == 0L) {
            firstNanos = now;
            lastNanos = now;
            windowStartNanos = now;
            frames = 1;
            windowFrames = 1;
            return;
        }

        long deltaNanos = now - lastNanos;
        lastNanos = now;
        frames++;

        // Treat pauses longer than a second (loading, alt-tab, focus loss) as
        // inactive time instead of letting them dominate the 1% low.
        if (deltaNanos < 0L) {
            return;
        }
        if (deltaNanos > 1_000_000_000L) {
            windowStartNanos = now;
            windowFrames = 0;
            return;
        }

        long deltaMillis = (deltaNanos + 500_000L) / 1_000_000L;
        HISTOGRAM[(int) Math.min(deltaMillis, MAX_MS)]++;
        activeNanos += deltaNanos;
        intervals++;
        windowFrames++;

        long windowNanos = now - windowStartNanos;
        if (windowNanos >= 1_000_000_000L) {
            int fps = (int) Math.round(windowFrames * 1_000_000_000.0 / windowNanos);
            lastWindowFps = fps;
            if (fps > peakFps) {
                peakFps = fps;
            }
            windowStartNanos = now;
            windowFrames = 0;
        }
    }

    /** Latest one-second window rate, or a short-window estimate before the first full second. */
    public static synchronized float currentFps() {
        if (lastWindowFps > 0) {
            return lastWindowFps;
        }
        if (firstNanos != 0L && intervals > 0 && activeNanos > 200_000_000L) {
            return (float) (intervals / (activeNanos / 1_000_000_000.0));
        }
        return 0.0f;
    }

    private static synchronized void serverConnected(String host) {
        finishActiveServer();
        activeServer = host;
        activeServerStartNanos = activeNanos;
    }

    private static synchronized void serverDisconnected() {
        finishActiveServer();
    }

    private static void finishActiveServer() {
        if (activeServer == null || activeNanos <= activeServerStartNanos) {
            if (activeServer != null) {
                activeServer = null;
                activeServerStartNanos = 0L;
            }
            return;
        }
        long elapsed = activeNanos - activeServerStartNanos;
        Long previous = SERVER_ACTIVE_NANOS.get(activeServer);
        SERVER_ACTIVE_NANOS.put(activeServer, (previous == null ? 0L : previous) + elapsed);
        activeServer = null;
        activeServerStartNanos = 0L;
    }

    private static List<ServerSnapshot> serverSnapshots() {
        Map<String, Long> totals = new LinkedHashMap<>(SERVER_ACTIVE_NANOS);
        if (activeServer != null && activeNanos > activeServerStartNanos) {
            long elapsed = activeNanos - activeServerStartNanos;
            Long previous = totals.get(activeServer);
            totals.put(activeServer, (previous == null ? 0L : previous) + elapsed);
        }
        List<ServerSnapshot> servers = new ArrayList<>();
        for (Map.Entry<String, Long> entry : totals.entrySet()) {
            double seconds = entry.getValue() / 1_000_000_000.0;
            if (seconds >= 1.0) {
                servers.add(new ServerSnapshot(entry.getKey(), seconds));
            }
        }
        return servers;
    }

    private static synchronized Snapshot snapshot() {
        if (frames < 2 || intervals < 120 || firstNanos == 0L || activeNanos <= 0L) {
            return null;
        }
        double activeSeconds = activeNanos / 1_000_000_000.0;
        if (activeSeconds < 2.0) {
            return null;
        }
        double avgFps = intervals / activeSeconds;

        int slowFrames = Math.max(1, (int) Math.ceil(intervals * 0.01));
        int remaining = slowFrames;
        long slowMillis = 0L;
        for (int ms = MAX_MS; ms >= 0 && remaining > 0; ms--) {
            int count = HISTOGRAM[ms];
            int take = Math.min(count, remaining);
            if (take > 0) {
                slowMillis += (long) take * Math.max(1, ms);
                remaining -= take;
            }
        }
        double p1LowFps =
                remaining == 0
                        ? 1000.0 / (slowMillis / (double) slowFrames)
                        : Math.round(avgFps);
        int peak = peakFps > 0 ? peakFps : (int) Math.round(avgFps);
        double p95FrameMs = percentileMillis(intervals, 0.95);
        double p99FrameMs = percentileMillis(intervals, 0.99);
        double slowFramePct = slowFrameCount() * 100.0 / intervals;

        return new Snapshot(
                frames,
                activeSeconds,
                avgFps,
                p1LowFps,
                peak,
                p95FrameMs,
                p99FrameMs,
                slowFramePct,
                serverSnapshots(),
                !BENCHMARK_ENABLED || benchmarkWindowEnded);
    }

    private static double percentileMillis(int intervals, double quantile) {
        int rank = Math.max(1, (int) Math.ceil(intervals * quantile));
        int remaining = rank;
        for (int ms = 0; ms <= MAX_MS; ms++) {
            int count = HISTOGRAM[ms];
            if (count >= remaining) {
                return Math.max(1, ms);
            }
            remaining -= count;
        }
        return MAX_MS;
    }

    /** Frames slower than 30 FPS (33.3 ms), rounded up to the millisecond bucket. */
    private static int slowFrameCount() {
        int slow = 0;
        for (int ms = 34; ms <= MAX_MS; ms++) {
            slow += HISTOGRAM[ms];
        }
        return slow;
    }

    private static final class Snapshot {
        final int frames;
        final double seconds;
        final double avgFps;
        final double p1LowFps;
        final int peakFps;
        final double p95FrameMs;
        final double p99FrameMs;
        final double slowFramePct;
        final List<ServerSnapshot> servers;
        final boolean benchmarkComplete;

        Snapshot(
                int frames,
                double seconds,
                double avgFps,
                double p1LowFps,
                int peakFps,
                double p95FrameMs,
                double p99FrameMs,
                double slowFramePct,
                List<ServerSnapshot> servers,
                boolean benchmarkComplete) {
            this.frames = frames;
            this.seconds = seconds;
            this.avgFps = avgFps;
            this.p1LowFps = p1LowFps;
            this.peakFps = peakFps;
            this.p95FrameMs = p95FrameMs;
            this.p99FrameMs = p99FrameMs;
            this.slowFramePct = slowFramePct;
            this.servers = servers;
            this.benchmarkComplete = benchmarkComplete;
        }
    }

    private static final class ServerSnapshot {
        final String host;
        final double seconds;

        ServerSnapshot(String host, double seconds) {
            this.host = host;
            this.seconds = seconds;
        }
    }

    private static final class ServerLogWatcher implements Runnable {
        private final File file;

        ServerLogWatcher(File file) {
            this.file = file;
        }

        @Override
        public void run() {
            boolean debug = Boolean.getBoolean("vantage.stats.debug");
            // Skip any old latest.log content from a previous launch. When the
            // game rotates/truncates the file the length drops or new lines
            // appended after our starting position become visible.
            long position = 0L;
            try {
                if (file.isFile()) {
                    position = file.length();
                }
            } catch (Throwable ignored) {
                position = 0L;
            }
            while (true) {
                try {
                    if (file.isFile()) {
                        long length = file.length();
                        if (length < position) {
                            position = 0L;
                        }
                        if (length > position) {
                            long available = Math.min(length - position, 1_048_576L);
                            byte[] chunk = new byte[(int) available];
                            try (RandomAccessFile raf = new RandomAccessFile(file, "r")) {
                                raf.seek(position);
                                raf.readFully(chunk);
                            }
                            int lastNewline = -1;
                            for (int i = chunk.length - 1; i >= 0; i--) {
                                if (chunk[i] == '\n') {
                                    lastNewline = i;
                                    break;
                                }
                            }
                            if (lastNewline >= 0) {
                                String text =
                                        new String(
                                                chunk,
                                                0,
                                                lastNewline + 1,
                                                StandardCharsets.UTF_8);
                                for (String line : text.split("\\r?\\n")) {
                                    handleServerLogLine(line, debug);
                                }
                                position += lastNewline + 1;
                            }
                        }
                    }
                    Thread.sleep(150L);
                } catch (InterruptedException interrupted) {
                    return;
                } catch (Throwable ignored) {
                    try {
                        Thread.sleep(250L);
                    } catch (InterruptedException interrupted) {
                        return;
                    }
                }
            }
        }
    }

    private static void handleServerLogLine(String line, boolean debug) {
        if (line == null || line.isEmpty() || line.contains("[CHAT]")) {
            return;
        }
        if (line.contains(" joined the game")
                || line.contains("logged in with entity id")
                || line.contains("Started serving on")) {
            notifyWorldReady();
        }
        int index = line.indexOf("Connecting to ");
        if (index >= 0) {
            String rest = line.substring(index + "Connecting to ".length());
            int comma = rest.indexOf(',');
            if (comma > 0) {
                String host = rest.substring(0, comma).trim().toLowerCase(Locale.ROOT);
                if (isValidHost(host)) {
                    if (debug) {
                        System.err.println("[Vantage] connected to server " + host);
                    }
                    serverConnected(host);
                }
            }
            return;
        }
        if (line.trim().endsWith("Stopping!")) {
            if (debug) {
                System.err.println("[Vantage] server connection stopped");
            }
            serverDisconnected();
        }
    }

    private static boolean isValidHost(String host) {
        if (host.isEmpty() || host.length() > 253) {
            return false;
        }
        for (int i = 0; i < host.length(); i++) {
            char ch = host.charAt(i);
            if (!(Character.isLetterOrDigit(ch)
                    || ch == '.'
                    || ch == '-'
                    || ch == '_'
                    || ch == ':'
                    || ch == '['
                    || ch == ']')) {
                return false;
            }
        }
        return true;
    }

    /** Writes the local JSON summary when the JVM shuts down. */
    public static final class Report implements Runnable {
        private final String path;

        public Report(String path) {
            this.path = path;
        }

        @Override
        public void run() {
            boolean debug = Boolean.getBoolean("vantage.stats.debug");
            Snapshot snapshot = FrameCounters.snapshot();
            if (debug) {
                System.err.println("[Vantage] stats shutdown: snapshot=" + snapshot);
            }
            if (snapshot == null) {
                return;
            }
            write(path, snapshot);
            if (debug) {
                System.err.println("[Vantage] wrote " + path);
            }
        }
    }

    /**
     * Periodically persists the current summary so a killed session still keeps
     * its last complete measurement window.
     */
    public static final class Flusher implements Runnable {
        private static final long INTERVAL_MILLIS = 5_000L;
        private final String path;

        public Flusher(String path) {
            this.path = path;
        }

        @Override
        public void run() {
            while (true) {
                try {
                    Thread.sleep(INTERVAL_MILLIS);
                } catch (InterruptedException interrupted) {
                    return;
                }
                Snapshot snapshot = FrameCounters.snapshot();
                if (snapshot != null) {
                    write(path, snapshot);
                }
            }
        }
    }

    private static void write(String path, Snapshot snapshot) {
        File file = new File(path);
        File parent = file.getParentFile();
        if (parent != null) {
            //noinspection ResultOfMethodCallIgnored
            parent.mkdirs();
        }
        File temp = new File(path + ".tmp");
        try (Writer out =
                new OutputStreamWriter(new FileOutputStream(temp), StandardCharsets.UTF_8)) {
            StringBuilder servers = new StringBuilder();
            servers.append('[');
            for (int i = 0; i < snapshot.servers.size(); i++) {
                ServerSnapshot server = snapshot.servers.get(i);
                if (i > 0) {
                    servers.append(',');
                }
                servers.append(
                        String.format(
                                Locale.ROOT,
                                "{\"host\":\"%s\",\"seconds\":%.3f}",
                                escapeJson(server.host),
                                server.seconds));
            }
            servers.append(']');
            out.write(
                    String.format(
                            Locale.ROOT,
                            "{\"frames\":%d,\"seconds\":%.3f,\"avgFps\":%.2f,"
                                    + "\"p1LowFps\":%.2f,\"peakFps\":%d,"
                                    + "\"p95FrameMs\":%.2f,\"p99FrameMs\":%.2f,"
                                    + "\"slowFramePct\":%.2f,\"benchmarkComplete\":%s,"
                                    + "\"servers\":%s}%n",
                            snapshot.frames,
                            snapshot.seconds,
                            snapshot.avgFps,
                            snapshot.p1LowFps,
                            snapshot.peakFps,
                            snapshot.p95FrameMs,
                            snapshot.p99FrameMs,
                            snapshot.slowFramePct,
                            snapshot.benchmarkComplete ? "true" : "false",
                            servers));
        } catch (Throwable ignored) {
            return;
        }
        try {
            java.nio.file.Files.move(
                    temp.toPath(),
                    file.toPath(),
                    java.nio.file.StandardCopyOption.REPLACE_EXISTING);
        } catch (Throwable ignored) {
            // Keep the previous checkpoint; the next flush retries.
        }
    }

    private static String escapeJson(String value) {
        StringBuilder escaped = new StringBuilder(value.length());
        for (int i = 0; i < value.length(); i++) {
            char ch = value.charAt(i);
            if (ch == '\\' || ch == '"') {
                escaped.append('\\').append(ch);
            } else if (ch < 0x20) {
                escaped.append(String.format(Locale.ROOT, "\\u%04x", (int) ch));
            } else {
                escaped.append(ch);
            }
        }
        return escaped.toString();
    }
}
