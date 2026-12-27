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
    Object.defineProperty(navigator, "platform", { value: "MacIntel" });
    localStorage.setItem("nutbook.agentIntegrationGuideShown", "1");
    window.testIssue = { id: "scheduled-fixture", title: "虚构调度样本", status: "open", source_name: "sample.md", board_id: "default" };
    window.testSchedule = { enabled: false, open_count: 1, provider: null, error: null, running_issue: null };
    window.scheduleCalls = [];
    window.__TAURI__ = { event: { listen: async (name, callback) => {
      if (name === "nuts-local-schedule") window.scheduleEvent = callback;
      return () => {};
    } } };
    window.__TAURI_INTERNALS__ = { transformCallback: () => 1, invoke: async (command, args) => {
      switch (command) {
        case "external_default_app_guide_status": return { done: true };
        case "nuts_scene_catalog": return { scenes: [{ id: "quick", tasks: [] }] };
        case "nuts_board_config": return { scene: "quick", rules: { name: "随手记" } };
        case "nuts_boards": return [{ id: "default", name: "随手记" }];
        case "nuts_list": return [structuredClone(window.testIssue)];
        case "nuts_issue_context": return { task: { goal: "虚构测试" }, rules: { name: "随手记", text: "", version: 1 }, materials: [] };
        case "nuts_agent_status": return { available: true, connected: true };
        case "nuts_local_schedule_status": return { ...window.testSchedule };
        case "nuts_set_local_schedule":
          window.scheduleCalls.push({boardId: args.boardId, provider: args.provider, expectedCount: args.expectedCount});
          Object.assign(window.testSchedule, { provider: args.provider, enabled: Boolean(args.provider), error: null });
          return;
        case "nuts_agent_cancel":
          window.testIssue.status = "open";
          Object.assign(window.testSchedule, { error: "cancelled", running_issue: null });
          window.scheduleEvent({ payload: { type: "finished", board_id: "default", issue_id: args.issueId, provider: "codex", error: "cancelled" } });
          return;
        case "list_items": return { items: [], total: 0 };
        default: return [];
      }
    } };
  });

  await page.goto(pathToFileURL(resolve("dist/index.html")).href);
  await page.keyboard.press("Control+n");
  await page.locator("#nutsBoardInput").waitFor();
  await page.locator("#nutsBoardCancel").click();
  await page.locator("#nutsOrganize").click();
  const toggle = page.locator('#nutsOrganizePanel [data-act="dispatch"]');
  await page.locator('#nutsOrganizePanel [data-expand="dispatch"]').click();
  await page.locator("#nutsDispatchProvider .nuts-picker-trigger").click();
  await page.getByRole("option", { name: "WorkBuddy" }).click();
  assert.equal(await page.locator("#nutsDispatchProviderValue").textContent(), "WorkBuddy");
  assert.equal(await page.evaluate(() => window.scheduleCalls.length), 0);
  const picker = page.locator("#nutsDispatchProvider .nuts-picker-trigger");
  const expand = page.locator('[data-expand="dispatch"]');
  await expand.click();
  await toggle.click();
  await page.locator('#nutsOrganizePanel [data-act=dispatch][aria-checked=true]').waitFor();
  assert.equal(await picker.isVisible(), false);
  assert.equal(await page.locator("[data-dispatch-confirm]").count(), 0);
  assert.equal(await page.locator("dialog[open]").count(), 1);
  await expand.click();
  await picker.click();
  await page.getByRole("option", { name: "Codex" }).click();
  await page.waitForFunction(() => window.scheduleCalls.length === 2);
  assert.equal(await page.locator("#nutsDispatchProviderValue").textContent(), "Codex");
  await toggle.click();
  await page.locator('#nutsOrganizePanel [data-act=dispatch][aria-checked=false]').waitFor();
  assert.deepEqual(await page.evaluate(() => window.scheduleCalls.splice(0)), [
    {boardId:"default",provider:"workbuddy",expectedCount:1},
    {boardId:"default",provider:"codex",expectedCount:1},
    {boardId:"default",provider:null,expectedCount:null},
  ]);
  await toggle.click();
  await page.locator('#nutsOrganizePanel [data-act=dispatch][aria-checked=true]').waitFor();
  assert.equal(await picker.isVisible(), true);
  assert.equal(await page.locator("#nutsDispatchProviderValue").textContent(), "Codex");
  await page.locator("#nutsOrganizePanel [data-act=close]").click();
  await page.locator("#nutsManageIssues").click();
  await page.getByRole("button", { name: "切到当前白板" }).click();
  await page.getByText("自动派发已启用 · Codex", { exact: true }).waitFor();
  await page.getByRole("button", { name: "关闭自动派发" }).click();
  await page.waitForFunction(() => window.scheduleCalls.length === 2);
  assert.deepEqual(await page.evaluate(() => window.scheduleCalls.splice(0)), [
    { boardId: "default", provider: "codex", expectedCount: 1 }, { boardId: "default", provider: null, expectedCount: null }
  ]);
  const enabled = page.getByRole("button", { name: "启用自动派发" });
  const external = page.getByRole("button", { name: "复制定时领取指令" });
  assert.equal(await external.isVisible(), true);
  await enabled.focus();
  assert.equal(await enabled.getAttribute("data-tooltip"), "启用自动派发");
  await page.keyboard.press("Enter");
  await page.getByRole("menuitem", { name: "自动派给 Codex" }).waitFor();
  await page.keyboard.press("Escape");
  assert.equal(await enabled.evaluate(node => node === document.activeElement), true);

  await enabled.click();
  await page.getByRole("menuitem", { name: "自动派给 Codex" }).click();
  await page.locator("#appConfirmMessage").filter({ hasText: /当前白板有 1 个开放议题/ }).waitFor();
  assert.equal(await page.evaluate(() => window.scheduleCalls.length), 0);
  await page.getByRole("button", { name: "启用", exact: true }).click();
  await page.getByText("自动派发已启用 · Codex", { exact: true }).waitFor();
  assert.deepEqual(await page.evaluate(() => window.scheduleCalls), [{ boardId: "default", provider: "codex", expectedCount: 1 }]);

  await page.locator('[data-nuts-issue="scheduled-fixture"]').click();
  await page.evaluate(() => {
    window.testIssue.status = "claimed";
    window.testSchedule.running_issue = window.testIssue.id;
    window.scheduleEvent({ payload: { type: "progress", board_id: "default", issue_id: window.testIssue.id, provider: "codex", event: { type: "stage", stage: "working" } } });
  });
  await page.getByRole("button", { name: "取消 Codex 任务" }).click();
  await page.getByText("已取消，自动派发已暂停。", { exact: true }).waitFor();

  await page.keyboard.press("Control+n");
  await page.locator("#nutsBoardInput").waitFor();
  await page.locator("#nutsBoardCancel").click();
  await page.locator("#nutsManageIssues").click();
  await page.getByRole("button", { name: "切到当前白板" }).click();
  await page.getByText(/自动派发已暂停。上次任务/).waitFor();
  await page.getByRole("button", { name: "恢复自动派发" }).click();
  await page.getByRole("menuitem", { name: "关闭自动派发" }).click();
  await enabled.waitFor();
  assert.deepEqual(await page.evaluate(() => window.scheduleCalls.at(-1)), { boardId: "default", provider: null, expectedCount: null });
  assert.deepEqual(errors, []);
  console.log("NUTS scheduler UI passed: backlog confirmation, keyboard focus, automatic progress and cancellation, pause, and turning off (mock native storage).");
} finally {
  await browser.close();
}
