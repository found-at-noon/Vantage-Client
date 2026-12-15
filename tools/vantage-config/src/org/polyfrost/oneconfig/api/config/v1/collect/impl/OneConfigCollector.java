package org.polyfrost.oneconfig.api.config.v1.collect.impl;

import org.polyfrost.oneconfig.api.config.v1.Tree;

/**
 * Reflects Polydium's static toggle fields into the Vantage configuration tree.
 */
public class OneConfigCollector {
    public void handle(Tree tree, Object target, int depth) {
        if (tree != null) {
            tree.bindStaticFields(target);
        }
    }
}
