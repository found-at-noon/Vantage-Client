import java.io.InputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Enumeration;
import java.util.jar.JarEntry;
import java.util.jar.JarFile;

import org.objectweb.asm.ClassReader;
import org.objectweb.asm.ClassWriter;
import org.objectweb.asm.commons.ClassRemapper;
import org.objectweb.asm.commons.Remapper;

/**
 * Relocates Apache ASM from {@code org/objectweb/asm/} into the agent's private
 * {@code dev/vantage/agent/asm/} package so the agent can load alongside Fabric,
 * Forge and NeoForge loaders that ship their own ASM.
 */
public final class Relocate {
    private static final String FROM = "org/objectweb/asm/";
    private static final String TO = "dev/vantage/agent/asm/";

    private Relocate() {}

    public static void main(String[] args) throws Exception {
        Path source = Path.of(args[0]);
        Path target = Path.of(args[1]);
        Files.createDirectories(target);
        Remapper remapper =
                new Remapper() {
                    @Override
                    public String map(String internalName) {
                        if (internalName.startsWith(FROM)) {
                            return TO + internalName.substring(FROM.length());
                        }
                        return internalName;
                    }
                };
        try (JarFile jar = new JarFile(source.toFile())) {
            Enumeration<JarEntry> entries = jar.entries();
            while (entries.hasMoreElements()) {
                JarEntry entry = entries.nextElement();
                String name = entry.getName();
                if (!name.startsWith(FROM) || !name.endsWith(".class")) {
                    continue;
                }
                String outName = TO + name.substring(FROM.length());
                Path out = target.resolve(outName);
                Files.createDirectories(out.getParent());
                try (InputStream in = jar.getInputStream(entry)) {
                    ClassReader reader = new ClassReader(in);
                    ClassWriter writer = new ClassWriter(0);
                    reader.accept(new ClassRemapper(writer, remapper), 0);
                    Files.write(out, writer.toByteArray());
                }
            }
        }
    }
}
