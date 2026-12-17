import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { ModsPanel } from "../components/versions/ModsPanel";
import { classifyEra, crashSignatures, detectSignature, preflight, profiles, requiredJava } from "./fixtures";
import {
  formatDuration,
  formatRelativeTime,
  joinClass,
  memoryLabel,
  percent,
  titleCase,
} from "./format";
import { formatPhase, loaderLabels } from "./labels";
import { recentProfiles, sortProfilesByRecency } from "./profiles";

describe("fixture helpers mirror the Rust launch rules", () => {
  it("classifies eras and Java versions", () => {
    expect(classifyEra("1.8.9")).toBe("legacy_pvp");
    expect(classifyEra("1.12.2")).toBe("legacy_pvp");
    expect(classifyEra("1.16.5")).toBe("classic");
    expect(classifyEra("1.20.4")).toBe("modern");
    expect(classifyEra("1.21.11")).toBe("modern");
    expect(classifyEra("26w01a")).toBe("snapshot");
    expect(requiredJava("legacy_pvp")).toBe(8);
    expect(requiredJava("classic")).toBe(17);
    expect(requiredJava("modern")).toBe(21);
  });

  it("reports blocking preflight errors and loader-specific Java", () => {
    const blocked = preflight("1.21.4", 0, 0, "fabric");
    expect(blocked.canLaunch).toBe(false);
    expect(blocked.checks.find((check) => check.id === "memory")?.state).toBe("error");
    const ornithe = preflight("1.8.9", 4, 0, "ornithe");
    expect(ornithe.javaMajor).toBe(25);
    expect(ornithe.canLaunch).toBe(true);
  });

  it("matches Crash Doctor signatures and exposes real repair kinds", () => {
    expect(detectSignature("java.lang.OutOfMemoryError: Java heap space")?.id).toBe("oom-heap");
    expect(detectSignature("MissingDependencyException: cloth-config")?.fixKind).toBe(
      "resolve_deps",
    );
    expect(detectSignature("GLFW error 65542: pixel format not accelerated")?.fixKind).toBe(
      "use_vulkan",
    );
    expect(detectSignature("no known failure here")).toBeNull();
    expect(crashSignatures.find((sig) => sig.id === "mixin-conflict")?.fixKind).toBe(
      "disable_mod",
    );
  });

  it("formats telemetry and phase labels consistently", () => {
    expect(formatDuration(0)).toBe("0s");
    expect(formatDuration(65)).toBe("1m 05s");
    expect(formatDuration(3_661)).toBe("1h 01m");
    expect(formatDuration(90_000)).toBe("1d 1h");
    expect(percent(91.6)).toBe("92%");
    expect(memoryLabel(4)).toBe("4 GB");
    expect(memoryLabel(2.5)).toBe("2.5 GB");
    expect(titleCase("legacy_pvp")).toBe("Legacy Pvp");
    expect(joinClass("a", false, "b", null, undefined)).toBe("a b");
    expect(formatPhase("libraries")).toBe("Libraries");
    expect(formatPhase(null)).toBe("Starting");
    expect(loaderLabels.neo_forge).toBe("NeoForge");
  });

  it("formats real recency timestamps and sorts recent profiles", () => {
    const now = 1_700_000_000;
    expect(formatRelativeTime(0, "Never", now)).toBe("Never");
    expect(formatRelativeTime(now - 10, "Never", now)).toBe("just now");
    expect(formatRelativeTime(now - 300, "Never", now)).toBe("5m ago");
    expect(formatRelativeTime(now - 7200, "Never", now)).toBe("2h ago");
    expect(formatRelativeTime(now - 90_000, "Never", now)).toBe("Yesterday");
    expect(formatRelativeTime(now - 345_600, "Never", now)).toBe("4 days ago");
    expect(formatRelativeTime(now - 604_800, "Never", now)).toBe("Last week");

    const recent = recentProfiles(profiles);
    expect(recent.map((profile) => profile.id)).toEqual([
      "hypixel-189",
      "smp-1214",
      "tech-1122",
    ]);
    expect(recent.some((profile) => profile.id === "vanilla-204")).toBe(false);

    const activeOld = profiles.map((profile) => ({ ...profile }));
    activeOld[0].lastPlayedAt = 1;
    const ordered = sortProfilesByRecency(activeOld);
    expect(ordered[0].id).toBe("smp-1214");
    expect(ordered.findIndex((profile) => profile.id === "hypixel-189")).toBeGreaterThan(3);
    expect(recentProfiles(activeOld).map((profile) => profile.id)).toEqual([
      "smp-1214",
      "tech-1122",
      "vanilla-204",
    ]);
  });
});

describe("ModsPanel rendering", () => {
  it("renders toggles for external jars but not managed preset jars", () => {
    const markup = renderToStaticMarkup(
      createElement(ModsPanel, {
        mods: [
          { filename: "sodium.jar", enabled: true, managed: true },
          { filename: "custom.jar", enabled: true, managed: false },
          { filename: "disabled.jar", enabled: false, managed: false },
        ],
        loading: false,
        busyFile: null,
        onToggle: () => {},
      }),
    );
    expect(markup).toContain("custom.jar");
    expect(markup).toContain("Disable");
    expect(markup).toContain("Enable");
    expect(markup).not.toContain("Toggle sodium");
    expect(markup.match(/>Disable</g)?.length).toBe(1);
    expect(markup.match(/>Enable</g)?.length).toBe(1);
  });
});
