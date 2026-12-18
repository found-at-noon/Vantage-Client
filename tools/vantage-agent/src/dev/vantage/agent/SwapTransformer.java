package dev.vantage.agent;

import java.lang.instrument.ClassFileTransformer;
import java.security.ProtectionDomain;

import dev.vantage.agent.asm.ClassReader;
import dev.vantage.agent.asm.ClassVisitor;
import dev.vantage.agent.asm.ClassWriter;
import dev.vantage.agent.asm.MethodVisitor;
import dev.vantage.agent.asm.Opcodes;
import dev.vantage.agent.asm.Type;

/**
 * Adds a single {@code FrameCounters.hit()} call to the per-frame present call
 * of each renderer:
 *
 * <ul>
 *   <li>LWJGL 2 (Minecraft 1.8.9): {@code org.lwjgl.opengl.Display.update()}</li>
 *   <li>LWJGL 3 (1.13+): {@code org.lwjgl.glfw.GLFW.glfwSwapBuffers(long)}</li>
 *   <li>VulkanMod: {@code net.vulkanmod.vulkan.Renderer.endFrame()}</li>
 *   <li>Polydium: {@code org.polyfrost.polydium.client.perf.FramePath.frameSubmitted()}</li>
 * </ul>
 *
 * Instrumenting stable present methods avoids per-version Minecraft mappings.
 */
public final class SwapTransformer implements ClassFileTransformer {
    private final boolean hud;
    private final boolean forgeEarlyBus =
            Boolean.getBoolean("vantage.forge.earlyBus");

    public SwapTransformer() {
        this(false);
    }

    public SwapTransformer(boolean hud) {
        this.hud = hud;
    }

    private static final String GLFW = "org/lwjgl/glfw/GLFW";
    private static final String DISPLAY = "org/lwjgl/opengl/Display";
    private static final String VULKANMOD_RENDERER = "net/vulkanmod/vulkan/Renderer";
    private static final String POLYDIUM_FRAMEPATH =
            "org/polyfrost/polydium/client/perf/FramePath";
    private static final String FORGE_MINECRAFT =
            "net/minecraftforge/common/MinecraftForge";
    private static final String COUNTER = "dev/vantage/agent/FrameCounters";
    private static final String BRIDGE = "dev/vantage/agent/HudBridge";
    // {HUD key id, LWJGL 2 key/button, GLFW key/button, is mouse button}
    private static final int[][] INPUTS = {
        {0, 17, 87, 0}, // W
        {1, 30, 65, 0}, // A
        {2, 31, 83, 0}, // S
        {3, 32, 68, 0}, // D
        {4, 57, 32, 0}, // Space
        {5, 42, 340, 0}, // Left Shift
        {6, 0, 0, 1}, // Left mouse button
        {7, 1, 1, 1}, // Right mouse button
    };

    private static void emitInput(
            MethodVisitor visitor, Site site, int hudKey, int lwjglCode, int glfwCode, boolean mouse) {
        visitor.visitIntInsn(Opcodes.SIPUSH, hudKey);
        if (site == Site.DISPLAY_UPDATE) {
            visitor.visitIntInsn(Opcodes.SIPUSH, lwjglCode);
            String owner = mouse ? "org/lwjgl/input/Mouse" : "org/lwjgl/input/Keyboard";
            String method = mouse ? "isButtonDown" : "isKeyDown";
            visitor.visitMethodInsn(Opcodes.INVOKESTATIC, owner, method, "(I)Z", false);
            visitor.visitMethodInsn(Opcodes.INVOKESTATIC, BRIDGE, "inputBool", "(IZ)V", false);
        } else {
            visitor.visitVarInsn(Opcodes.LLOAD, 0);
            visitor.visitIntInsn(Opcodes.SIPUSH, glfwCode);
            String method = mouse ? "glfwGetMouseButton" : "glfwGetKey";
            visitor.visitMethodInsn(Opcodes.INVOKESTATIC, GLFW, method, "(JI)I", false);
            visitor.visitMethodInsn(Opcodes.INVOKESTATIC, BRIDGE, "inputInt", "(II)V", false);
        }
    }

    private enum Site {
        GLFW_SWAP,
        DISPLAY_UPDATE,
        VULKAN_FRAME
    }

    private static Site siteFor(String className, String name, String descriptor) {
        if (GLFW.equals(className)
                && "glfwSwapBuffers".equals(name)
                && "(J)V".equals(descriptor)) {
            return Site.GLFW_SWAP;
        }
        if (DISPLAY.equals(className) && "update".equals(name) && "()V".equals(descriptor)) {
            return Site.DISPLAY_UPDATE;
        }
        if (VULKANMOD_RENDERER.equals(className)
                && "endFrame".equals(name)
                && "()V".equals(descriptor)) {
            return Site.VULKAN_FRAME;
        }
        if (POLYDIUM_FRAMEPATH.equals(className)
                && "frameSubmitted".equals(name)
                && "()V".equals(descriptor)) {
            return Site.VULKAN_FRAME;
        }
        return null;
    }

