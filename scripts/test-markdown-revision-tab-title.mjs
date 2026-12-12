import assert from "node:assert/strict";
import { pathToFileURL } from "node:url";
import { resolve } from "node:path";
import { chromium } from "playwright";

const browser = await chromium.launch();
try {
  const page = await browser.newPage();
  page.setDefaultTimeout(10000);
  await page.goto(pathToFileURL(resolve("dist/index.html")).href);
  await page.waitForFunction(() => typeof loadItems === "function" && !appState.isBooting);

  const documentId = await page.evaluate(async () => {
    const original = "# 课堂讨论\n\n等待修订的段落。\n";
    const merged = "# 课堂讨论（新版）\n\nAgent 修订的段落。\n";
    const item = {
      ...mockData.items[0],
      fileName: "classroom-observation.md",
      filePath: "/samples/classroom-observation.md",
      fileType: "markdown",
      fileExt: "md",
      summary: null,
    };
    mockData.items = [item];
    appState.homeLayout = "grid";
    appState.browseMode = "all";
    let body = original;
    const previousInvoke = invoke;
    invoke = async (command, args) => {
      switch (command) {
        case "get_item_detail":
          // Mirrors Rust's flattened ItemDetail, including the summary excerpt.
          return { ...item, fileHash: "current-hash" };
        case "get_item_preview":
          return { itemId: item.id, fileType: "markdown", raw: body, html: "<p>课堂讨论</p>", editable: true };
        case "pending_document_revision":
          return null;
        case "dispatch_document_revision":
          return "round-1";
        case "apply_document_revision":
          body = merged;
          item.summary = "Agent 修订的段落。";
          return { body };
        default:
          return previousInvoke(command, args);
      }
    };
    await loadItems();
    return item.id;
  });

  await page.locator(`[data-open-item="${documentId}"]`).click();
  await page.waitForFunction(id => getActiveTab()?.id === id && getActiveTab()?.preview?.fileType === "markdown", documentId);
  const tabLabel = page.locator(`[data-tab-id="${documentId}"] > span:not(.material-symbols-outlined)`);
  assert.equal(await tabLabel.textContent(), "classroom-observation.md");

  await page.evaluate(() => openRevisionPanel(getActiveTab(), { kind: "whole" }));
  const pane = page.locator(".document-revision-pane");
  await pane.locator("textarea").fill("请修订正文。");
  await pane.getByRole("button", { name: /保存标注|Save annotation/ }).click();
  await pane.locator(".nuts-picker-trigger").click();
  await page.getByRole("option", { name: "Codex" }).click();
  await pane.getByRole("button", { name: /派发 1 条|Dispatch 1/ }).click();
  await page.waitForFunction(() => getActiveTab()?.markdownBaseline?.includes("Agent 修订的段落。"));

  assert.equal(await tabLabel.textContent(), "classroom-observation.md");
  assert.equal(await page.evaluate(() => getActiveTab().item.summary), "Agent 修订的段落。");
  console.log("Markdown revision writeback preserves the tab filename when the detail contains a text summary.");
} finally {
  await browser.close();
}
