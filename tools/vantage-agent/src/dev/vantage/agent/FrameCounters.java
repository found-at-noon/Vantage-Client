package dev.vantage.agent;

import java.io.File;
import java.io.FileOutputStream;
import java.io.OutputStreamWriter;
import java.io.Writer;
import java.nio.charset.StandardCharsets;
import java.util.Locale;

/**
 * Counts frames from the two present-call hooks and keeps a millisecond
 * histogram, so a session summary can be written without retaining every
 * frame time. All state stays in the game process.
 */
public final class FrameCounters {
    private static final int MAX_MS = 1000;
    private static final int[] HISTOGRAM = new int[MAX_MS + 1];

    private static long firstNanos;
    private static long lastNanos;
    private static long windowStartNanos;
    private static long activeNanos;
    private static int windowFrames;
    private static int frames;
    private static int intervals;
    private static int peakFps;
    private static int lastWindowFps;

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
        }
    }

    /** Called once per presented frame on the render thread. */
    public static synchronized void hit() {
        long now = System.nanoTime();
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

    private static Snapshot snapshot() {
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

        return new Snapshot(frames, activeSeconds, avgFps, p1LowFps, peak);
    }

    private static final class Snapshot {
        final int frames;
        final double seconds;
        final double avgFps;
        final double p1LowFps;
        final int peakFps;

        Snapshot(int frames, double seconds, double avgFps, double p1LowFps, int peakFps) {
            this.frames = frames;
            this.seconds = seconds;
            this.avgFps = avgFps;
            this.p1LowFps = p1LowFps;
            this.peakFps = peakFps;
        }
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
            Snapshot snapshot = snapshot();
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
                Snapshot snapshot = snapshot();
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
            out.write(
                    String.format(
                            Locale.ROOT,
                            "{\"frames\":%d,\"seconds\":%.3f,\"avgFps\":%.2f,"
                                    + "\"p1LowFps\":%.2f,\"peakFps\":%d}%n",
                            snapshot.frames,
                            snapshot.seconds,
                            snapshot.avgFps,
                            snapshot.p1LowFps,
                            snapshot.peakFps));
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
}
