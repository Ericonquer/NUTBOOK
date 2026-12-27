import { checkNestedCorner } from "./corner-assertions.mjs";
import assert from "node:assert/strict";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { chromium, webkit } from "playwright";

const browser = await (process.env.NUTBOOK_CAPTURE_BROWSER === "webkit" ? webkit : chromium).launch();
try {
  const page = await browser.newPage({ viewport: { width: 1100, height: 800 }, reducedMotion: "reduce" });
  page.setDefaultTimeout(10000);
  await page.addInitScript(() => {
    window.testFullscreen = false;
    window.__TAURI_INTERNALS__ = { transformCallback: () => 1, invoke: async command => {
      switch (command) {
        case "plugin:window|is_fullscreen": return window.testFullscreen;
        case "external_default_app_guide_status": return { done: true };
        case "list_items": return { items: [], total: 0 };
        case "nuts_boards": return [{ id: "default", name: "随手记" }];
        case "nuts_candidate_batches": return window.newDelivery || [];
        case "nuts_board_cards":
          return [{ id: "note", kind: "note", title: "白板验收", excerpt: "白板验收", x: 30, y: 52 }];
        default: return [];
      }
    } };
  });
  const openBoard = async () => {
    await page.locator("#nutsEntry").click();
    await page.locator('.nuts-card[data-card-id="note"]').waitFor();
  };
  await page.goto(pathToFileURL(resolve("dist/index.html")).href);
  await openBoard();
  const toolbar = page.locator("#nutsDrawerButtons");
  const handle = page.locator("#nutsCabinetHandle");
  const viewport = page.locator("#nutsBoardViewport");
  const board = page.locator("#nutsBoard");
  const card = page.locator('.nuts-card[data-card-id="note"]');
  await toolbar.waitFor({ state: "hidden" });
  await handle.waitFor();
  const indicator = handle.locator(".nuts-dock-update");
  await indicator.waitFor();
  assert.match(await handle.getAttribute("aria-label"), /收件箱/);
  await handle.hover();
  await toolbar.locator(".nuts-drawer-toggle").first().click();
  await page.keyboard.press("Escape");
  await page.mouse.move(20, 20);
  await page.evaluate(() => document.activeElement.blur());
  await toolbar.waitFor({ state: "hidden" });
  assert.equal(await indicator.isVisible(), false);
  await page.evaluate(() => { window.newDelivery = [{id:"new", title:"提案", items:[], materials:[]}]; });
  await indicator.waitFor();
  assert.equal(await toolbar.isVisible(), false);
  await page.evaluate(() => { window.testFullscreen = true; window.dispatchEvent(new Event("resize")); });
  await toolbar.waitFor();
  await checkNestedCorner(toolbar.locator(".nuts-drawer-toggle").first(), "#nutsDrawerButtons");
  assert.equal(await handle.isVisible(), false);

  for (const [scale, label] of [[.06, "6%"], [.01, "1%"]]) {
    await viewport.evaluate((node, target) => {
      const current = new DOMMatrix(getComputedStyle(node.querySelector("#nutsBoard")).transform).a;
      const { left, top, width, height } = node.getBoundingClientRect();
      node.dispatchEvent(new WheelEvent("wheel", {
        deltaY: Math.log(current / target) / .006,
        ctrlKey: true, cancelable: true, clientX: left + width / 2, clientY: top + height / 2,
      }));
    }, scale);
    assert.equal(await page.locator("#nutsZoom").textContent(), label);
    assert.ok(await viewport.evaluate(node => parseFloat(getComputedStyle(node).backgroundSize)) >= 10);
    const screenshot = (await viewport.screenshot()).toString("base64");
    const backgroundShare = await viewport.evaluate(async (node, data) => {
      const image = new Image();
      image.src = `data:image/png;base64,${data}`;
      await image.decode();
      const canvas = document.createElement("canvas");
      canvas.width = canvas.height = 44;
      const context = canvas.getContext("2d");
      context.fillStyle = getComputedStyle(node).backgroundColor;
      context.fillRect(0, 0, 1, 1);
      const background = context.getImageData(0, 0, 1, 1).data;
      context.drawImage(image, 36, 34, 44, 44, 0, 0, 44, 44);
      const pixels = context.getImageData(0, 0, 44, 44).data;
      let matches = 0;
      for (let index = 0; index < pixels.length; index += 4) {
        if ([0, 1, 2].every(channel => pixels[index + channel] === background[channel])) matches++;
      }
      return matches / (pixels.length / 4);
    }, screenshot);
    assert.ok(backgroundShare > .8, `${label} canvas background matches only ${backgroundShare} of sampled pixels`);
  }
  await page.locator("#nutsZoomFit").click();

  await page.evaluate(() => { window.testFullscreen = false; window.dispatchEvent(new Event("resize")); });
  await toolbar.waitFor({ state: "hidden" });
  await page.setViewportSize({ width: 1080, height: 680 });
  await toolbar.waitFor({ state: "hidden" });
  await handle.waitFor();
  assert.equal((await handle.boundingBox()).height, 12);
  const before = await viewport.boundingBox();
  const camera = await board.evaluate(node => node.style.transform);
  await page.mouse.move(before.x + 25, before.y + before.height - 4);
  await toolbar.waitFor();
  const dock = await toolbar.boundingBox();
  assert.ok(dock.y >= before.y && dock.y + dock.height <= before.y + before.height + 1);
  assert.deepEqual(await viewport.boundingBox(), before);
  assert.equal(await board.evaluate(node => node.style.transform), camera);
  assert.equal(await toolbar.evaluate(node => getComputedStyle(node).animationName), "none");
  await page.mouse.move(before.x + 25, before.y + 35);
  await toolbar.waitFor({ state: "hidden" });
  await page.mouse.move(before.x + 25, 680 - 3);
  await toolbar.waitFor();
  await page.mouse.move(before.x + 25, before.y + 35);
  await toolbar.waitFor({ state: "hidden" });

  const bounds = await card.boundingBox();
  await page.mouse.move(bounds.x + bounds.width / 2, bounds.y + bounds.height / 2);
  await page.mouse.down();
  await page.mouse.move(before.x + 30, before.y + before.height - 5, { steps: 4 });
  await toolbar.waitFor();
  await page.mouse.move(before.x + 30, before.y + 30);
  await toolbar.waitFor();
  await page.mouse.up();
  await toolbar.waitFor({ state: "hidden" });

  await handle.focus();
  await handle.press("Enter");
  const inbox = toolbar.locator("button").first();
  assert.equal(await inbox.evaluate(node => document.activeElement === node), true);
  await inbox.press("Enter");
  await page.locator("#nutsDrawer").waitFor();
  await page.mouse.move(before.x + 25, before.y + 35);
  assert.equal(await toolbar.isVisible(), true);
  await page.keyboard.press("Escape");
  await page.locator("#nutsDrawer").waitFor({ state: "hidden" });
  await viewport.focus();
  await toolbar.waitFor({ state: "hidden" });

  await page.evaluate(() => { window.testFullscreen = true; window.dispatchEvent(new Event("resize")); });
  await toolbar.waitFor();
  assert.equal(await handle.isVisible(), false);
  await page.evaluate(() => { window.testFullscreen = false; window.dispatchEvent(new Event("resize")); });
  await toolbar.waitFor({ state: "hidden" });

  await page.locator("#settingsButton").click();
  await page.locator('#settingsMenu [data-open-settings-tab="preferences"]').click();
  const preference = page.getByRole("switch", { name: "自动隐藏白板底栏" });
  assert.equal(await preference.getAttribute("aria-checked"), "true");
  await preference.click();
  assert.equal(await preference.getAttribute("aria-checked"), "false");
  await page.locator("#closeSettingsButton").click();
  await toolbar.waitFor();
  assert.ok((await viewport.boundingBox()).height < before.height - 48);
  await page.reload();
  await openBoard();
  await toolbar.waitFor();
  assert.equal(await handle.isVisible(), false);
  console.log("NUTS dock passed: large and small windowed layouts, overlay reveal without camera movement, dragging, keyboard, fullscreen state and persisted preference.");
} finally {
  await browser.close();
}
