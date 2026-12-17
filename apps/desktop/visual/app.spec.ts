import { expect, test, type Page } from "@playwright/test";

const VIEWPORTS = [
  { name: "1200x827", width: 1200, height: 827 },
  { name: "1024x640", width: 1024, height: 640 },
] as const;

const FREEZE_CSS = `
  *, *::before, *::after {
    animation: none !important;
    transition: none !important;
    caret-color: transparent !important;
  }
  html, body {
    scrollbar-color: transparent transparent;
  }
  html::-webkit-scrollbar, body::-webkit-scrollbar {
    width: 0;
    height: 0;
  }
`;

async function settle(page: Page): Promise<void> {
  await page.addStyleTag({ content: FREEZE_CSS });
  await page.evaluate(async () => {
    await document.fonts.ready;
    document.querySelector(".screen-viewport")?.scrollTo(0, 0);
    window.scrollTo(0, 0);
  });
  await page.waitForTimeout(250);
}

async function expectNoHorizontalOverflow(page: Page): Promise<void> {
  const metrics = await page.evaluate(() => ({
    scrollWidth: document.documentElement.scrollWidth,
    clientWidth: document.documentElement.clientWidth,
    clippedPrimary: [...document.querySelectorAll<HTMLElement>(".btn--primary")]
      .filter((element) => {
        const style = getComputedStyle(element);
        const rect = element.getBoundingClientRect();
        return (
          style.display !== "none" &&
          style.visibility !== "hidden" &&
          rect.width > 0 &&
          (rect.left < -1 || rect.right > window.innerWidth + 1)
        );
      })
      .map((element) => element.textContent?.trim() ?? "primary button"),
  }));
  expect(metrics.scrollWidth, "horizontal overflow").toBeLessThanOrEqual(
    metrics.clientWidth + 1,
  );
  expect(metrics.clippedPrimary, "clipped primary CTAs").toEqual([]);
}

async function openScreen(page: Page, label: string): Promise<void> {
  if (label === "Settings") {
    await page.getByRole("button", { name: "Settings", exact: true }).click();
  } else {
    await page
      .getByRole("navigation", { name: "Primary" })
      .getByRole("button", { name: label, exact: true })
      .click();
  }
  await settle(page);
}

const FIXED_NOW = new Date("2026-01-15T12:00:00Z").valueOf();

