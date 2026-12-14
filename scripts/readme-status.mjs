#!/usr/bin/env node
/**
 * Regenerates the feature status table in README.md from docs/feature-status.json.
 * Fails when a "shipped" or "partial" feature's evidence is missing, so the
 * table cannot drift away from the code.
 *
 *   node scripts/readme-status.mjs           # write README
 *   node scripts/readme-status.mjs --check   # fail if README is stale
 */
import { readFileSync, writeFileSync, existsSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const statusPath = join(root, "docs", "feature-status.json");
const readmePath = join(root, "README.md");
const bindingsPath = join(root, "apps", "desktop", "src", "lib", "bindings.generated.ts");

const START = "<!-- FEATURE_STATUS:START -->";
const END = "<!-- FEATURE_STATUS:END -->";

const status = JSON.parse(readFileSync(statusPath, "utf8"));
const bindings = existsSync(bindingsPath) ? readFileSync(bindingsPath, "utf8") : "";
const checkOnly = process.argv.includes("--check");

const problems = [];
for (const feature of status.features) {
  if (!feature.id || !feature.name || !feature.status || !feature.note) {
    problems.push(`feature entry is incomplete: ${JSON.stringify(feature)}`);
    continue;
  }
  if (!["shipped", "partial", "planned"].includes(feature.status)) {
    problems.push(`unknown status "${feature.status}" for ${feature.id}`);
  }
  if (feature.status === "planned") continue;

  for (const path of feature.evidence?.paths ?? []) {
    if (!existsSync(join(root, path))) {
      problems.push(`${feature.id}: missing evidence path ${path}`);
    }
  }
  for (const binding of feature.evidence?.bindings ?? []) {
    const present = new RegExp(`\\b${binding}\\s*:`).test(bindings);
    if (!present) {
      problems.push(`${feature.id}: missing typed binding ${binding} in bindings.generated.ts`);
    }
  }
}

if (problems.length > 0) {
  console.error("feature-status evidence check failed:\n  - " + problems.join("\n  - "));
  process.exit(1);
}

const order = { shipped: 0, partial: 1, planned: 2 };
const badge = (s) =>
  ({
    shipped: "![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square)",
    partial: "![partial](https://img.shields.io/badge/partial-FBBF24?style=flat-square)",
    planned: "![planned](https://img.shields.io/badge/planned-555D70?style=flat-square)",
  })[s];

const rows = [...status.features]
  .sort((a, b) => order[a.status] - order[b.status] || a.name.localeCompare(b.name))
  .map((f) => `| ${badge(f.status)} | **${f.name}** | ${f.note} |`)
  .join("\n");

const block = [
  START,
  "| Status | Feature | What actually works today |",
  "| :--- | :--- | :--- |",
  rows,
  END,
].join("\n");

const readmeRaw = readFileSync(readmePath, "utf8");
// Git on Windows may check the file out with CRLF; compare and write in the
// file's existing line-ending style so CI does not report a false stale table.
const eol = readmeRaw.includes("\r\n") ? "\r\n" : "\n";
const readme = readmeRaw.replace(/\r\n/g, "\n");
const startIndex = readme.indexOf(START);
const endIndex = readme.indexOf(END);

let next;
if (startIndex >= 0 && endIndex > startIndex) {
  next = readme.slice(0, startIndex) + block + readme.slice(endIndex + END.length);
} else {
  next = readme.replace("<!-- FEATURE_STATUS -->", block);
  if (next === readme) {
    console.error("README is missing the FEATURE_STATUS markers.");
    process.exit(1);
  }
}

const output = eol === "\r\n" ? next.replace(/\n/g, "\r\n") : next;

if (checkOnly) {
  if (output !== readmeRaw) {
    console.error("README feature status is stale. Run: pnpm readme:status");
    process.exit(1);
  }
  console.log("readme-status: up to date");
} else {
  writeFileSync(readmePath, output, "utf8");
  console.log(`readme-status: wrote ${status.features.length} features (stage ${status.stage})`);
}
