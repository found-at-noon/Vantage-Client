package dev.vantage.agent;

import java.lang.instrument.ClassFileTransformer;
import java.security.ProtectionDomain;

import org.objectweb.asm.ClassReader;
import org.objectweb.asm.ClassVisitor;
import org.objectweb.asm.ClassWriter;
import org.objectweb.asm.MethodVisitor;
import org.objectweb.asm.Opcodes;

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
    public SwapTransformer() {}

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
            ClassWriter writer = new ClassWriter(reader, 0);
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
