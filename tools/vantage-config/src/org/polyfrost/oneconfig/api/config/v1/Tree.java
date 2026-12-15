package org.polyfrost.oneconfig.api.config.v1;

import java.io.IOException;
import java.lang.reflect.Field;
import java.lang.reflect.Modifier;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.Map;
import java.util.Objects;
import java.util.Set;

/**
 * A small flat JSON configuration tree used by Polydium's toggle class.
 * It reads and writes config/&lt;id&gt;.json without any third-party library.
 */
public class Tree {
    private final String id;
    private final Path file;
    private final Map<String, Object> fileValues;
    private final Map<String, Field> fields = new LinkedHashMap<>();
    private final Map<String, Object> values = new LinkedHashMap<>();
    private final Map<String, Object> savedValues = new LinkedHashMap<>();
    private boolean changedOnLoad;

    private Tree(String id) {
        this.id = id;
        String fileName = id.endsWith(".json") ? id : id + ".json";
        this.file = Paths.get("config", fileName);
        this.fileValues = readFile(file);
    }

    public static Tree tree() {
        return new Tree("config");
    }

    public static Tree tree(String id) {
        return new Tree(id);
    }

    public String getId() {
        return id;
    }

    public void bindStaticFields(Object target) {
        if (target == null) {
            return;
        }
        for (Field field : target.getClass().getDeclaredFields()) {
            int modifiers = field.getModifiers();
            if (!Modifier.isStatic(modifiers) || Modifier.isTransient(modifiers) || field.isSynthetic()) {
                continue;
            }
            Class<?> type = field.getType();
            if (!isSupported(type)) {
                continue;
            }
            field.setAccessible(true);
            Object defaultValue;
            try {
                defaultValue = field.get(null);
            } catch (IllegalAccessException exception) {
                continue;
            }
            Object value = defaultValue;
            String name = field.getName();
            if (fileValues != null && fileValues.containsKey(name)) {
                Object converted = convert(fileValues.get(name), type);
                if (converted != null) {
                    value = converted;
                }
            } else {
                changedOnLoad = true;
            }
            try {
                field.set(null, value);
            } catch (IllegalAccessException ignored) {
                continue;
            }
            fields.put(name, field);
            values.put(name, value);
            savedValues.put(name, value);
        }
        if (changedOnLoad) {
            try {
                writeFile();
            } catch (RuntimeException ignored) {
                // Keep defaults in memory even if the config directory is read-only.
            }
        }
    }

    public Map<String, Object> snapshot() {
        for (Map.Entry<String, Field> entry : fields.entrySet()) {
            try {
                values.put(entry.getKey(), entry.getValue().get(null));
            } catch (IllegalAccessException ignored) {
                // Keep the previously known value.
            }
        }
        return new LinkedHashMap<>(values);
    }

    public Set<String> changedKeysSinceSave() {
        snapshot();
        Set<String> changed = new LinkedHashSet<>();
        for (Map.Entry<String, Object> entry : values.entrySet()) {
            if (!Objects.equals(entry.getValue(), savedValues.get(entry.getKey()))) {
                changed.add(entry.getKey());
            }
        }
        return changed;
    }

    public void save() {
        snapshot();
        writeFile();
        savedValues.clear();
        savedValues.putAll(values);
    }

    private static boolean isSupported(Class<?> type) {
        return type == boolean.class
                || type == int.class
                || type == long.class
                || type == float.class
                || type == double.class
                || type == String.class;
    }

    private static Object convert(Object raw, Class<?> type) {
        try {
            if (type == boolean.class) {
                if (raw instanceof Boolean) {
                    return raw;
                }
                if (raw instanceof Number) {
                    return ((Number) raw).intValue() != 0;
                }
                if (raw instanceof String) {
                    return Boolean.parseBoolean((String) raw);
                }
                return null;
            }
            if (type == int.class) {
                if (raw instanceof Number) {
                    return ((Number) raw).intValue();
                }
                if (raw instanceof String) {
                    return Integer.parseInt((String) raw);
                }
                return null;
            }
            if (type == long.class) {
                if (raw instanceof Number) {
                    return ((Number) raw).longValue();
                }
                if (raw instanceof String) {
                    return Long.parseLong((String) raw);
                }
                return null;
            }
            if (type == float.class) {
                if (raw instanceof Number) {
                    return ((Number) raw).floatValue();
                }
                if (raw instanceof String) {
                    return Float.parseFloat((String) raw);
                }
                return null;
            }
            if (type == double.class) {
                if (raw instanceof Number) {
                    return ((Number) raw).doubleValue();
                }
                if (raw instanceof String) {
                    return Double.parseDouble((String) raw);
                }
                return null;
            }
            if (type == String.class) {
                return String.valueOf(raw);
            }
        } catch (NumberFormatException ignored) {
            return null;
        }
        return null;
    }

    private static Map<String, Object> readFile(Path file) {
        if (!Files.isRegularFile(file)) {
            return null;
        }
        try {
            String text = Files.readString(file, StandardCharsets.UTF_8);
            if (!text.isEmpty() && text.charAt(0) == '\ufeff') {
                text = text.substring(1);
            }
            Object parsed = new JsonParser(text).parseValue();
            if (!(parsed instanceof Map<?, ?> map)) {
                return null;
            }
            Map<String, Object> result = new LinkedHashMap<>();
            for (Map.Entry<?, ?> entry : map.entrySet()) {
                if (entry.getKey() instanceof String key) {
                    result.put(key, entry.getValue());
                }
            }
            return result;
        } catch (IOException | RuntimeException ignored) {
            return null;
        }
    }

