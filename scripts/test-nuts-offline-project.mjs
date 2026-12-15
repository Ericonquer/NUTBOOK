import assert from "node:assert/strict";
import { cp, mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { basename, dirname, join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { chromium } from "playwright";

// Exercise a relocated file:// delivery without the authoring workspace or a server.
const source = resolve(process.argv[2] || "tests/fixtures/nuts/html-project/draft.html");
const initialK = Number(process.argv[3] || 3);
const browser = await chromium.launch();
const folder = await mkdtemp(join(tmpdir(), "nuts offline "));
try {
  const entry = join(folder, basename(source));
  await cp(source, entry);
  await cp(join(dirname(source), "assets"), join(folder, "assets"), { recursive: true });
  for (const width of [375, 1100]) {
    const page = await browser.newPage({ offline: true, viewport: { width, height: 800 } });
    const issues = [];
    page.on("pageerror", error => issues.push(error.message));
    page.on("requestfailed", request => issues.push(request.url()));
    page.on("request", request => {
      if (!request.url().startsWith(pathToFileURL(folder).href + "/")) issues.push(request.url());
    });
    await page.goto(pathToFileURL(entry).href);
    const selected = page.locator("button[aria-pressed=true]");
    assert.equal(await selected.innerText(), "K = " + initialK);
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true);
    assert(await page.evaluate(async () => {
      const icon = new Image();
      icon.src = "assets/mark.png";
      if (!getComputedStyle(document.querySelector("header span")).backgroundImage.includes(icon.src)) return false;
      await icon.decode();
      return icon.naturalWidth > 0;
    }));
    for (const [k, percent] of [[1, "100%"], [3, "66.7%"], [5, "60%"]]) {
      await page.getByRole("button", { name: "K = " + k }).click();
      assert((await page.locator("#votes").innerText()).includes(percent));
    }
    await page.reload();
    assert.equal(await selected.innerText(), "K = " + initialK);
    assert.deepEqual(issues, []);
    await page.close();
  }
  console.log("Offline project passed at 375 and 1100 px:", basename(entry));
} finally {
  await browser.close();
  await rm(folder, { recursive: true, force: true });
}
