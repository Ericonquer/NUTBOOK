import assert from "node:assert/strict";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { chromium } from "playwright";

const browser = await chromium.launch();
try {
  const page = await browser.newPage({ viewport: { width: 1100, height: 800 } });
  page.setDefaultTimeout(5000);
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));
  await page.addInitScript(() => {
    const issue = { id: "sample", title: "课堂观察", status: "review", board_id: "default", latest_version: 1, output_format: "html" };
    localStorage.setItem("nutbook.agentIntegrationGuideShown", "1");
    window.materialCalls = [];
    window.__TAURI__ = { event: { listen: async (event, handler) => {
      if (event === "nuts-issue-file-drop") window.issueDrop = handler;
      return () => {};
    } } };
    window.__TAURI_INTERNALS__ = { transformCallback: () => 1, invoke: async (cmd, args) => {
      switch (cmd) {
        case "external_default_app_guide_status": return { done: true };
        case "nuts_scene_catalog": return { scenes: [{ id: "quick", tasks: [] }] };
        case "nuts_board_config": return { scene: "quick", rules: { name: "随手记" } };
        case "nuts_boards": return [{ id: "default", name: "随手记" }];
        case "attach_html_runtime_controls_overlay_command":
        case "update_html_runtime_controls_overlay_command": window.controls = args.payload; return true;
        case "set_html_runtime_controls_overlay_visibility_command": return true;
        case "nuts_export_markdown": window.saved = args; return null;
        case "nuts_board_link":
        case "nuts_paste_image":
        case "nuts_add_issue_file": window.materialCalls.push([cmd, args.issueId]); return "card";
        case "nuts_update_issue": window.editRequest = args; issue.title = args.title; return;
        case "nuts_agent_status": return {available:true, connected:true};
        case "nuts_agent_dispatch": window.assigned = args; issue.status = "claimed"; return 2;
        case "nuts_queue_review": window.round = args; issue.status = "open"; return;
        case "nuts_review_history": return window.round?.comments || [];
        case "nuts_list": return [{ ...issue, status:window.latestVersion ? "review" : issue.status, latest_version: window.latestVersion ?? 1 }];
        case "nuts_issue_context": return { task: { goal: issue.title }, rules: { name: "随手记", text: "", version: 1 }, materials: [] };
        case "nuts_drafts": return [{ version: 1, runtime_id: -1, markdown: "<p>课堂观察</p>" }];
        case "list_items": return { items: [], total: 0 };
        default: return [];
      }
    } };
  });
  await page.goto(pathToFileURL(resolve("dist/index.html")).href);
  await page.keyboard.press("Control+n");
  await page.locator("#nutsBoardCancel").click();
  await page.locator("#nutsManageIssues").click();
  await page.locator('[data-nuts-issue="sample"]').click();
  await page.locator("#nutsIssues [data-material-board]").waitFor();
  const editIssue = page.locator("#nutsIssues [data-edit-issue]");
  await editIssue.click();
  const title = page.locator(".nuts-edit-fields input");
  await title.fill("放弃");
  await page.evaluate(() => loadNutsIssues());
  assert.equal(await title.inputValue(), "放弃");
  assert(await title.isVisible());
  assert(await editIssue.evaluate(button => button.parentElement.lastElementChild.matches(".nuts-issue-delete")));
  await title.press("Escape");
  assert.equal(await page.evaluate(() => window.editRequest), undefined);
  await editIssue.click();
  await title.fill("更新课堂观察");
  await page.locator(".nuts-edit-fields textarea").fill("核实数据");
  await editIssue.click();
  await title.waitFor({ state: "detached" });
  assert.equal(await page.evaluate(() => window.editRequest.goal), "核实数据");
  await page.evaluate(() => {
    const row = document.querySelector("#nutsIssues article");
    window.pasteIssue = (target, text, files = []) => {
      const event = new Event("paste", { bubbles: true, cancelable: true });
      event.clipboardData = { files, getData: () => text };
      return target.dispatchEvent(event);
    };
    window.nativePaste = [
      window.pasteIssue(row, "ordinary text"),
      window.pasteIssue(row.querySelector("input"), "https://example.invalid"),
      window.pasteIssue(row, "https://example.invalid"),
      window.pasteIssue(row, "", [new File(["test"], "image.png", { type: "image/png" })]),
    ];
    window.issueDrop({ payload: ["old", ["ignored.md"]] });
    window.issueDrop({ payload: ["sample", ["sample.md"]] });
  });
  await page.waitForFunction(() => window.materialCalls.length >= 3);
  assert.deepEqual(await page.evaluate(() => window.nativePaste), [true, true, false, false]);
  assert.deepEqual(await page.evaluate(() => window.materialCalls.sort()), [
    ["nuts_add_issue_file", "sample"], ["nuts_board_link", "sample"], ["nuts_paste_image", "sample"],
  ]);
  await page.evaluate(() => {
    const NativeReader = window.FileReader;
    window.FileReader = class {
      readAsDataURL() { window.finishPaste = () => this.onload(); }
    };
    window.pasteIssue(document.querySelector("#nutsIssues article"), "", [new File(["late"], "late.png", { type: "image/png" })]);
    window.FileReader = NativeReader;
  });
  await page.locator('[data-version="1"] summary').click();
  const pane = page.locator(".document-revision-pane");
  await pane.waitFor();
  await page.evaluate(() => window.finishPaste());
  assert.equal(await page.evaluate(() => window.materialCalls.length), 3);
  assert.equal(await page.locator("#nutsHtmlTools, #documentPinnedActions button").count(), 0);
  await page.waitForFunction(() => window.controls?.toolbar?.nutsReview);
  const overlay = await browser.newPage({ viewport: { width: 300, height: 112 } });
  overlay.setDefaultTimeout(4000);
  overlay.on("pageerror", error => errors.push(error.message));
  await overlay.addInitScript(payload => { window.__NUTBOOK_RUNTIME_CONTROLS__ = payload; },
    await page.evaluate(() => window.controls));
  await overlay.goto(pathToFileURL(resolve("dist/runtime-overlay.html")).href);
  await overlay.evaluate(() => {
    window.actions = [];
    new MutationObserver(() => {
      const prefix = "__NUTBOOK_HTML_CONTROLS__:";
      if (document.title.startsWith(prefix)) window.actions.push(JSON.parse(document.title.slice(prefix.length)));
    }).observe(document.querySelector("title"), { childList: true, subtree: true, characterData: true });
  });
  async function relay(name) {
    const payload = await overlay.waitForFunction(name => window.actions.find(a => a.action === name), name);
    await page.evaluate(p => window.__NUTBOOK_HANDLE_HTML_RUNTIME_CONTROLS_ACTION__(p), await payload.jsonValue());
  }
  await overlay.locator("#moreButton").click();
  await overlay.getByRole("menuitem", { name: "另存文件" }).waitFor();
  assert.equal(await overlay.getByRole("menuitem").count(), 1);
  await overlay.locator("#saveReviewOption").click();
  await relay("save-nuts-review-copy");
  assert.deepEqual(await page.evaluate(() => window.saved), { issueId: "sample", version: 1, result: false, language: "zh-CN" });
  const action = name => pane.getByRole("button", { name, exact: true });
  const send = action("提交并开放修订");
  assert(await send.isDisabled());
  assert(await action("收为成果").evaluate(el => {
    const style = getComputedStyle(el);
    return style.borderTopStyle === "solid" && parseFloat(style.borderTopWidth) >= 1 &&
      style.borderTopColor !== "rgba(0, 0, 0, 0)" && style.borderTopColor !== style.backgroundColor;
  }), "Save as result must have a visible outline before hover");
  await action("收为成果").click();
  await action("确认收为成果").waitFor();
  await action("取消").click();
  await action("整篇意见").click();
  const actions = pane.locator(".revision-row-actions");
  assert.deepEqual(await actions.locator("button").allTextContents(), ["取消", "保存标注"]);
  for (const control of [send, action("收为成果")]) {
    assert.equal(await control.textContent(), control === send ? "提交并开放修订" : "收为成果");
    assert.equal(await control.locator("svg").count(), 0);
  }
  const save = action("保存标注");
  assert(await save.isDisabled());
  assert.equal(await action("取消").getAttribute("class"), "button");
  assert.equal(await save.getAttribute("class"), "button button-primary");
  assert.equal(await save.locator("svg").count(), 0);
  for (const width of [1100, 720, 1440]) {
    await page.setViewportSize({ width, height: 800 });
    for (const control of [save, send]) {
      const gap = await control.evaluate(button => {
        const parent = button.parentElement;
        return parent.getBoundingClientRect().right - parseFloat(getComputedStyle(parent).paddingRight)
          - button.getBoundingClientRect().right;
      });
      assert(Math.abs(gap) < 1, JSON.stringify({ width, gap }));
    }
  }
  await action("取消").click();
  await pane.locator("textarea").waitFor({ state: "detached" });
  await action("整篇意见").click();
  for (const name of ["关闭标注栏", "暂停标注"]) {
    const control = action(name);
    assert.equal(await control.textContent(), "");
    assert.equal(await control.locator("svg").count(), 1);
    assert.equal(await control.getAttribute("data-review-tooltip"), name);
    assert.equal(await control.evaluate(b => getComputedStyle(b).backgroundColor), "rgba(0, 0, 0, 0)");
  }
  await pane.locator("textarea").fill("核对图表");
  assert(await save.isEnabled());
  await save.hover();
  assert.notEqual(await save.evaluate(b => getComputedStyle(b).backgroundColor), "rgba(0, 0, 0, 0)");
  await page.mouse.move(0, 0);
  await action("取消").focus();
  await page.keyboard.press("Tab");
  assert(await save.evaluate(b => b.matches(":focus-visible") && getComputedStyle(b).outlineStyle === "solid"));
  await page.keyboard.press("Enter");
  assert(await send.isEnabled());
  await action("暂停标注").click();
  assert.equal(await action("继续标注").getAttribute("aria-pressed"), "false");
  await action("关闭标注栏").click();
  await pane.waitFor({ state: "detached" });
  await page.waitForFunction(() => window.controls.toolbar.pinned.includes("revision-annotations"));
  await overlay.evaluate(p => window.__NUTBOOK_UPDATE_OVERLAY_STATE__(p), await page.evaluate(() => window.controls));
  await overlay.locator("#pinnedActions button").click();
  await relay("revision-annotations");
  await pane.getByText("核对图表").waitFor();
  await page.evaluate(() => localStorage.setItem("nutbook.defaultAgent","codex"));
  await send.click();
  const main = action("交给 Codex");
  const arrow = action("选择其他 Agent");
  assert.equal(await main.textContent(),"交给 Codex");
  await arrow.click();
  await page.locator('.nuts-agent-picker[role="menu"]').waitFor();
  await page.keyboard.press("Escape");
  assert(await arrow.evaluate(el => document.activeElement === el));
  // Hovering the toggle must not lift one half of the split button.
  await arrow.evaluate(el => Promise.allSettled(el.getAnimations().map(a => a.finished)));
  const bounds = await main.boundingBox();
  const arrowBounds = await arrow.boundingBox();
  assert.equal(bounds.y, arrowBounds.y);
  assert(Math.abs(bounds.x + bounds.width - arrowBounds.x) < 1);
  await main.click();
  await page.waitForFunction(() => window.assigned);
  assert.deepEqual(await page.evaluate(() => window.assigned), {issueId:"sample",provider:"codex",language:"zh-CN"});
  await page.locator("[data-home-tab]").click();
  await pane.waitFor({ state: "detached" });
  // Another version arrived while this review was in the background.
  await page.evaluate(() => { window.latestVersion = 2; });
  await page.locator('[data-tab-id="-1"]').click();
  await pane.getByText("核对图表").waitFor();
  assert(await action("整篇意见").isDisabled(), "An earlier draft should reopen read-only");
  assert.equal(await send.count(), 0);
  await page.getByText("当前版本仅供查看", { exact: true }).waitFor();
  await action("打开新版").waitFor();
  assert.deepEqual(errors, []);
  console.log("NUTS HTML review sidebar and right-aligned text actions passed with mocked IPC");
} finally {
  await browser.close();
}
