import assert from "node:assert/strict";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { chromium } from "playwright";

const browser = await chromium.launch();
try {
  const url = pathToFileURL(resolve("dist/index.html")).href;
  const host = await browser.newPage({ viewport: { width: 1100, height: 800 } });
  await host.addInitScript(() => {
    window.__TAURI__ = { event: { listen: async () => () => {} } };
    window.__TAURI_INTERNALS__ = { transformCallback: () => 1, invoke: async (cmd, args) => {
      if (cmd === "attach_settings_overlay_command") window.overlay = args.payload;
      if (cmd === "list_items") return { items: [], total: 0 };
      if (cmd === "external_default_app_guide_status") return { done: true };
      return [];
    } };
  });
  await host.goto(url);
  const child = await browser.newPage();
  await child.addInitScript(() => {
    window.__NUTBOOK_SETTINGS_OVERLAY__ = true;
    window.__NUTBOOK_SETTINGS_OVERLAY_MODE__ = "menu";
  });
  await child.goto(url);
  for (const [height, extra] of [[800, false], [800, true], [190, false]]) {
    await host.setViewportSize({ width: 1100, height });
    for (const page of [host, child]) {
      await page.evaluate(extra => {
        const menu = document.getElementById("hostSettingsMenu");
        menu.querySelector(".extra")?.remove();
        if (extra) {
          const row = menu.lastElementChild.cloneNode(true);
          row.classList.add("extra");
          menu.append(row);
        }
      }, extra);
    }
    const bounds = await host.evaluate(async () => {
      await openSettingsOverlay("agents", "menu");
      return window.overlay.bounds;
    });
    assert.equal(bounds.y + bounds.height, height - 18);
    assert.equal(await host.locator("#hostSettingsMenu").isVisible(), false);
    await child.setViewportSize({ width: bounds.width, height: bounds.height });
    const result = await child.locator("#hostSettingsMenu").evaluate(menu => {
      const rect = menu.getBoundingClientRect();
      const first = menu.firstElementChild.getBoundingClientRect().top;
      menu.scrollTop = menu.scrollHeight;
      const last = menu.lastElementChild.getBoundingClientRect().bottom;
      menu.scrollTop = 0;
      return { top: rect.top, first, last, fits: menu.clientHeight === menu.scrollHeight };
    });
    assert(result.top >= 0 && result.first > 0 && result.last < bounds.height, JSON.stringify(result));
    if (height === 800) assert(result.top > 0 && result.fits);
  }
  console.log("HTML settings menu fits native bounds with six rows, an extra row and a short window");
} finally {
  await browser.close();
}