    @Override
    public byte[] transform(
            ClassLoader loader,
            String className,
            Class<?> classBeingRedefined,
            ProtectionDomain protectionDomain,
            byte[] classfileBuffer) {
        boolean frameClass = GLFW.equals(className)
                || DISPLAY.equals(className)
                || VULKANMOD_RENDERER.equals(className)
                || POLYDIUM_FRAMEPATH.equals(className);
        boolean forgeBusClass =
                (forgeEarlyBus || hud) && FORGE_MINECRAFT.equals(className);
        if (!frameClass && !forgeBusClass) {
            return null;
        }
        try {
            ClassReader reader = new ClassReader(classfileBuffer);
            ClassWriter writer = new ClassWriter(reader, ClassWriter.COMPUTE_MAXS);
            reader.accept(
                    new ClassVisitor(Opcodes.ASM9, writer) {
                        @Override
                        public MethodVisitor visitMethod(
                                int access,
                                String name,
                                String descriptor,
                                String signature,
                                String[] exceptions) {
                            MethodVisitor visitor =
                                    super.visitMethod(access, name, descriptor, signature, exceptions);
                            if (forgeBusClass) {
                                if (!"initialize".equals(name)
                                        || !"()V".equals(descriptor)) {
                                    return visitor;
                                }
                                // Forge 1.21.x leaves its game event bus shut
                                // down until the loading overlay completes.
                                // Quick-play joins the world first, so Forge's
                                // reload listeners are never registered. Start
                                // the bus right after Forge initializes. Also
                                // record the game class loader for reflection.
                                return new MethodVisitor(Opcodes.ASM9, visitor) {
                                    @Override
                                    public void visitInsn(int opcode) {
                                        if (opcode == Opcodes.RETURN) {
                                            super.visitLdcInsn(
                                                    Type.getObjectType(FORGE_MINECRAFT));
                                            super.visitMethodInsn(
                                                    Opcodes.INVOKESTATIC,
                                                    BRIDGE,
                                                    "observeGameClass",
                                                    "(Ljava/lang/Class;)V",
                                                    false);
                                            if (forgeEarlyBus) {
                                                super.visitLdcInsn(
                                                        Type.getObjectType(FORGE_MINECRAFT));
                                                super.visitMethodInsn(
                                                        Opcodes.INVOKESTATIC,
                                                        BRIDGE,
                                                        "startForgeEventBus",
                                                        "(Ljava/lang/Class;)V",
                                                        false);
                                            }
                                        }
                                        super.visitInsn(opcode);
                                    }
                                };
                            }
                            final Site site = siteFor(className, name, descriptor);
                            if (site == null) {
                                return visitor;
                            }
                            return new MethodVisitor(Opcodes.ASM9, visitor) {
                                @Override
                                public void visitCode() {
                                    super.visitCode();
                                    super.visitMethodInsn(
                                            Opcodes.INVOKESTATIC, COUNTER, "hit", "()V", false);
                                    if (!hud) {
                                        return;
                                    }
                                    if (site == Site.VULKAN_FRAME) {
                                        // VulkanMod / Polydium present hooks feed the Win32
                                        // layered-window HUD path instead of OpenGL.
                                        super.visitMethodInsn(
                                                Opcodes.INVOKESTATIC,
                                                BRIDGE,
                                                "frameVulkan",
                                                "()V",
                                                false);
                                        return;
                                    }
                                    if (site == Site.DISPLAY_UPDATE) {
                                        // LWJGL 2 KEY_RSHIFT is 54 (42 is Left Shift).
                                        super.visitIntInsn(Opcodes.SIPUSH, 54);
                                        super.visitMethodInsn(
                                                Opcodes.INVOKESTATIC,
                                                "org/lwjgl/input/Keyboard",
                                                "isKeyDown",
                                                "(I)Z",
                                                false);
                                        super.visitMethodInsn(
                                                Opcodes.INVOKESTATIC,
                                                BRIDGE,
                                                "keyHeld",
                                                "(Z)V",
                                                false);
                                    } else {
                                        super.visitVarInsn(Opcodes.LLOAD, 0);
                                        super.visitIntInsn(Opcodes.SIPUSH, 344);
                                        super.visitMethodInsn(
                                                Opcodes.INVOKESTATIC,
                                                GLFW,
                                                "glfwGetKey",
                                                "(JI)I",
                                                false);
                                        super.visitMethodInsn(
                                                Opcodes.INVOKESTATIC,
                                                BRIDGE,
                                                "keyHeld",
                                                "(I)V",
                                                false);
                                    }
                                    for (int[] input : INPUTS) {
                                        emitInput(
                                                this,
                                                site,
                                                input[0],
                                                input[1],
                                                input[2],
                                                input[3] != 0);
                                    }
                                    super.visitMethodInsn(
                                            Opcodes.INVOKESTATIC,
                                            BRIDGE,
                                            "frame",
                                            "()V",
                                            false);
                                }
                            };
                        }
                    },
                    0);
            if (Boolean.getBoolean("vantage.stats.debug")) {
                System.err.println("[Vantage] instrumented frame present calls in " + className);
            }
            return writer.toByteArray();
        } catch (Throwable error) {
            if (Boolean.getBoolean("vantage.stats.debug")) {
                System.err.println("[Vantage] frame transform failed for " + className + ": " + error);
            }
            // A broken transform must never stop the game from booting.
            return null;
        }
    }
}
