import assert from "node:assert/strict";
import { basename, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { chromium, webkit } from "playwright";

const paths = ["classroom-observation.md", "classroom-follow-up.md", "content-candidates.md"]
  .map(file => resolve("tests/fixtures/nuts", file));
const browser = await (process.env.NUTBOOK_CAPTURE_BROWSER === "webkit" ? webkit : chromium).launch();
try {
  const page = await browser.newPage({ viewport: { width: 1150, height: 820 } });
  await page.addInitScript(files => {
    Object.defineProperty(navigator, "platform", { value: "MacIntel" });
    const key = "nuts-issue-layout-fixture";
    const saved = JSON.parse(localStorage.getItem(key) ?? "null");
    window.layoutRows = saved?.cards ?? [
      { id: "neighbor", title: "旁边的散卡", kind: "note", excerpt: "留在原位", x: 440, y: 52 },
    ];
    const issues = saved?.issues ?? [];
    window.layoutCalls = [];
    Object.defineProperty(navigator, "clipboard", { value: { writeText: async value => { window.clip = value; } } });
    const invoke = async (cmd, args) => {
      switch (cmd) {
        case "external_default_app_guide_status": return { done: true };
        case "nuts_board_number": return args.boardId === "default" ? "BOARD-7K4M9Q" : "BOARD-ABC123";
        case "nuts_watch_periods":
          if (args.task) window.adviceTime = args.minutes;
          return {advice: window.adviceTime || 1440};
        case "nuts_card_order":
          window.orderedBy = args.provider;
          // Related cards 1 and 3 share a topic with a loose card, never an issue.
          return [[1, 0, 3], [2]];
        case "nuts_board_research":
          if (args.action === "start") window.research = { generation: "r1", status: "queued", provider: args.provider, hours: args.hours, brief: args.brief };
          if (args.action === "off") window.research = null;
          return window.research || null;
        case "nuts_boards": return [{ id: "default", name: "随手记" }, {id:"other", name:"其他白板"}];
        case "nuts_scene_catalog": return { scenes: [{ id: "quick", tasks: [] }] };
        case "nuts_save_rules": window.defaultFormat = args.defaultFormat; return {};
        case "nuts_board_config": return { scene: "quick", default_format: window.defaultFormat, rules: { name: "随手记", text: "Use sources", version: 1 },
          issue_templates: { version: 1, items: [{ key: "compare-teaching", name: "比较两种教法", goal: "比较适用条件与评估方式" }] } };
        case "nuts_board_cards": return window.layoutRows;
        case "nuts_choose_materials": return files;
        case "nuts_board_file": {
          const index = files.indexOf(args.path);
          window.layoutRows.push({ id: `file-${index}`, title: args.path.split("/").at(-1),
            kind: "markdown", excerpt: "文件素材", x: args.x, y: args.y });
          return `file-${index}`;
        }
        case "show_context_menu": window.menu = args; return;
        case "nuts_board_arrange": {
          window.arranges = (window.arranges || 0) + 1;
          for (const p of args.positions) {
            const card = window.layoutRows.find(c => c.id === p.id);
            if ((card.issue_id ?? null) !== p.issueId) throw Error("membership changed");
            Object.assign(card, { x: p.x, y: p.y });
          }
          localStorage.setItem(key, JSON.stringify({ cards: window.layoutRows, issues }));
          return;
        }
        case "nuts_board_assist":
          if (args.action === "codex") window.duty = { provider: "codex", generation: "1",
            suggestion: { title: "课堂建议", goal: "归纳现有笔记", ids: ["neighbor"] } };
          if (args.action === "dismiss") window.duty.suggestion = null;
          if (args.action === "off") window.duty = null;
          return window.duty ?? null;
        case "nuts_board_issue": {
          window.layoutCalls.push(args);
          if (window.rejectLayout) throw new Error("测试保存失败");
          const issue = { id: "grouped", title: args.title, status: "draft", board_id: "default", source_name: "文件素材" };
          for (const position of args.positions) {
            Object.assign(window.layoutRows.find(card => card.id === position.id),
              { x: position.x, y: position.y, issue_id: issue.id, issue_title: issue.title });
          }
          issues.push(issue);
          localStorage.setItem(key, JSON.stringify({ cards: window.layoutRows, issues }));
          return issue.id;
        }
        case "nuts_list": return issues;
        case "nuts_issue_context": return { task: { goal: "" }, rules: { name: "随手记", version: 1, text: "" }, materials: [] };
        case "list_items": return { items: [], total: 0 };
        default: return [];
      }
    };
    window.__TAURI_INTERNALS__ = { invoke, transformCallback: () => 1 };
  }, paths);
  await page.goto(pathToFileURL(resolve("dist/index.html")).href);
  await page.keyboard.press("Control+n");
  await page.locator("#nutsBoardCancel").click();
  await page.locator("#nutsBoardRules").click();
  const defaultFormat = page.locator("#nutsDefaultFormat button").first();
  assert.match(await defaultFormat.innerText(), /Markdown/);
  await defaultFormat.hover();
  await defaultFormat.click();
  await page.getByRole("option", { name: "HTML" }).click();
  await page.locator("#nutsSaveRules").click();
  await page.locator("#nutsRulesDialog").waitFor({ state: "hidden" });
  assert.equal(await page.evaluate(() => window.defaultFormat), "html");
  await page.locator("#nutsAddMarkdown").click();
  for (const [index, name] of paths.map(path => basename(path)).entries()) {
    const card = page.locator(`.nuts-card[data-card-id="file-${index}"]`);
    await card.getByText(name, { exact: true }).waitFor();
    await card.click({ position: { x: 8, y: 12 } });
  }
  const before = await page.evaluate(() => window.layoutRows);
  const field = page.locator("#nutsBoardInput");
  const create = page.locator("#nutsMakeIssue");
  const submit = page.locator("#nutsBoardSubmit");
  await create.click();
  await field.fill("课堂观察议题");
  await page.keyboard.press("Escape");
  assert.equal(await page.evaluate(() => window.layoutCalls.length), 0);
  assert.deepEqual(await page.evaluate(() => window.layoutRows), before);

  await create.click();
  await field.fill("课堂观察议题");
  await page.getByText("使用「随手记」的白板规则").waitFor();
  await page.locator("#nutsIssueTemplate").getByRole("button").first().click();
  await page.getByRole("option", { name: "比较两种教法" }).click();
  assert.equal(await page.locator("#nutsIssueGoal").inputValue(), "比较适用条件与评估方式");
  const format = page.locator("#nutsIssueFormat button").first();
  assert.match(await format.innerText(), /HTML/);
  await format.click();
  await page.getByRole("option", { name: "Markdown" }).click();
  assert.match(await format.innerText(), /Markdown/);
  assert.equal(await page.evaluate(() => window.defaultFormat), "html");
  await format.focus();
  await page.keyboard.press("Enter");
  await page.keyboard.press("Escape");
  assert.ok(await format.evaluate(node => node === document.activeElement));
  await page.keyboard.press("Enter");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  assert.match(await format.innerText(), /HTML/);
  await page.evaluate(() => { window.rejectLayout = true; });
  await submit.click();
  await page.locator("#nutsCaptureError").getByText("测试保存失败").waitFor();
  assert.equal(await field.inputValue(), "课堂观察议题");
  assert.deepEqual(await page.evaluate(() => window.layoutRows), before);
  await page.evaluate(() => { window.rejectLayout = false; });
  await submit.click();
  await page.locator(".tab-chip.active").getByText("课堂观察议题").waitFor();
  const [first, second] = await page.evaluate(() => window.layoutCalls);
  assert.deepEqual(second, first);
  assert.equal(second.outputFormat, "html");
  assert.equal(second.template, "custom:compare-teaching");
  const [a, b, c] = second.positions;
  assert.equal(a.y, b.y);
  assert.equal(b.x - a.x, 244);
  assert.equal(c.x, a.x);
  assert.equal(c.y - a.y, 140);
  assert.ok(a.y - 40 >= before[0].y + 116);

  const icon = page.locator(".nuts-agent-actions [data-derive-issue]");
  await icon.waitFor();
  assert.equal(await icon.textContent(), "");
  assert.equal(await icon.evaluate(el => getComputedStyle(el).backgroundColor), "rgba(0, 0, 0, 0)");
  const centers = await icon.evaluate(el => [...el.parentNode.querySelectorAll("button:not([hidden]) svg")].map(svg => svg.getBoundingClientRect()).filter(r => r.height).map(r => r.y + r.height / 2));
  assert.ok(centers.length > 1 && Math.max(...centers) - Math.min(...centers) < 1);
  await icon.hover();
  assert.equal(await icon.evaluate(el => getComputedStyle(el, "::after").visibility), "visible");
  assert.equal(await icon.getAttribute("aria-label"), await icon.getAttribute("data-tooltip"));
  await page.evaluate(() => window.__NUTBOOK_UPDATE_INTERFACE_LANGUAGE__("en-US"));
  await page.getByRole("button", { name: "Create a related issue" }).waitFor();
  await page.evaluate(() => window.__NUTBOOK_UPDATE_INTERFACE_LANGUAGE__("zh-CN"));
  await page.getByRole("button", { name: "衍生议题" }).waitFor();
  await page.reload();
  await page.keyboard.press("Control+n");
  await page.locator("#nutsBoardCancel").click();
  const group = page.locator('#nutsGroupLayer [data-issue-id="grouped"]');
  await group.getByText("课堂观察议题").waitFor();
  const neighbor = page.locator('.nuts-card[data-card-id="neighbor"]');
  assert.deepEqual(await neighbor.evaluate(node => [node.offsetLeft, node.offsetTop]), [440, 52]);
  for (const position of second.positions) {
    const card = page.locator(`.nuts-card[data-card-id="${position.id}"]`);
    assert.deepEqual(await card.evaluate(node => [node.offsetLeft, node.offsetTop]), [position.x, position.y]);
  }
  await page.evaluate(() => {
    const key = "nuts-issue-layout-fixture", snapshot = JSON.parse(localStorage.getItem(key));
    snapshot.cards.find(c => c.issue_id).x += 51;
    localStorage.setItem(key, JSON.stringify(snapshot));
  });
  await page.clock.install();
  await page.reload();
  await page.locator("#nutsEntry").click();
  const title = group.locator(".nuts-group-title");
  await title.waitFor();
  async function menu(action) {
    await title.click({ button: "right" });
    assert.equal(await page.evaluate(() => window.menu.kind), "nuts-issue-group");
    await page.evaluate(action => window.__NUTBOOK_CONTEXT_ACTION__(window.menu.token, action), action);
  }
  await menu("nuts-derive-issue");
  await page.locator("#nutsDesign[open]").waitFor();
  assert.equal(await page.locator("#nutsDesignFormatValue").textContent(), "HTML");
  await page.keyboard.press("Escape");
  const snapshot = () => page.evaluate(() => window.layoutRows);
  const scattered = await snapshot();
  await menu("nuts-arrange-issue");
  const arranged = await snapshot();
  assert.deepEqual(arranged[0], scattered[0]);
  assert.notDeepEqual(arranged, scattered);
  assert.equal(new Set(arranged.slice(1).map(c => c.x)).size, 2);
  const organize = page.locator("#nutsOrganize");
  const act = action => page.locator(`#nutsOrganizePanel [data-act="${action}"]`);
  await page.locator("#toast button").click();
  assert.deepEqual(await snapshot(), scattered);
  await organize.click();
  assert.equal(await act("undo").count(), 0);
  assert.equal(await page.evaluate(() => document.activeElement.id), "nutsOrganizeTitle");
  const checkWatchLabels = async closeLabel => {
    const panel = page.locator("#nutsOrganizePanel");
    assert.equal(await panel.locator("button[data-act]:not(.nuts-tool-icon):is([data-tooltip],[title])").count(), 0);
    assert.equal(await act("close").getAttribute("aria-label"), closeLabel);
    assert.equal(await act("close").getAttribute("data-tooltip"), closeLabel);
  };
  await checkWatchLabels("关闭");
  assert.equal(await act("close").evaluate(el => getComputedStyle(el).borderTopWidth), "0px");
  const choose = async (id, name) => {
    await page.locator("#" + id + " .nuts-picker-trigger").click();
    await page.getByRole("option", { name, exact: true }).click();
  };
  const expand = key => page.locator(`#nutsOrganizePanel [data-expand="${key}"]`).click();
  const state = key => act(key).getAttribute("aria-checked");
  assert.equal(await page.locator("#nutsOrganizePanel [role=switch]").count(), 4);
  assert.equal(await page.locator("#nutsOrganizePanel .nuts-duty-row:has([role=switch]) .nuts-picker").count(), 0);
  assert.equal(await page.locator("#nutsDispatchPeriod").count(), 0);
  const watch = page.locator("#nutsOrganizePanel");
  assert.equal(await watch.locator("header [data-act=now]").count(), 0);
  assert.equal(await watch.locator("#nutsWatch-auto [data-act=now]").count(), 1);
  await page.setViewportSize({width:1100,height:700});
  const checkSize = async () => {
    await page.mouse.move(0, 0);
    const size = await watch.evaluate(el => [el.scrollHeight - el.clientHeight, el.scrollWidth - el.clientWidth]);
    assert.deepEqual(size, [0,0]);
  };
  const details = watch.locator(".nuts-watch-settings:visible");
  assert.equal(await details.count(), 0);
  for (const [id, n, result] of [["Auto",4,"每 4 天"],["Advice",5,"每 5 天"],["Research",9,"每 9 小时"]]) {
    await expand(id.toLowerCase());
    assert.equal(await details.count(), 1);
    assert.equal(await details.evaluate(box => {
      const fill = getComputedStyle(box).backgroundColor;
      return fill === "rgb(255, 255, 255)" && [...box.querySelectorAll(".nuts-picker-trigger, textarea")]
        .every(control => getComputedStyle(control).backgroundColor === fill);
    }), true, "Expanded settings and their controls share the white paper surface");
    assert.equal(await watch.locator('[data-expand][aria-expanded=true]').count(), 1);
    await checkSize();
    await choose("nuts" + id + "Period", "自定义");
    const edit = watch.locator(".nuts-period-input input");
    await edit.fill("0");
    await edit.press("Enter");
    assert.equal(await edit.isVisible(), true);
    await edit.fill(String(n));
    await edit.press("Enter");
    assert.equal(await page.locator("#nuts" + id + "PeriodValue").textContent(), result);
  }
  await expand("auto");
  await choose("nutsAutoPeriod", "自定义");
  await page.keyboard.press("Escape");
  assert.equal(await watch.isVisible(), true);
  assert.equal(await page.locator("#nutsAutoPeriodValue").textContent(), "每 4 天");
  await act("now").hover();
  assert.equal(await act("now").evaluate(el => getComputedStyle(el, "::after").content), "none");
  const rightEdge = el => el.getBoundingClientRect().right;
  assert.ok(Math.abs(await act("now").evaluate(rightEdge) - await page.locator("#nutsAutoPeriod").evaluate(rightEdge)) < 1);
  assert.equal(await page.locator("#nutsLayoutProviderValue").textContent(), "程序整理");
  assert.equal(await watch.locator("[data-layout-hint]").textContent(), "Agent 整理会在程序整理基础上根据内容相关性进行排布。");
  await choose("nutsLayoutProvider", "WorkBuddy");
  await choose("nutsAutoPeriod", "每 2 天");
  assert.equal(await state("auto"), "false");
  await act("auto").click();
  assert.ok(await page.evaluate(() => Number(localStorage.getItem("nutbook.nuts.nextArrange:default")) > Date.now() + 86400000));
  await expand("auto");
  await expand("research");
  await page.getByText(/也可和 Agent 聊天设置任务/).waitFor();
  assert.equal(await act("copy").getAttribute("aria-label"), "复制 Agent 任务提示词");
  await act("copy").click();
  await page.getByText(/已复制。请粘贴到 Agent/).waitFor();
  const prompt = await page.evaluate(() => window.clip);
  assert.match(prompt, /先和我聊聊.*等我确认后再创建.*nuts intake/);
  assertBoardPrompt(prompt);
  function assertBoardPrompt(text) {
    assert.match(text, /BOARD-7K4M9Q/);
    assert.doesNotMatch(text, /NUTBOOK_APP_DATA_DIR|app_data_dir|boardId|[\\/]/);
  }
  assert.equal(await state("research"), "false");
  assert.equal(await page.locator("#nutsResearchBrief").inputValue(), "");
  await act("research").click();
  await page.getByText(/请先填写关注主题和来源/).waitFor();
  assert.equal(await page.locator("[data-local-hint]").evaluate(hint =>
    hint.getBoundingClientRect().top === document.querySelector("[data-research-message]").getBoundingClientRect().top), true);
  assert.equal(await state("research"), "false");
  await page.evaluate(() => { window.clip = null; });
  await choose("nutsResearchProvider", "WorkBuddy");
  await page.locator("#nutsResearchBrief").fill("课堂评价新方法");
  await choose("nutsResearchPeriod", "每 12 小时");
  await act("copy").click();
  await page.getByText(/已复制。请粘贴到 Agent/).waitFor();
  await page.waitForFunction(() => !!window.clip);
  assert.equal(await page.evaluate(() => window.clip), prompt);
  assert.equal(await page.evaluate(() => !!window.research), false);
  await act("research").click();
  await page.getByText("等待首次检索").waitFor();
  assert.equal(await page.evaluate(() => window.research.provider), "workbuddy");
  assert.equal(await state("advice"), "false");
  await expand("research");
  await expand("advice");
  await choose("nutsAdvicePeriod", "每 3 天");
  await choose("nutsDutyProvider", "Codex");
  await act("advice").click();
  await page.locator("#nutsDutyProviderValue img").waitFor();
  assert.equal(await page.locator("#nutsDutyProviderValue img").evaluate(img => img.naturalWidth > 0), true);
  assert.equal(await page.locator("#nutsLayoutProviderValue").textContent(), "WorkBuddy");
  assert.equal(await page.locator("#nutsAutoPeriodValue").textContent(), "每 2 天");
  assert.equal(await page.locator("#nutsResearchPeriodValue").textContent(), "每 12 小时");
  assert.equal(await watch.locator("[data-proposal]").count(), 0);
  assert.equal(await watch.getByText("课堂建议").count(), 0);
  await page.clock.fastForward(320000);
  assert.deepEqual(await snapshot(), scattered);
  await act("close").click();
  assert.equal(await page.evaluate(() => window.layoutCalls.length), 0);
  await page.clock.fastForward(50000);
  assert.equal(await page.evaluate(() => window.arranges), 2);
  await page.clock.fastForward(2 * 86400000);
  await page.waitForFunction(() => window.arranges === 3);
  const grouped = await snapshot();
  assert.deepEqual(grouped.map(c => c.issue_id), scattered.map(c => c.issue_id));
  const widthOf = card => page.locator(`.nuts-card[data-card-id="${card.id}"]`).evaluate(node => node.offsetWidth);
  assert.equal(grouped[1].y, grouped[3].y);
  assert.equal(grouped[3].x - grouped[1].x - await widthOf(grouped[1]), 24);
  assert.equal(grouped[2].x - grouped[3].x - await widthOf(grouped[3]), 64);
  await organize.click();
  assert.equal(await details.count(), 0);
  await expand("advice");
  assert.equal(await watch.locator("[data-act=review]").count(), 0);
  assert.equal(await page.evaluate(() => window.orderedBy), "workbuddy");
  assert.equal(await page.locator("#nutsAdvicePeriodValue").textContent(), "每 3 天");
  await act("advice").click();
  await act("research").click();
  await act("close").click();
  await page.evaluate(() => window.__NUTBOOK_UPDATE_INTERFACE_LANGUAGE__("en-US"));
  await page.getByRole("button", { name: "Agent watch", exact: true }).click();
  await expand("research");
  await checkSize();
  await checkWatchLabels("Close");
  assert.equal(await act("copy").innerText(), "Copy Agent prompt");
  await act("copy").click();
  await page.waitForFunction(() => window.clip.startsWith("Use the nuts Skill"));
  assert.match(await page.evaluate(() => window.clip), /wait for my confirmation/);
  assertBoardPrompt(await page.evaluate(() => window.clip));
  await expand("auto");
  assert.equal(await page.locator("#nutsAutoPeriodValue").innerText(), "Every 2 days");
  await act("auto").click();
  assert.equal(await state("auto"), "false");
  await act("close").click();
  await organize.click();
  await act("auto").click();
  await act("close").click();
  const deadline = () => page.evaluate(() => localStorage.getItem("nutbook.nuts.nextArrange:default"));
  const savedDeadline = await deadline();
  await page.clock.fastForward(60000);
  await page.locator('.nuts-board-tab[data-board-id="other"]').click();
  await page.locator('.nuts-board-tab[data-board-id="default"]').click();
  assert.equal(await deadline(), savedDeadline);
  await page.reload();
  await page.locator("#nutsEntry").click();
  await organize.click();
  await expand("auto");
  assert.equal(await state("auto"), "true");
  assert.equal(await deadline(), savedDeadline);
  await act("auto").click();
  await act("close").click();
  console.log("Board organization passed: right-click, derivative, undo, timer, suggestion review, cancel and locale.");
  console.log("NUTS issue layout passed: imported files, cancel, failed save, grouped grid and reopen");
} finally {
  await browser.close();
}
