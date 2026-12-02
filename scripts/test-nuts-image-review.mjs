import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { chromium } from "playwright";

const browser = await chromium.launch();
try {
  const page = await browser.newPage({ viewport: { width: 1100, height: 800 } });
  page.setDefaultTimeout(10000);
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));
  const root = process.env.NUTBOOK_IMAGE_EVIDENCE;
  const evidence = root ? JSON.parse(readFileSync(`${root}/acceptance.json`, "utf8")) : null;
  const imageData = "data:image/png;base64," + (evidence ? readFileSync(evidence.picture).toString("base64") : "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+aX1kAAAAASUVORK5CYII=");
  await page.addInitScript(({imageData}) => {
    window.imageCalls = [];
    window.localStorage.setItem("nutbook.agentIntegrationGuideShown", "1");
    window.testIssue = { id: "agent-test", title: "虚构课堂验收", status: "review", source_name: "sample.md", board_id: "default", result_version: null, latest_version: 2 };
    window.__TAURI__ = { event: { listen: async (name, listener) => { if (name === "nuts-agent-progress") window.agentListener = listener; return () => {}; } } };
    window.__TAURI_INTERNALS__ = { transformCallback: () => 1, invoke: async (cmd, args) => {
      switch (cmd) {
        case "external_default_app_guide_status": return { done: true };
        case "nuts_scene_catalog": return { scenes: [{ id: "quick", tasks: [] }] };
        case "nuts_board_config": return { scene: "quick", rules: { name: "随手记" } };
        case "nuts_boards": return [{ id: "default", name: "随手记" }];
        case "nuts_list": return [window.testIssue];
        case "nuts_issue_context": return { task: { goal: "整理虚构课堂资料" }, rules: { name: "随手记", text: "", version: 1 }, materials: [] };
        case "nuts_drafts": return [{version:2,markdown:'# 真实回传稿件\n\n保留正文。\n\n![真实配图](assets/returned.png)'}];
        case "nuts_review_history": return [];
        case "nuts_draft_image": window.imageCalls.push(args); return imageData;
        case "list_items": return { items: [], total: 0 };
        default: return [];
      }
    } };
  }, {imageData});
  await page.goto(pathToFileURL(resolve("dist/index.html")).href);
  await page.keyboard.press("Control+n");
  await page.locator("#nutsBoardInput").waitFor({ state: "visible" });
  await page.locator("#nutsBoardCancel").click();
  await page.locator("#nutsManageIssues").click();
  await page.locator('[data-nuts-issue="agent-test"]').click();
  await page.locator('[data-version="2"] summary').click();
  const dialog = page.locator('#nutsReviewDialog');
  const picture = dialog.locator('img');
  await picture.waitFor();
  await page.waitForFunction(() => document.querySelector('#nutsReviewDialog img')?.naturalWidth > 0);
  assert.equal(await picture.getAttribute('alt'), '真实配图');
  for (const width of [1100, 720]) {
    await page.setViewportSize({width,height:800});
    assert.equal(await picture.evaluate(node => node.getBoundingClientRect().width <= node.parentElement.getBoundingClientRect().width + 1), true);
  }
  await page.getByRole('button',{name:'返回议题',exact:true}).click();
  await page.locator('[data-version="2"] summary').click();
  await picture.waitFor();
  await page.waitForFunction(() => document.querySelector('#nutsReviewDialog img')?.naturalWidth > 0);
  assert.deepEqual(await page.evaluate(() => window.imageCalls), [
    {issueId:'agent-test',version:2,url:'assets/returned.png',language:'zh-CN'},
    {issueId:'agent-test',version:2,url:'assets/returned.png',language:'zh-CN'}
  ]);
  assert.deepEqual(errors, []);
  console.log('Returned image review passed: issue entry, version-specific image, narrow/wide fit, close/reopen (mock native storage).');
} finally { await browser.close(); }
