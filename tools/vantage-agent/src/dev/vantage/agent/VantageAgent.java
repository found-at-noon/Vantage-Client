package dev.vantage.agent;

import java.lang.instrument.Instrumentation;

/**
 * Local-only frame sampler. Vantage launches the game with
 * {@code -javaagent:vantage-agent.jar -Dvantage.stats.file=<path>}; the agent
 * counts buffer swaps, writes a small JSON summary on JVM shutdown, and never
 * touches the network.
 */
public final class VantageAgent {
    private VantageAgent() {}

    public static void premain(String args, Instrumentation instrumentation) {
        String output = System.getProperty("vantage.stats.file");
        if (output == null || output.isEmpty()) {
            return;
        }
        if (Boolean.getBoolean("vantage.stats.debug")) {
            System.err.println("[Vantage] stats agent loaded → " + output);
        }
        // ModLauncher-based loaders (Forge/NeoForge) load LWJGL in their own
        // classloader. Make the counter visible to every loader by also
        // appending the agent JAR to the bootstrap search path.
        appendToBootstrap(instrumentation);
        String hudLibrary = System.getProperty("vantage.hud.lib");
        String benchmarkCamera = System.getProperty("vantage.benchmark.camera");
        boolean hud =
                (hudLibrary != null && !hudLibrary.isEmpty())
                        || (benchmarkCamera != null && !benchmarkCamera.isEmpty());
        instrumentation.addTransformer(new SwapTransformer(hud), false);
    }

    private static void appendToBootstrap(Instrumentation instrumentation) {
        try {
            java.security.CodeSource source =
                    VantageAgent.class.getProtectionDomain().getCodeSource();
            if (source == null || source.getLocation() == null) {
                return;
            }
            java.io.File agentJar = new java.io.File(source.getLocation().toURI());
            // Only the counter goes to the boot path: ASM stays on the app
            // classpath so ModLauncher keeps its own ASM version.
            java.io.File bootJar =
                    new java.io.File(agentJar.getParentFile(), "vantage-agent-boot.jar");
            if (!bootJar.isFile()) {
                bootJar = agentJar;
            }
            instrumentation.appendToBootstrapClassLoaderSearch(new java.util.jar.JarFile(bootJar));
        } catch (Throwable error) {
            System.err.println("[Vantage] could not append the agent to the boot classpath: " + error);
        }
    }
}
