package dev.vantage.agent;

import java.lang.instrument.ClassFileTransformer;
import java.security.ProtectionDomain;

import dev.vantage.agent.asm.ClassReader;
import dev.vantage.agent.asm.ClassVisitor;
import dev.vantage.agent.asm.ClassWriter;
import dev.vantage.agent.asm.MethodVisitor;
import dev.vantage.agent.asm.Opcodes;

/**
 * Adds a single {@code FrameCounters.hit()} call to the frame-present call of
 * each LWJGL generation:
 *
 * <ul>
 *   <li>LWJGL 2 (Minecraft 1.8.9): {@code org.lwjgl.opengl.Display.update()}</li>
 *   <li>LWJGL 3 (1.13+): {@code org.lwjgl.glfw.GLFW.glfwSwapBuffers(long)}</li>
 * </ul>
 *
 * Instrumenting these stable library methods avoids per-version Minecraft
 * mappings. Both calls run on the render thread and happen once per frame.
 */
public final class SwapTransformer implements ClassFileTransformer {
    private final boolean hud;

    public SwapTransformer() {
        this(false);
    }

    public SwapTransformer(boolean hud) {
        this.hud = hud;
    }

    private static final String GLFW = "org/lwjgl/glfw/GLFW";
    private static final String DISPLAY = "org/lwjgl/opengl/Display";
    private static final String COUNTER = "dev/vantage/agent/FrameCounters";

    @Override
    public byte[] transform(
            ClassLoader loader,
            String className,
            Class<?> classBeingRedefined,
            ProtectionDomain protectionDomain,
            byte[] classfileBuffer) {
        if (!GLFW.equals(className) && !DISPLAY.equals(className)) {
            return null;
        }
        try {
            ClassReader reader = new ClassReader(classfileBuffer);
            ClassWriter writer = new ClassWriter(reader, ClassWriter.COMPUTE_MAXS);
            final boolean isGlfw = GLFW.equals(className);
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
                            if (!isFramePresent(name, descriptor)) {
                                return visitor;
                            }
                            return new MethodVisitor(Opcodes.ASM9, visitor) {
                                @Override
                                public void visitCode() {
                                    super.visitCode();
                                    super.visitMethodInsn(
                                            Opcodes.INVOKESTATIC, COUNTER, "hit", "()V", false);
                                    if (hud) {
                                        if (isGlfw) {
                                            super.visitVarInsn(Opcodes.LLOAD, 0);
                                            super.visitIntInsn(Opcodes.SIPUSH, 344);
                                            super.visitMethodInsn(
                                                    Opcodes.INVOKESTATIC,
                                                    "org/lwjgl/glfw/GLFW",
                                                    "glfwGetKey",
                                                    "(JI)I",
                                                    false);
                                            super.visitMethodInsn(
                                                    Opcodes.INVOKESTATIC,
                                                    "dev/vantage/agent/HudBridge",
                                                    "keyHeld",
                                                    "(I)V",
                                                    false);
                                        } else {
                                            super.visitIntInsn(Opcodes.SIPUSH, 42);
                                            super.visitMethodInsn(
                                                    Opcodes.INVOKESTATIC,
                                                    "org/lwjgl/input/Keyboard",
                                                    "isKeyDown",
                                                    "(I)Z",
                                                    false);
                                            super.visitMethodInsn(
                                                    Opcodes.INVOKESTATIC,
                                                    "dev/vantage/agent/HudBridge",
                                                    "keyHeld",
                                                    "(Z)V",
                                                    false);
                                        }
                                        super.visitMethodInsn(
                                                Opcodes.INVOKESTATIC,
                                                "dev/vantage/agent/HudBridge",
                                                "frame",
                                                "()V",
                                                false);
                                    }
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

    private static boolean isFramePresent(String name, String descriptor) {
        return ("glfwSwapBuffers".equals(name) && "(J)V".equals(descriptor))
                || ("update".equals(name) && "()V".equals(descriptor));
    }
}