    private void writeFile() {
        if (fields.isEmpty()) {
            return;
        }
        StringBuilder out = new StringBuilder();
        out.append("{\n");
        int index = 0;
        for (Map.Entry<String, Field> entry : fields.entrySet()) {
            Object value;
            try {
                value = entry.getValue().get(null);
            } catch (IllegalAccessException exception) {
                value = values.get(entry.getKey());
            }
            if (index++ > 0) {
                out.append(",\n");
            }
            out.append("  ");
            appendString(out, entry.getKey());
            out.append(": ");
            appendValue(out, value);
        }
        out.append("\n}\n");
        try {
            Path parent = file.getParent();
            if (parent != null) {
                Files.createDirectories(parent);
            }
            Files.writeString(file, out.toString(), StandardCharsets.UTF_8);
        } catch (IOException exception) {
            throw new RuntimeException(exception);
        }
    }

    private static void appendValue(StringBuilder out, Object value) {
        if (value instanceof Boolean || value instanceof Number) {
            out.append(value);
        } else if (value instanceof String string) {
            appendString(out, string);
        } else {
            out.append("null");
        }
    }

    private static void appendString(StringBuilder out, String value) {
        out.append('"');
        for (int i = 0; i < value.length(); i++) {
            char c = value.charAt(i);
            switch (c) {
                case '"' -> out.append("\\\"");
                case '\\' -> out.append("\\\\");
                case '\b' -> out.append("\\b");
                case '\f' -> out.append("\\f");
                case '\n' -> out.append("\\n");
                case '\r' -> out.append("\\r");
                case '\t' -> out.append("\\t");
                default -> {
                    if (c < 0x20) {
                        out.append(String.format("\\u%04x", (int) c));
                    } else {
                        out.append(c);
                    }
                }
            }
        }
        out.append('"');
    }

    private static final class JsonParser {
        private final String text;
        private int index;

        JsonParser(String text) {
            this.text = text;
        }

        Object parseValue() {
            skipWhitespace();
            if (index >= text.length()) {
                return null;
            }
            char c = text.charAt(index);
            if (c == '{') {
                return parseObject();
            }
            if (c == '[') {
                skipComposite('[', ']');
                return null;
            }
            if (c == '"') {
                return parseString();
            }
            if (text.startsWith("true", index)) {
                index += 4;
                return Boolean.TRUE;
            }
            if (text.startsWith("false", index)) {
                index += 5;
                return Boolean.FALSE;
            }
            if (text.startsWith("null", index)) {
                index += 4;
                return null;
            }
            return parseNumber();
        }

        private Map<String, Object> parseObject() {
            Map<String, Object> map = new LinkedHashMap<>();
            index++;
            skipWhitespace();
            if (peek('}')) {
                index++;
                return map;
            }
            while (index < text.length()) {
                skipWhitespace();
                String key = parseString();
                skipWhitespace();
                expect(':');
                Object value = parseValue();
                map.put(key, value);
                skipWhitespace();
                if (peek(',')) {
                    index++;
                    continue;
                }
                expect('}');
                return map;
            }
            return map;
        }

        private String parseString() {
            expect('"');
            StringBuilder out = new StringBuilder();
            while (index < text.length()) {
                char c = text.charAt(index++);
                if (c == '"') {
                    return out.toString();
                }
                if (c != '\\') {
                    out.append(c);
                    continue;
                }
                if (index >= text.length()) {
                    break;
                }
                char escaped = text.charAt(index++);
                switch (escaped) {
                    case '"' -> out.append('"');
                    case '\\' -> out.append('\\');
                    case '/' -> out.append('/');
                    case 'b' -> out.append('\b');
                    case 'f' -> out.append('\f');
                    case 'n' -> out.append('\n');
                    case 'r' -> out.append('\r');
                    case 't' -> out.append('\t');
                    case 'u' -> {
                        if (index + 4 <= text.length()) {
                            out.append((char) Integer.parseInt(text.substring(index, index + 4), 16));
                            index += 4;
                        }
                    }
                    default -> out.append(escaped);
                }
            }
            return out.toString();
        }

        private Object parseNumber() {
            int start = index;
            while (index < text.length()) {
                char c = text.charAt(index);
                if ((c >= '0' && c <= '9') || c == '-' || c == '+' || c == '.' || c == 'e' || c == 'E') {
                    index++;
                } else {
                    break;
                }
            }
            String token = text.substring(start, index);
            if (token.isEmpty()) {
                index++;
                return null;
            }
            try {
                if (token.contains(".") || token.contains("e") || token.contains("E")) {
                    return Double.parseDouble(token);
                }
                return Long.parseLong(token);
            } catch (NumberFormatException ignored) {
                return null;
            }
        }

        private void skipComposite(char open, char close) {
            int depth = 0;
            while (index < text.length()) {
                char c = text.charAt(index++);
                if (c == '"') {
                    index--;
                    parseString();
                } else if (c == open) {
                    depth++;
                } else if (c == close) {
                    depth--;
                    if (depth == 0) {
                        return;
                    }
                }
            }
        }

        private void skipWhitespace() {
            while (index < text.length() && Character.isWhitespace(text.charAt(index))) {
                index++;
            }
        }

        private boolean peek(char expected) {
            return index < text.length() && text.charAt(index) == expected;
        }

        private void expect(char expected) {
            if (index >= text.length() || text.charAt(index) != expected) {
                throw new IllegalArgumentException("Expected " + expected + " at " + index);
            }
            index++;
        }
    }
}