for (const viewport of VIEWPORTS) {
  test.describe(`viewports ${viewport.name}`, () => {
    test.use({ viewport: { width: viewport.width, height: viewport.height } });
    test.beforeEach(async ({ page }) => {
      await page.addInitScript((fixedNow) => {
        const RealDate = Date;
        class FixedDate extends RealDate {
          constructor(...args: ConstructorParameters<typeof Date>) {
            if (args.length === 0) {
              super(fixedNow);
            } else {
              super(...args);
            }
          }

          static override now(): number {
            return fixedNow;
          }
        }
        Object.defineProperty(window, "Date", {
          value: FixedDate,
          configurable: true,
          writable: true,
        });
      }, FIXED_NOW);
    });

    test("Home", async ({ page }) => {
      await page.goto("/");
      await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
      await settle(page);
      await expectNoHorizontalOverflow(page);
      await expect(page).toHaveScreenshot(`home-${viewport.name}.png`);
    });

    test("Versions", async ({ page }) => {
      await page.goto("/");
      await openScreen(page, "Versions");
      await expect(page.getByRole("heading", { name: "Versions & Profiles" })).toBeVisible();
      await expectNoHorizontalOverflow(page);
      await expect(page).toHaveScreenshot(`versions-${viewport.name}.png`);
    });

    test("Stats playtime", async ({ page }) => {
      await page.goto("/");
      await openScreen(page, "Stats");
      await expect(page.getByRole("tab", { name: "Playtime" })).toBeVisible();
      await expect(page.getByLabel("Lifetime playtime summary")).toBeVisible();
      await expectNoHorizontalOverflow(page);
      await expect(page).toHaveScreenshot(`stats-playtime-${viewport.name}.png`);
    });

    test("Stats Performance Lab", async ({ page }) => {
      await page.goto("/");
      await openScreen(page, "Stats");
      await page.getByRole("tab", { name: "Performance Lab" }).click();
      await settle(page);
      await expect(
        page.getByRole("heading", { name: "Start a timed benchmark trial" }),
      ).toBeVisible();
      await expect(page.getByLabel("Performance Lab summary")).toBeVisible();
      await expect(page.getByLabel("Compare benchmark runs")).toBeVisible();
      await expectNoHorizontalOverflow(page);
      await expect(page).toHaveScreenshot(`stats-lab-${viewport.name}.png`);
    });

    test("HUD Studio", async ({ page }) => {
      await page.goto("/");
      await openScreen(page, "HUD");
      await expect(page.getByRole("tab", { name: "modules" })).toBeVisible();
      await expectNoHorizontalOverflow(page);
      await expect(page).toHaveScreenshot(`hud-studio-${viewport.name}.png`);
    });

    test("Console", async ({ page }) => {
      await page.goto("/");
      await openScreen(page, "Console");
      await expect(page.getByRole("heading", { name: /Console/ })).toBeVisible();
      await expectNoHorizontalOverflow(page);
      await expect(page).toHaveScreenshot(`console-${viewport.name}.png`);
    });

    test("Settings", async ({ page }) => {
      await page.goto("/");
      await openScreen(page, "Settings");
      await expect(page.getByRole("navigation", { name: "Settings categories" })).toBeVisible();
      await expectNoHorizontalOverflow(page);
      await expect(page).toHaveScreenshot(`settings-${viewport.name}.png`);
    });

    test("Skin and capes dialog", async ({ page }) => {
      await page.goto("/");
      await page.getByRole("button", { name: "Switch account" }).click();
      await page
        .getByRole("button", { name: "Change skin and capes for Steve_PvP" })
        .click();
      const dialog = page.getByRole("dialog", { name: "Skin & capes" });
      await expect(dialog).toBeVisible();
      await expect(page.getByText("Migrator Cape")).toBeVisible();
      await settle(page);
      await expectNoHorizontalOverflow(page);
      await expect(dialog).toHaveScreenshot(`skin-dialog-${viewport.name}.png`);
    });

    test("3D cape and skin viewers", async ({ page }) => {
      await page.goto("/");
      await page.getByRole("button", { name: "Switch account" }).click();
      await page
        .getByRole("button", { name: "Change skin and capes for Steve_PvP" })
        .click();
      await expect(page.getByRole("dialog", { name: "Skin & capes" })).toBeVisible();

      await page.getByRole("button", { name: "Open 3D preview of Migrator Cape" }).click();
      const capeViewer = page.getByRole("dialog", { name: "Migrator Cape" });
      await expect(capeViewer).toBeVisible();
      await settle(page);
      const capeStage = capeViewer.getByRole("group", { name: /3D preview/ });
      const capeRig = capeViewer.locator(".mc-rig");
      const defaultCapeTransform = await capeRig.evaluate(
        (element) => (element as HTMLElement).style.transform,
      );
      const capeBox = await capeStage.boundingBox();
      expect(capeBox).not.toBeNull();
      if (capeBox) {
        const startX = capeBox.x + capeBox.width / 2;
        const startY = capeBox.y + capeBox.height / 2;
        await page.mouse.move(startX, startY);
        await page.mouse.down();
        await page.mouse.move(startX + 70, startY - 20, { steps: 4 });
        await page.mouse.up();
      }
      await expect
        .poll(() => capeRig.evaluate((element) => (element as HTMLElement).style.transform))
        .not.toBe(defaultCapeTransform);
      await expect(capeViewer).toHaveScreenshot(`cape-viewer-${viewport.name}.png`);
      await capeViewer.getByRole("button", { name: "Reset view" }).click();
      await expect
        .poll(() => capeRig.evaluate((element) => (element as HTMLElement).style.transform))
        .toBe(defaultCapeTransform);
      await capeStage.focus();
      await page.keyboard.press("ArrowRight");
      await expect
        .poll(() => capeRig.evaluate((element) => (element as HTMLElement).style.transform))
        .not.toBe(defaultCapeTransform);
      await page.keyboard.press("Escape");
      await expect(capeViewer).toBeHidden();
      await expect(page.getByRole("dialog", { name: "Skin & capes" })).toBeVisible();

      await page.getByRole("button", { name: "Open 3D skin preview" }).click();
      const skinViewer = page.getByRole("dialog", { name: "3D skin preview" });
      await expect(skinViewer).toBeVisible();
      await settle(page);
      await expect(skinViewer).toHaveScreenshot(`skin-viewer-${viewport.name}.png`);
    });
  });
}
