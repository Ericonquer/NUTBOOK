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
        case "nuts_candidate_request_revision": {
          if (window.failFeedbackSave) throw new Error("测试反馈保存失败");
          const entry = window.candidateRows.find(entry => entry.id === args.id);
          entry.original ||= { ...entry.item };
          entry.revisions ||= [];
          entry.revisions.push({ version: entry.revisions.length + 2, feedback: args.feedback, state: "queued" });
          return;
        }
        case "nuts_candidate_withdraw_revision": {
          const entry = window.candidateRows.find(entry => entry.id === args.id);
          entry.revisions.find(round => round.version === args.version).state = "withdrawn";
          return;
        }
        case "nuts_candidate_create_issue": {
          if (window.failIssueCreate) throw new Error("测试创建失败");
          const entry = window.candidateRows.find(entry => entry.id === args.id);
          if (args.expectedVersion !== (entry.version ?? 1)) throw new Error("stale candidate");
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
        case "nuts_decide_board_suggestion": {
          if (args.id !== window.suggestion.id || !args.accept) throw Error("unexpected decision");
          window.suggestion = null;
          for (const card of window.cards) card.issue_id = "adopted";
          window.cards[0].issue_title = "白板建议";
          window.issues.push({ id:"adopted", title:"白板建议", status:"draft", board_id:"default" });
          return "adopted";
        }
        case "nuts_candidate_batches": return [...(window.suggestion ? [window.suggestion] : []), { id: "delivery1", title: "本周教学提案", summary: "本次整理三个选题供筛选", items: window.candidateRows }];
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
  const clickInbox = async () => {
    if (!await inbox.isVisible()) {
      const view = await page.locator("#nutsBoardViewport").boundingBox();
      await page.mouse.move(view.x + 24, view.y + view.height - 4);
    }
    await inbox.click();
  };
  await clickInbox();
  const delivery = page.locator(".nuts-drawer-item").filter({ hasText: "本周教学提案" });
  await delivery.getByText("Agent 投递 · 3 个选题", { exact: true }).waitFor();
  assert.equal(await page.locator(".nuts-drawer-item").count(), 1);
  assert.equal(await delivery.evaluate(node => getComputedStyle(node).borderTopStyle), "dashed");
  await delivery.click();
  const reader = page.locator("#nutsCandidatePage");
  await reader.getByText("中文候选摘要1", { exact: true }).waitFor();
  await page.locator('.tab-chip.active').filter({ hasText: "本周教学提案" }).waitFor();
  assert.equal(await reader.locator(".nuts-candidate-topic").count(), 3);
  assert.equal(await reader.getByText("待筛选", { exact: true }).count(), 0);
  assert.equal(await reader.getByRole("checkbox").count(), 0);
  assert.equal(await reader.locator(".nuts-candidate-heading h2 .nuts-material-icon svg").count(), 3);
  assert.equal(await reader.getByRole("button", {name:"确认建立议题"}).count(), 3);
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
  await clickInbox();
  assert.equal(await delivery.count(), 1);
  assert.equal(await page.locator(".nuts-drawer-item").count(), 1);
  await delivery.click();
  await topic(1).getByRole("button", { name: "在白板查看", exact: true }).waitFor();
  assert.deepEqual(await page.evaluate(() => window.candidateCalls.map(c => [c.action, c.candidateIds])), [["place", ["c1"]], ["place", ["c2"]], ["place", ["c3"]]]);
  for (const button of await reader.locator("button:has(svg)").all()) {
    assert.equal(await button.locator("svg").count(), 1);
    assert.equal(await button.getAttribute("aria-label"), await button.getAttribute("data-tooltip"));
  }
  assert.equal(await reader.locator(".nuts-candidate-topic h2").first().evaluate(node => getComputedStyle(node).fontSize), "16px");
  assert.equal(await reader.locator(".nuts-candidate-body").first().evaluate(node => getComputedStyle(node).fontSize), "14px");
  assert.equal(await reader.locator(".nuts-candidate-topic small").count(), 0);
  assert.equal(await reader.locator(".nuts-material-list .nuts-issue-note").count(), 3);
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
  await clickInbox();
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
  const request = topic(2).getByRole("button", { name: "退回补充" });
  const feedbackDialog = page.getByRole("dialog", { name: "退回补充" });
  await request.focus();
  await page.keyboard.press("Enter");
  const feedback = feedbackDialog.getByRole("textbox", { name: "需要补充什么？" });
  assert.equal(await feedback.evaluate(node => node === document.activeElement), true);
  await feedback.fill("取消这次编辑");
  await page.keyboard.press("Escape");
  await feedbackDialog.waitFor({ state: "hidden" });
  await page.waitForFunction(() => document.activeElement?.dataset.candidateAction === "request");
  assert.equal(await topic(2).locator(".nuts-candidate-review").count(), 0);

  await request.click();
  await feedback.fill("补充来源，收窄结论");
  await page.evaluate(() => { window.failFeedbackSave = true; });
  await feedbackDialog.getByRole("button", { name: "发送反馈" }).click();
  await feedbackDialog.getByRole("status").getByText("测试反馈保存失败").waitFor();
  assert.equal(await feedback.inputValue(), "补充来源，收窄结论");
  await page.evaluate(() => { window.failFeedbackSave = false; });
  await feedbackDialog.getByRole("button", { name: "发送反馈" }).click();
  await topic(2).getByText("待补充 · Agent 可领取").waitFor();
  assert.equal(await topic(2).getByRole("button", { name: "创建议题" }).count(), 0);
  assert.equal(await topic(1).getByRole("button", { name: "打开议题" }).count(), 1);
  await topic(2).getByRole("button", { name: "撤回补充请求" }).click();
  await request.waitFor();
  await request.click();
  await feedback.fill("再核对来源");
  await feedbackDialog.getByRole("button", { name: "发送反馈" }).click();
  await topic(2).getByText("待补充 · Agent 可领取").waitFor();

  await page.evaluate(() => {
    const entry = window.candidateRows[1];
    const round = entry.revisions.at(-1);
    entry.version = round.version;
    entry.item = { ...entry.item, title: "新版课堂选题", markdown: "补充后的观察范围" };
    round.state = "submitted";
    round.item = entry.item;
  });
  await topic(2).getByRole("heading", {name:"新版课堂选题"}).waitFor();
  const currentDraft = topic(2).locator(".nuts-candidate-current-draft");
  const currentFeedback = topic(2).locator(".nuts-candidate-review > .nuts-candidate-feedback-note");
  const original = topic(2).locator('[data-review-section="original"]');
  const earlier = topic(2).locator('[data-review-section="history"]');
  await currentDraft.getByRole("heading", { name: "当前版本 · 第 3 版" }).waitFor();
  await currentFeedback.getByText("再核对来源", { exact: true }).waitFor();
  assert.equal(await original.getByText("中文候选摘要2", { exact: true }).isVisible(), false);
  await page.setViewportSize({ width: 1100, height: 800 });
  const originalToggle = original.locator("summary");
  await originalToggle.focus();
  await page.keyboard.press("Enter");
  await original.getByText("中文候选摘要2", { exact: true }).waitFor();
  assert.equal(await earlier.getByText("补充来源，收窄结论").isVisible(), false);
  await earlier.locator("summary").click();
  await earlier.getByText("已撤回", { exact: true }).waitFor();
  assert.equal(await topic(2).getByText("再核对来源", { exact: true }).count(), 1);
  for (const width of [1100, 620]) {
    await page.setViewportSize({ width, height: 800 });
    const draftBox = await currentDraft.locator(".nuts-candidate-body").boundingBox();
    const originalBox = await original.locator(".nuts-candidate-body").boundingBox();
    const feedbackBox = await currentFeedback.boundingBox();
    assert.equal(draftBox.x, originalBox.x);
    assert.equal(draftBox.width, originalBox.width);
    assert.ok(feedbackBox.y + feedbackBox.height < draftBox.y);
  }
  assert.notEqual(await currentFeedback.evaluate(node => getComputedStyle(node).backgroundColor),
    await currentDraft.evaluate(node => getComputedStyle(node).backgroundColor));
  await topic(2).getByRole("button", { name: "创建议题" }).click();
  assert.equal(await page.locator("#nutsBoardInput").inputValue(), "新版课堂选题");
  await page.keyboard.press("Escape");
  await composer.waitFor({ state: "hidden" });
  await reader.getByRole("button", { name: "返回收件箱" }).click();
  await delivery.click();
  await topic(2).getByText("补充后的观察范围").waitFor();
  await topic(1).getByRole("button", { name: "打开议题" }).waitFor();
  await topic(3).getByRole("button", {name:"确认建立议题"}).click();
  await page.locator('.nuts-card[data-card-id="card-c3"]').waitFor();
  assert.equal(await page.evaluate(() => window.candidateRows[2].state), "issue");
  await page.reload();
  await page.evaluate(() => {
    window.cards = [{id:"source-note",kind:"note",title:"会议记录",excerpt:"会议记录",x:80,y:100}];
    window.cards[0].excerpt = "会议记录\n\n整理这周的行动项";
    window.cards.push({id:"source-file",kind:"markdown",title:"项目计划.md",excerpt:"计划",x:340,y:100});
    window.suggestion = { id:"board-proposal", title:"白板建议", rationale:"会议记录列出了行动项，项目计划明确了交付日期。", summary:"哪些行动项影响交付？确定负责人和截止日期。",
      items:[], materials:window.cards.map(({id, kind, title}) => ({id,kind,title}))};
  });
  await page.locator("#nutsEntry").click();
  await clickInbox();
  const suggestion = page.locator(".nuts-drawer-item").filter({hasText:"白板建议"});
  await suggestion.waitFor();
  assert.equal(await suggestion.evaluate(node => getComputedStyle(node).borderTopStyle), "dashed");
  assert.equal(await suggestion.evaluate(node => getComputedStyle(node).getPropertyValue("border-shape") || "none"), "none");
  await suggestion.click();
  await reader.getByRole("heading", {name:"为什么放在一起"}).waitFor();
  await reader.getByText("会议记录列出了行动项，项目计划明确了交付日期。").waitFor();
  await reader.getByRole("heading", {name:"准备讨论什么"}).waitFor();
  await reader.getByText("哪些行动项影响交付？确定负责人和截止日期。").waitFor();
  const materialList = reader.locator(".nuts-material-list");
  await materialList.locator(".nuts-issue-note").filter({hasText:"整理这周的行动项"}).waitFor();
  await materialList.locator(".nuts-issue-file").filter({hasText:"项目计划.md"}).waitFor();
  assert.equal(await materialList.locator("[data-nuts-material-action=remove], [data-nuts-material-action=edit-note]").count(), 0);
  assert.equal(await materialList.locator(".nuts-issue-note-body").evaluate(node => getComputedStyle(node).display), "block");
  assert.equal(await materialList.locator(".nuts-issue-file").evaluate(node => getComputedStyle(node).borderTopWidth), "0px");
  const shapes = await reader.locator(".nuts-suggestion-actions button").evaluateAll(nodes =>
    nodes.map(node => [node.offsetHeight, getComputedStyle(node).borderRadius]));
  assert.equal(shapes.length, 2);
  assert.deepEqual(shapes[0], shapes[1]);
  assert.ok(parseFloat(shapes[0][1]) >= shapes[0][0] / 2);
  await materialList.locator(".nuts-issue-note-open").dblclick();
  await reader.getByRole("button", {name:"返回议题建议"}).click();
  await materialList.waitFor();
  assert.equal(await page.evaluate(() => window.issues.length), 0);
  await reader.getByRole("button", { name:"确认建立议题" }).click();
  await page.locator('.nuts-card[data-card-id="source-note"]').waitFor();
  assert.equal(await page.evaluate(() => window.cards[0].issue_id), "adopted");
  assert.equal(await page.evaluate(() => window.cards.length), 2);
  await clickInbox();
  assert.equal(await suggestion.count(), 0);
  console.log("Batch receipt UI passed: per-topic SVG actions, no pending label, tooltip hover/focus, transparent default/disabled, place, remove, restore, direct issue creation/cancel/failure, feedback send/cancel/retry/withdraw, revised candidate and layout");
} finally {
  await browser.close();
}
