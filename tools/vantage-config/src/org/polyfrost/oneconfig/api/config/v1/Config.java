package org.polyfrost.oneconfig.api.config.v1;

import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Set;

/**
 * Minimal Vantage-owned replacement for OneConfig's Config base class.
 * Polydium only needs configuration load/save, callback handling, and the
 * category enum from this API.
 */
public abstract class Config {
    public enum Category {
        COMBAT,
        QOL,
        HYPIXEL,
        OTHER,
        PERFORMANCE,
        VISUALS,
        HUD,
        UTILITY
    }

    public final String id;
    public final String title;
    public final String iconPath;
    public final Category category;
    protected Tree tree;
    private final Map<String, Runnable> callbacks = new LinkedHashMap<>();
    private boolean initialized;

    protected Config(String id, String title, String iconPath, Category category) {
        this.id = id;
        this.title = title;
        this.iconPath = iconPath;
        this.category = category;
        this.tree = makeTree();
        this.initialized = true;
    }

    protected Config(String id, String title, Category category) {
        this(id, title, null, category);
    }

    protected Tree makeTree() {
        return Tree.tree();
    }

    public Tree getTree() {
        return tree;
    }

    public void addCallback(String key, Runnable callback) {
        if (key != null && callback != null) {
            callbacks.put(key, callback);
        }
    }

    public void save() {
        if (tree == null) {
            return;
        }
        Set<String> changed = tree.changedKeysSinceSave();
        try {
            tree.save();
        } catch (RuntimeException exception) {
            return;
        }
        for (Map.Entry<String, Runnable> entry : callbacks.entrySet()) {
            if (!changed.contains(entry.getKey())) {
                continue;
            }
            try {
                entry.getValue().run();
            } catch (RuntimeException ignored) {
                // Configuration callbacks must never crash the game.
            }
        }
    }

    public void preload() {
        // Configuration is loaded eagerly by the constructor.
    }

    public boolean isInitialized() {
        return initialized;
    }
}
