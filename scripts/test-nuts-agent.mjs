import assert from "node:assert/strict";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { chromium } from "playwright";

const browser = await chromium.launch();
try {
  const page = await browser.newPage({ viewport: { width: 1100, height: 800 } });
  page.setDefaultTimeout(10000);
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));
  await page.addInitScript(() => {
    window.agentCalls = []; window.connected = false; window.agentAvailable = true;
    window.localStorage.setItem("nutbook.agentIntegrationGuideShown", "1");
    window.testIssue = { id: "agent-test", title: "虚构课堂验收", status: "open", source_name: "sample.md", board_id: "default", result_version: null, latest_version: null };
    window.__TAURI__ = { event: { listen: async (name, listener) => { if (name === "nuts-agent-progress") window.agentListener = listener; return () => {}; } } };
    window.__TAURI_INTERNALS__ = { transformCallback: () => 1, invoke: async (cmd, args) => {
      switch (cmd) {
        case "external_default_app_guide_status": return { done: true };
        case "nuts_scene_catalog": return { scenes: [{ id: "quick", tasks: [] }] };
        case "nuts_board_config": return { scene: "quick", rules: { name: "随手记" } };
        case "nuts_boards": return [{ id: "default", name: "随手记" }];
        case "nuts_list": return [window.testIssue];
        case "nuts_issue_context": return { task: { goal: "整理虚构课堂资料" }, rules: { name: "随手记", text: "", version: 1 }, materials: [] };
        case "get_nbskill_agent_status": return ["openclaw", "hermes", "claude-code", "codex", "workbuddy"].map(agentId => ({agentId,displayName:agentId === "workbuddy" ? "WorkBuddy" : agentId,agentDetected:true,packageStatus:"missing",runtimeStatus:"unverified"}));
        case "nuts_agent_disconnect": window.connected = false; return;
        case "nuts_agent_status": return { available: args?.provider === "codex" ? false : window.agentAvailable, connected: args?.provider === "codex" ? false : window.connected, active_issue: null };
        case "nuts_agent_connect": window.connected = true; return;
        case "nuts_agent_dispatch": {
          window.agentCalls.push(args);
          window.agentListener({ payload: { issue_id: args.issueId, event: { type: "stage", stage: "working" } } });
          return new Promise((done, fail) => { window.finishAgent = () => { window.testIssue.status = "review"; window.testIssue.latest_version = 1; done(1); }; window.failAgent = fail; });
        }
        case "nuts_agent_cancel": window.failAgent(new Error("Task cancelled")); return;
        case "nuts_drafts": return window.testIssue.status === "review" ? [{ version: 1, markdown: "# 虚构课堂建议\n\n验收稿。" }] : [];
        case "list_items": return { items: [], total: 0 };
        default: return [];
      }
    } };
  });
  await page.goto(pathToFileURL(resolve("dist/index.html")).href);
  await page.locator("#settingsButton").click();
  await page.locator('#settingsMenu [data-open-settings-tab="agents"]').click();
  await page.locator('[data-nbskill-agent-id="workbuddy"]').click();
  const connect = page.locator("#nutsAgentConnect");
  await connect.waitFor();
  await connect.click();
  await page.locator("#nutsAgentConnectionStatus").filter({ hasText: /^已连接$/ }).waitFor();
  await page.mouse.move(0, 0);
  assert.equal(await connect.locator("svg").count(), 1);
  assert.equal(await connect.getAttribute("data-tooltip"), "断开 WorkBuddy");
  assert.equal(await connect.evaluate(node => getComputedStyle(node).backgroundColor), "rgba(0, 0, 0, 0)");
  await page.locator("#closeSettingsButton").click();
  await page.keyboard.press("Control+n");
  await page.locator("#nutsBoardInput").waitFor({ state: "visible" });
  await page.locator("#nutsBoardCancel").click();
  await page.locator("#nutsManageIssues").click();
  await page.locator('[data-nuts-issue="agent-test"]').click();
  const send = page.getByRole("button", { name: "派发任务", exact: true });
  await send.waitFor();
  assert.equal(await send.locator("svg").count(), 1);
  assert.equal(await send.getAttribute("data-tooltip"), "派发任务");
  const toolbar = page.locator('#nutsIssues [data-issue-id="agent-test"] .nuts-issue-toolbar');
  const originalHeight = await toolbar.evaluate(node => node.getBoundingClientRect().height);
  await send.click();
  await page.getByRole("menuitem", { name: "交给 WorkBuddy", exact: true }).click();
  const cancel = page.getByRole("button", { name: "取消 WorkBuddy 任务", exact: true });
  await cancel.waitFor();
  assert.equal(await page.locator('.nuts-issue-action:visible').count(), 0);
  await page.getByText("WorkBuddy 正在处理…", { exact: true }).waitFor();
  assert.equal(await page.evaluate(() => window.agentCalls.length), 1);
  await cancel.click();
  await send.waitFor();
  await page.getByText("已取消，可重新派发。", { exact: true }).waitFor();
  assert.equal(await toolbar.evaluate(node => node.getBoundingClientRect().height), originalHeight);
  assert.equal(await page.locator('#nutsIssueMessage').evaluate(node => node.parentElement.classList.contains('nuts-issue-toolbar')), true);
  await send.click();
  await page.getByRole("menuitem", { name: "交给 WorkBuddy", exact: true }).click();
  await cancel.waitFor();
  await page.evaluate(() => window.failAgent(new Error("ENOENT: no such directory /a/very/long/path".repeat(30))));
  await page.getByText("本轮文件路径不可用，请重新派发。", { exact: true }).waitFor();
  assert.equal(await toolbar.evaluate(node => node.getBoundingClientRect().height), originalHeight);
  await send.click();
  await page.getByRole("menuitem", { name: "交给 WorkBuddy", exact: true }).click();
  await cancel.waitFor();
  await page.evaluate(() => window.finishAgent());
  await page.getByText("WorkBuddy 已交回第 1 版，请审阅。", { exact: true }).waitFor();
  assert.equal(await send.count(), 0);
  assert.equal(await page.locator("#nutsIssues .nuts-draft").count(), 1);
  assert.equal(await page.evaluate(() => window.agentCalls.length), 3);
  await page.locator("#settingsButton").click();
  await page.locator('#settingsMenu [data-open-settings-tab="agents"]').click();
  await page.evaluate(async () => { window.agentAvailable = false; await window.nutbookNutsAgent.refresh(); });
  assert.equal(await connect.isDisabled(), true);
  assert.equal(await connect.evaluate(node => getComputedStyle(node).backgroundColor), "rgba(0, 0, 0, 0)");
  assert.deepEqual(errors, []);
  console.log("WorkBuddy UI passed: settings connection, SVG/tooltip, issue dispatch, progress, cancel/retry and returned draft (mock native storage)");
} finally { await browser.close(); }
