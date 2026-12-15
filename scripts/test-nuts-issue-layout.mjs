import assert from "node:assert/strict";
import { basename, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { chromium } from "playwright";

const paths = ["classroom-observation.md", "classroom-follow-up.md", "content-candidates.md"]
  .map(file => resolve("tests/fixtures/nuts", file));
const browser = await chromium.launch();
try {
  const page = await browser.newPage({ viewport: { width: 1150, height: 820 } });
  await page.addInitScript(files => {
    const key = "nuts-issue-layout-fixture";
    const saved = JSON.parse(localStorage.getItem(key) ?? "null");
    window.layoutRows = saved?.cards ?? [
      { id: "neighbor", title: "旁边的散卡", kind: "note", excerpt: "留在原位", x: 440, y: 52 },
    ];
    const issues = saved?.issues ?? [];
    window.layoutCalls = [];
    const invoke = async (cmd, args) => {
      switch (cmd) {
        case "external_default_app_guide_status": return { done: true };
        case "nuts_boards": return [{ id: "default", name: "随手记" }];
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
  console.log("NUTS issue layout passed: imported files, cancel, failed save, grouped grid and reopen");
} finally {
  await browser.close();
}
