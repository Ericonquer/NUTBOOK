import assert from "node:assert/strict";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { chromium } from "playwright";

const browser = await chromium.launch();
try {
  const page = await browser.newPage();
  page.setDefaultTimeout(4000);
  await page.goto(pathToFileURL(resolve("tests/fixtures/nuts/html-report/draft.html")).href);
  await page.addScriptTag({ path: "dist/document-revisions.js" });
  await page.evaluate(() => {
    window.__TAURI_INTERNALS__ = { invoke: async (_, data) => { window.point = data; } };
    window.hoverBox = () => [...document.documentElement.children].find(el => el.shadowRoot)?.shadowRoot.firstElementChild;
  });
  for (const id of [17, -1]) {
    await page.evaluate(id => installRevisionPins(id, "session", [], true, false), id);
    for (const selector of ["#bar", "#unit"]) {
      await page.locator(selector).hover();
      await page.waitForFunction(selector => {
        const box = window.hoverBox()?.getBoundingClientRect();
        const el = document.querySelector(selector).getBoundingClientRect();
        return box && el.width && ["left", "top", "width", "height"].every(k => Math.abs(box[k] - el[k]) < 1);
      }, selector);
    }
    await page.mouse.move(1, 1);
    await page.locator("#unit").hover();
    await page.waitForFunction(() => hoverBox().style.display === "block");
    await page.evaluate(() => document.querySelector("#unit").dispatchEvent(new PointerEvent("pointerout", { bubbles: true })));
    assert.equal(await page.evaluate(() => hoverBox().style.display), "none");
    await page.locator("#unit").click();
    const payload = await page.evaluate(() => window.point);
    assert.equal(payload.itemId, id);
    assert.equal(payload.point.selector, "#unit");
    await page.keyboard.press("Escape");
    assert.equal(await page.evaluate(() => hoverBox().style.display), "none");
    await page.evaluate(id => installRevisionPins(id, "session", [], false, false), id);
    await page.locator("#turn").hover();
    assert.equal(await page.evaluate(() => hoverBox().style.display), "none");
    const before = await page.locator("#count").textContent();
    await page.locator("#unit").click();
    assert.notEqual(await page.locator("#count").textContent(), before);
    await page.evaluate(() => window.__nutbookRevisionMarkerOff());
    assert.equal(await page.evaluate(() => hoverBox()), undefined);
  }
  console.log("Library and NUTS hover, click, pause and cleanup passed");
} finally {
  await browser.close();
}
