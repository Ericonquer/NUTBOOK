import assert from "node:assert/strict";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { chromium } from "playwright";

// Real page and UI handlers with substituted native storage. Core tests cover
// transactions, retry identity, board isolation, and issue claim eligibility.
const browser = await chromium.launch();
try {
  const page = await browser.newPage({ viewport: { width: 1100, height: 800 } });
  await page.addInitScript(() => {
    window.candidateRows = [1, 2, 3].map(index => ({ id: `c${index}`, batch_id: "weekly", state: "pending", card_id: null, issue_id: null,
      item: { key: `k${index}`, title: `课堂选题${index}`, markdown: `中文候选摘要${index}`, reason: "整理课堂观察" } }));
    window.cards = [];
    window.issues = [];
    window.candidateCalls = [];
    window.__TAURI_INTERNALS__ = { transformCallback: () => 1, invoke: async (cmd, args) => {
      switch (cmd) {
        case "external_default_app_guide_status": return { done: true };
        case "nuts_scene_catalog": return { scenes: [{ id: "quick", tasks: [] }] };
        case "nuts_board_config": return { scene: "quick", rules: { name: "随手记" } };
        case "nuts_list": return window.issues;
        case "nuts_issue_context": return { task: { goal: "整理成教学提纲" }, rules: { name: "随手记", version: 1, text: "" }, materials: [] };
        case "nuts_candidate_create_issue": {
          if (window.failIssueCreate) throw new Error("测试创建失败");
          const entry = window.candidateRows.find(entry => entry.id === args.id);
          if (!entry.card_id) {
            entry.card_id = `card-${entry.id}`;
            window.cards.push({ id: entry.card_id, kind: "note", title: entry.item.title, excerpt: entry.item.markdown, x: 30, y: 52 });
          }
          entry.issue_id = "issue1";
          entry.state = "issue";
          window.cards.find(card => card.id === entry.card_id).issue_id = "issue1";
          window.issues = [{ id: "issue1", title: args.title, source_name: entry.item.title, status: "draft", board_id: "default", result_version: null, latest_version: null }];
          return "issue1";
        }
        case "nuts_boards": return [{ id: "default", name: "随手记" }];
        case "nuts_board_cards": return window.cards;
        case "nuts_candidate_batches": return [{ id: "delivery1", title: "本周教学提案", summary: "本次整理三个选题供筛选", items: window.candidateRows }];
        case "nuts_candidate_batch_decide": {
          window.candidateCalls.push(args);
          if (window.pauseCandidateAction) await new Promise(resolve => { window.finishCandidateAction = resolve; });
          if (window.failCandidateAction) throw new Error("测试保存失败");
          for (const id of args.candidateIds) {
            const entry = window.candidateRows.find(entry => entry.id === id);
            entry.state = args.action === "place" ? "placed" : args.action;
            if (args.action === "place") {
              entry.card_id = `card-${id}`;
              window.cards.push({ id: entry.card_id, kind: "note", title: entry.item.title, excerpt: entry.item.markdown, x: 30, y: 52 });
            }
          }
          return;
        }
        case "nuts_candidate_restore": {
          const entry = window.candidateRows.find(entry => entry.id === args.id);
          if (entry.state === "removed" && entry.card_id === args.removedCardId) {
            entry.card_id = `restored-${entry.id}`;
            entry.state = "placed";
            window.cards.push({ id: entry.card_id, kind: "note", title: entry.item.title, excerpt: entry.item.markdown, x: 30, y: 52 });
          }
          return;
        }
        case "list_items": return { items: [], total: 0 };
        default: return [];
      }
    } };
  });
  await page.goto(pathToFileURL(resolve("dist/index.html")).href);
  await page.keyboard.press("Control+n");
  await page.locator("#nutsBoardInput").waitFor({ state: "visible" });
  await page.locator("#nutsBoardCancel").click();
  assert.equal(await page.locator("#nutsCandidatesOpen").count(), 0);
  const inbox = page.locator(".nuts-drawer-toggle").first();
  await inbox.click();
  const delivery = page.locator(".nuts-drawer-item").filter({ hasText: "本周教学提案" });
  await delivery.getByText("Agent 投递 · 3 个选题", { exact: true }).waitFor();
  assert.equal(await page.locator(".nuts-drawer-item").count(), 1);
  await delivery.click();
  const reader = page.locator("#nutsCandidatePage");
  await reader.getByText("中文候选摘要1", { exact: true }).waitFor();
  await page.locator('.tab-chip.active').filter({ hasText: "本周教学提案" }).waitFor();
  assert.equal(await reader.locator(".nuts-candidate-topic").count(), 3);
  assert.equal(await reader.getByText("待筛选", { exact: true }).count(), 0);
  assert.equal(await reader.getByRole("checkbox").count(), 0);
  assert.equal(await reader.locator(".nuts-candidate-heading h2 .nuts-material-icon svg").count(), 3);
  const topic = index => reader.locator(`[data-candidate-id="c${index}"]`);
  const place = topic(1).getByRole("button", { name: "放上白板", exact: true });
  assert.equal(await place.locator("svg").count(), 1);
  assert.equal(await place.getAttribute("data-tooltip"), "放上白板");
  const style = await place.evaluate(node => {
    const css = getComputedStyle(node);
    return { background: css.backgroundColor, border: css.borderTopWidth, width: css.width };
  });
  assert.deepEqual(style, { background: "rgba(0, 0, 0, 0)", border: "0px", width: "32px" });
  await place.hover();
  assert.equal(await place.evaluate(node => getComputedStyle(node, "::after").visibility), "visible");
  assert.notEqual(await place.evaluate(node => getComputedStyle(node).backgroundColor), "rgba(0, 0, 0, 0)");
  await page.mouse.move(0, 0);
  await reader.getByRole("button", { name: "返回收件箱", exact: true }).focus();
  await page.keyboard.press("Tab");
  assert.equal(await place.evaluate(node => getComputedStyle(node, "::after").visibility), "visible");
  await page.evaluate(() => { window.pauseCandidateAction = true; });
  await place.click();
  await page.waitForFunction(() => typeof window.finishCandidateAction === "function");
  assert.equal(await place.isDisabled(), true);
  assert.equal(await place.evaluate(node => getComputedStyle(node).backgroundColor), "rgba(0, 0, 0, 0)");
  await page.evaluate(() => { window.pauseCandidateAction = false; window.finishCandidateAction(); });
  await topic(1).getByRole("button", { name: "在白板查看", exact: true }).waitFor();
  const locateFirst = topic(1).getByRole("button", { name: "在白板查看", exact: true });
  assert.equal(await locateFirst.getAttribute("data-tooltip"), "在白板查看");
  assert.equal(await locateFirst.evaluate(node => node === document.activeElement), true);
  await topic(2).getByRole("button", { name: "放上白板", exact: true }).click();
  await topic(2).getByRole("button", { name: "在白板查看", exact: true }).waitFor();
  await topic(3).getByRole("button", { name: "放上白板", exact: true }).click();
  await topic(3).getByRole("button", { name: "在白板查看", exact: true }).waitFor();
  assert.equal(await topic(2).getByRole("button", { name: "放上白板", exact: true }).count(), 0);
  await page.evaluate(() => {
    const entry = window.candidateRows.find(entry => entry.id === "c2");
    window.cards = window.cards.filter(card => card.id !== entry.card_id);
    entry.state = "removed";
  });
  await topic(2).getByRole("button", { name: "重新上板", exact: true }).waitFor();
  assert.equal(await reader.getByRole("button", { name: "暂存", exact: true }).count(), 0);
  await topic(2).getByRole("button", { name: "重新上板", exact: true }).click();
  await topic(2).getByRole("button", { name: "在白板查看", exact: true }).click();
  await page.locator('.nuts-card[data-card-id="restored-c2"]').waitFor();
  assert.equal(await page.locator(".nuts-card").count(), 3);
  await inbox.click();
  assert.equal(await delivery.count(), 1);
  assert.equal(await page.locator(".nuts-drawer-item").count(), 1);
  await delivery.click();
  await topic(1).getByRole("button", { name: "在白板查看", exact: true }).waitFor();
  assert.deepEqual(await page.evaluate(() => window.candidateCalls.map(c => [c.action, c.candidateIds])), [["place", ["c1"]], ["place", ["c2"]], ["place", ["c3"]]]);
  for (const button of await reader.getByRole("button").all()) {
    assert.equal(await button.locator("svg").count(), 1);
    assert.equal(await button.getAttribute("aria-label"), await button.getAttribute("data-tooltip"));
  }
  assert.equal(await reader.locator(".nuts-candidate-topic h2").first().evaluate(node => getComputedStyle(node).fontSize), "16px");
  assert.equal(await reader.locator(".nuts-candidate-body").first().evaluate(node => getComputedStyle(node).fontSize), "14px");
  assert.equal(await reader.locator(".nuts-candidate-topic small").count(), 0);
  assert.equal(await reader.getByText("整理课堂观察", { exact: true }).count(), 0);
  assert.equal(await reader.getByText("已暂存", { exact: true }).count(), 0);
  assert.equal(await reader.getByText("已上板", { exact: true }).count(), 0);
  await page.screenshot({ path: "/tmp/nuts-candidate-ui-wide.png" });
  await page.setViewportSize({ width: 620, height: 650 });
  const fits = await reader.evaluate(n => n.getBoundingClientRect().width <= innerWidth);
  assert.equal(fits, true);
  await page.screenshot({ path: "/tmp/nuts-candidate-ui-narrow.png" });
  await page.emulateMedia({ colorScheme: "dark" });
  await page.screenshot({ path: "/tmp/nuts-candidate-ui-dark.png" });
  // Direct creation starts in the delivery tab before any card is on the board.
  await page.reload();
  await page.keyboard.press("Control+n");
  await page.locator("#nutsBoardInput").waitFor({ state: "visible" });
  await page.locator("#nutsBoardCancel").click();
  await inbox.click();
  await delivery.click();
  const create = topic(1).getByRole("button", { name: "创建议题", exact: true });
  await create.click();
  const composer = page.locator("#nutsFormPanel");
  await composer.waitFor({ state: "visible" });
  assert.equal(await page.locator("#nutsBoardInput").inputValue(), "课堂选题1");
  assert.equal(await page.locator("#nutsBoardInput").evaluate(node => node === document.activeElement), true);
  await page.keyboard.press("Escape");
  await composer.waitFor({ state: "hidden" });
  assert.equal(await page.evaluate(() => window.cards.length), 0);
  assert.equal(await create.evaluate(node => node === document.activeElement), true);
  await create.click();
  await page.locator("#nutsIssueRuleHint").getByText("使用「随手记」的白板规则", { exact: true }).waitFor();
  await page.locator("#nutsBoardInput").fill("我的教学提纲");
  await page.locator("#nutsIssueGoal").fill("整理成教学提纲");
  await page.evaluate(() => { window.failIssueCreate = true; });
  await page.locator("#nutsBoardSubmit").click();
  await page.locator("#nutsCaptureError").filter({ hasText: "测试创建失败" }).waitFor();
  assert.equal(await page.locator("#nutsBoardInput").inputValue(), "我的教学提纲");
  assert.equal(await page.evaluate(() => window.cards.length), 0);
  await page.evaluate(() => { window.failIssueCreate = false; });
  await page.locator("#nutsBoardSubmit").click();
  await page.locator('.tab-chip.active').filter({ hasText: "我的教学提纲" }).waitFor();
  await page.locator("#nutsIssues h1").getByText("我的教学提纲", { exact: true }).waitFor();
  assert.equal(await page.evaluate(() => window.issues[0].status), "draft");
  assert.equal(await page.evaluate(() => window.cards.length), 1);
  await page.locator('.tab-chip').filter({ hasText: "本周教学提案" }).click();
  await topic(1).getByRole("button", { name: "打开议题", exact: true }).waitFor();
  assert.equal(await topic(1).getByRole("button", { name: "创建议题", exact: true }).count(), 0);
  console.log("Batch receipt UI passed: per-topic SVG actions, no pending label, tooltip hover/focus, transparent default/disabled, place, remove, restore, direct issue creation/cancel/failure and layout");
} finally {
  await browser.close();
}
