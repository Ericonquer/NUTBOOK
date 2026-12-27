import assert from "node:assert/strict";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { chromium } from "playwright";

const browser = await chromium.launch();
try {
  const page = await browser.newPage({ viewport: { width: 1100, height: 780 } });
  page.setDefaultTimeout(5000);
  const errors = [];
  page.on("pageerror", e => errors.push(e.message));
  await page.addInitScript(() => {
    if (window !== window.top) return;
    localStorage.setItem("nutbook.agentIntegrationGuideShown", "1");
    window.calls = [];
    window.exports = [];
    window.optimizations = 0;
    const issues = [];
    window.__TAURI__ = { event: { listen: async () => () => {} } };
    window.__TAURI_INTERNALS__ = { transformCallback: () => 1, invoke: async (cmd, args) => {
      switch (cmd) {
        case "external_default_app_guide_status": return { done: true };
        case "preview_markdown_export": {
          const { request } = args.payload;
          window.lastPreview = request;
          const slide = request.template.startsWith("presentation-");
          const content = slide ? '<main class="deck"><section class="slide is-active">Cover</section><section class="slide">Body</section></main>'
            : '<main class="page"><article><p>First</p><p>Second</p></article></main>';
          return { html: '<script>parent.badPreview=true</script>' + content, blocks: [{id:1,canBreak:false},{id:2,canBreak:true}] };
        }
        case "nuts_agent_status": return { available:true, connected: !window.offline?.includes(args.provider) };
        case "paginate_markdown_export":
          window.optimizations++;
          if (window.failLayout) throw "LAYOUT_FAILED";
          window.layoutRequest = args;
          return new Promise(resolve => { window.finishLayout = resolve; });
        case "export_markdown_pdf":
        case "export_markdown_html":
          window.exports.push({cmd, ...args.payload});
          throw {code:"EXPORT_CANCELLED"};
        case "nuts_agent_cancel": window.cancelled = args.issueId; return;
        case "nuts_boards": return [{ id: "default", name: "随手记" }, { id: "team", name: "团队" }];
        case "nuts_create_design": {
          window.calls.push(args);
          if (window.calls.length === 1) throw "NUTS_SOURCE_CHANGED";
          const id = String(issues.length + 1);
          issues.push({ id, board_id: args.boardId, title: args.title, status: "draft", output_format: args.outputFormat });
          return id;
        }
        case "nuts_list": return issues;
        case "nuts_drafts": return [{version: 2, runtime_id: -8, markdown: "<p>示例</p>"}];
        case "nuts_issue_context": return { task: { goal: window.calls.at(-1).goal }, rules: { name: "团队", version: 1, text: "" }, materials: [] };
        case "list_items": return { items: [], total: 0 };
        default: return [];
      }
    } };
  });
  await page.goto(pathToFileURL(resolve("dist/index.html")).href);
  await page.evaluate(() => {
    const tab = { id: 92, sourceMode: "library", item: { fileName: "示例.md" }, detail: { fileHash: "saved" }, preview: { fileType: "markdown", raw: "# 示例" } };
    appState.tabs = [tab];
    appState.activeTabId = tab.id;
    renderDocumentMoreMenu();
    document.querySelector('[data-document-action="export-markdown-center"]').click();
  });
  const list = page.locator("#exportScrim .export-template-scroll");
  const choices = list.locator("[data-export-template-choice]");
  const expand = page.locator("#exportScrim [data-export-toggle-templates]");
  const dialogGeometry = () => page.locator("#exportScrim").evaluate(root =>
    [".md-export-modal", ".export-format-tabbar", ".export-actions"].map(selector => {
      const rect = root.querySelector(selector).getBoundingClientRect();
      return [rect.x, rect.y, rect.width, rect.height];
    }));
  const initialGeometry = await dialogGeometry();
  assert.deepEqual(initialGeometry[0].slice(2), [820, 483]);
  const placeholder = list.locator(".export-template-placeholder");
  assert.deepEqual(await choices.evaluateAll(cards => cards.map(c => c.dataset.exportTemplateChoice)), ["reading-light", "reading-dark"]);
  assert.equal(await placeholder.count(), 0);
  await choices.last().click();
  await expand.click();
  const expandedGeometry = await dialogGeometry();
  assert.deepEqual(expandedGeometry[0].slice(2), [980, 600]);
  assert((await choices.first().boundingBox()).width >= 180);
  await page.setViewportSize({ width: 840, height: 700 });
  assert((await placeholder.boundingBox()).y > (await choices.first().boundingBox()).y);
  await page.setViewportSize({ width: 1100, height: 780 });
  assert.equal(await choices.count(), 2);
  assert.equal(await placeholder.count(), 1);
  assert(await placeholder.isVisible());
  assert.equal(await placeholder.getAttribute("role"), "note");
  // Stress the grid without adding templates to the product.
  await choices.first().evaluate(card => {
    for (let i = 0; i < 10; i++) card.before(card.cloneNode(true));
  });
  assert.equal(await choices.count(), 12);
  for (const [width, height] of [[1100, 780], [840, 600], [700, 480]]) {
    await page.setViewportSize({ width, height });
    const before = await dialogGeometry();
    assert.deepEqual(before[0].slice(2), [Math.min(980, width - 48), Math.min(600, height - 32)]);
    await choices.last().evaluate(card => card.scrollIntoView({ block: "center" }));
    assert(await choices.last().evaluate(card => {
      const list = card.closest(".export-template-scroll");
      const panel = list.closest(".export-panel-grid");
      const rect = card.getBoundingClientRect();
      return [list, panel].every(el => el.scrollWidth <= el.clientWidth &&
        rect.top >= el.getBoundingClientRect().top && rect.bottom <= el.getBoundingClientRect().bottom);
    }));
    assert.deepEqual(await dialogGeometry(), before);
  }
  await page.setViewportSize({ width: 1100, height: 780 });
  await expand.click();
  assert.deepEqual(await dialogGeometry(), initialGeometry);
  assert.equal(await choices.last().getAttribute("aria-pressed"), "true");
  await choices.first().click();
  const scrim = page.locator("#exportScrim");
  assert.equal(await scrim.locator(".export-subtabs button").count(), 2);
  assert.equal(await scrim.locator(".html-export-options .html-export-option").count(), 4);
  const preview = scrim.locator("[data-md-preview]");
  const hint = scrim.locator(".md-template-hint");
  assert.equal(await hint.innerText(), "双击模板预览");
  assert.equal(await preview.locator("svg").count(),1);
  const tip = page.locator("#mdExportTooltip");
  await scrim.locator('[data-reading-width="standard"]').hover();
  await tip.waitFor({state:"visible"});
  assert.match(await tip.textContent(), /880px/);
  await scrim.locator("[data-reading-pref-toggle=outline]").focus();
  assert.match(await tip.textContent(), /大纲/);
  await choices.last().dblclick();
  await scrim.locator("iframe").waitFor();
  assert.equal(await page.evaluate(() => window.lastPreview.template), "reading-dark");
  assert.equal(await preview.getAttribute("aria-label"),"返回模板");
  assert.equal(await hint.count(), 0);
  assert.deepEqual(await dialogGeometry(), initialGeometry);
  await preview.click();
  assert(await hint.isVisible());
  assert.equal(await choices.last().getAttribute("aria-pressed"),"true");
  await preview.click();
  await scrim.locator("iframe").waitFor();
  assert.equal(await page.evaluate(() => window.badPreview), undefined);
  await scrim.locator("[data-export-html-mode=presentation]").click();
  const toggle = scrim.locator("[data-layout-toggle]");
  await toggle.click();
  const provider = scrim.locator("#mdLayoutProvider .nuts-picker-trigger");
  const optimize = scrim.locator("[data-export-submit]");
  assert.equal(await scrim.locator("[data-layout-start]").count(), 0);
  assert.equal(await optimize.textContent(), "优化并导出 HTML");
  const aiGeometry = await dialogGeometry();
  assert.deepEqual(aiGeometry[0].slice(2), [820, 520]);
  const checkLayoutGroup = async () => {
    assert.deepEqual(await dialogGeometry(), aiGeometry);
    assert(await scrim.locator(".export-preference-panel").evaluate(panel => panel.scrollHeight <= panel.clientHeight));
    assert(await provider.evaluate(button => {
      const panel = button.closest(".export-preference-panel").getBoundingClientRect();
      const box = button.getBoundingClientRect();
      return box.top >= panel.top && box.bottom <= panel.bottom;
    }));
    assert.equal(await toggle.getAttribute("aria-expanded"), "true");
    assert(await provider.evaluate(button => {
      const row = button.closest(".html-export-option");
      const box = button.getBoundingClientRect();
      const parent = row?.getBoundingClientRect();
      return row?.querySelector("[data-layout-toggle]") && box.width <= 151 &&
        box.top > row.querySelector("[data-layout-toggle]").getBoundingClientRect().bottom &&
        box.right <= parent.right && box.bottom <= parent.bottom;
    }));
  };
  await checkLayoutGroup();
  await provider.click();
  assert.equal(await scrim.locator("#mdLayoutProviderOptions [role=option] img").count(), 2);
  await scrim.getByRole("option",{name:"WorkBuddy"}).click();
  assert.match(await provider.locator("img").getAttribute("src"), /workbuddy/);
  await scrim.locator(".html-export-pager button").last().click();
  assert.match(await scrim.locator(".html-export-pager").innerText(), /2 \/ 2/);
  assert.equal(await page.evaluate(() => window.layoutRequest), undefined);
  await optimize.click();
  assert(await scrim.locator("[data-export-submit]").isDisabled());
  await scrim.locator("[data-export-format=pdf]").click();
  await page.evaluate(() => window.finishLayout({breakBefore:[2],spacing:"compact"}));
  await page.waitForFunction(() => window.cancelled && window.cancelled === window.layoutRequest.key);
  assert.equal(await toggle.getAttribute("aria-pressed"), "false");
  await toggle.click();
  await provider.getByText("WorkBuddy").waitFor();
  await checkLayoutGroup();
  assert.equal(await page.evaluate(() => window.exports.length),0);
  assert.equal(await optimize.textContent(), "优化并导出 PDF");
  await page.evaluate(() => { window.failLayout = true; });
  await optimize.click();
  await scrim.getByText(/优化失败/).waitFor();
  assert.equal(await page.evaluate(() => window.exports.length),0);
  await page.evaluate(() => { window.failLayout = false; });
  await optimize.click();
  await page.waitForFunction(() => window.layoutRequest.packet.kind === "pdf");
  await page.evaluate(() => window.finishLayout({breakBefore:[2],spacing:"compact"}));
  await page.waitForFunction(() => window.lastPreview.pageBreaks[0] === 2 && !document.querySelector("[data-export-submit]").disabled);
  await page.waitForFunction(() => window.exports.length === 1);
  assert.equal(await page.evaluate(() => window.exports[0].cmd), "export_markdown_pdf");
  assert.equal(await page.evaluate(() => window.exports[0].spacing), "compact");
  assert.deepEqual(await page.evaluate(() => window.exports[0].pageBreaks), [2]);
  assert.equal(await optimize.textContent(), "导出 PDF");
  await optimize.click();
  await page.waitForFunction(() => window.exports.length === 2);
  assert.equal(await page.evaluate(() => window.optimizations), 3);
  assert.equal(await page.evaluate(() => window.lastPreview.spacing), "compact");
  assert.equal(await page.evaluate(() => window.layoutRequest.provider), "workbuddy");
  assert.equal(await page.evaluate(() => window.calls.length), 0);
  await toggle.click();
  await page.waitForFunction(() => window.lastPreview.pageBreaks.length === 0);
  assert.equal(await toggle.getAttribute("aria-expanded"), "false");
  assert.equal(await provider.count(), 0);
  await page.evaluate(() => { window.offline = ["workbuddy"]; });
  await toggle.click();
  await provider.getByText("Codex").waitFor();
  assert.equal(await page.evaluate(() => localStorage.getItem("nutbook.markdownExport.provider")), "workbuddy");
  await toggle.click();
  await page.evaluate(() => { window.offline = ["codex","workbuddy"]; });
  await toggle.click();
  await provider.getByText("未连接").waitFor();
  assert(await provider.isDisabled());
  assert(await optimize.isDisabled());
  await preview.click();
  await choices.last().dblclick();
  await page.waitForFunction(() => window.lastPreview.template === "report");
  assert.equal(await toggle.getAttribute("aria-pressed"), "false");
  assert.equal(await optimize.textContent(), "导出 PDF");
  assert(await optimize.isEnabled());
  for (const format of ["image", "pdf", "html"]) {
    await scrim.locator(`[data-export-format="${format}"]`).click();
    assert.deepEqual(await dialogGeometry(), initialGeometry);
    if (format === "image") {
      for (const width of [800, 1080, 1440]) {
        await scrim.locator(`[data-image-width="${width}"]`).click();
        await page.waitForFunction(width => {
          const frame = document.querySelector(".md-preview iframe");
          const rect = frame?.getBoundingClientRect();
          return frame?.clientWidth === width && rect.height > rect.width && rect.width <= frame.parentElement.clientWidth;
        }, width);
      }
    }
    assert.equal(await scrim.locator(".html-export-options button:not([data-tooltip])").count(), 0);
  }
  await scrim.locator("[data-md-preview]").click();
  await page.evaluate(() => { window.offline = []; });
  await toggle.click();
  await optimize.click();
  await page.waitForFunction(() => window.optimizations === 4);
  await page.evaluate(() => window.finishLayout({breakBefore:[],spacing:"relaxed"}));
  await page.waitForFunction(() => window.exports.length === 3);
  assert.equal(await page.evaluate(() => window.exports[2].cmd), "export_markdown_html");
  assert.equal(await page.evaluate(() => window.exports[2].spacing), "relaxed");
  await toggle.click();
  assert.equal(await optimize.textContent(), "导出 HTML");
  await optimize.click();
  await page.waitForFunction(() => window.exports.length === 4);
  assert.equal(await page.evaluate(() => window.optimizations), 4);
  assert.equal(await page.evaluate(() => window.exports[3].spacing), "original");
  const dialog = page.locator("#nutsDesign");
  const submit = dialog.locator('[type="submit"]');
  const start = page.locator("[data-ai-design]");
  await start.click();
  assert(await dialog.locator("textarea").evaluate(el => el === document.activeElement));
  await page.keyboard.press("Escape");
  await dialog.waitFor({ state: "hidden" });
  assert.equal(await page.evaluate(() => window.calls.length), 0);
  await start.click();
  assert.equal(await dialog.locator("#nutsDesignFormat").isVisible(), false);
  assert.match(await dialog.locator("p").innerText(), /当前 Markdown 文档的正文/);
  await dialog.locator("#nutsDesignSource .nuts-picker-trigger").click();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await dialog.locator("textarea").fill("设计成课堂演示");
  await submit.click();
  await dialog.getByText(/原文已变化/).waitFor();
  assert.equal(await dialog.locator("textarea").inputValue(), "设计成课堂演示");
  await submit.click();
  const derive = page.locator("#nutsIssues article:not([hidden]) [data-derive-issue]");
  await derive.click();
  await dialog.getByRole("heading", { name: "衍生议题" }).waitFor();
  const format = dialog.locator("#nutsDesignFormat .nuts-picker-trigger");
  const name = dialog.getByLabel("议题名称");
  assert.equal(await name.inputValue(), "示例 · Markdown");
  assert.equal(await submit.innerText(), "创建 Markdown 议题");
  await format.click();
  await page.getByRole("option", { name: "HTML", exact: true }).click();
  assert.equal(await name.inputValue(), "示例 · HTML 2");
  assert.doesNotMatch(await dialog.locator("textarea").getAttribute("placeholder"), /截图|粘贴/);
  const source = dialog.locator("#nutsDesignSource .nuts-picker-trigger");
  const sourceHint = dialog.locator("p");
  assert.match(await sourceHint.innerText(), /原议题的素材，不带入已有稿件.*创建议题后.*粘贴截图/);
  await source.click();
  await page.getByRole("option", { name: "第 2 版 HTML 静态正文" }).click();
  assert.match(await sourceHint.innerText(), /只使用第 2 版 HTML 静态正文/);
  await source.click();
  await page.getByRole("option", { name: "沿用议题素材" }).click();
  assert.match(await sourceHint.innerText(), /不带入已有稿件/);
  assert.equal(await submit.innerText(), "创建 HTML 议题");
  await dialog.locator("textarea").fill("允许改写成问答");
  await name.fill("独立问答");
  await format.click();
  await page.getByRole("option", { name: "Markdown", exact: true }).click();
  assert.equal(await name.inputValue(), "独立问答");
  await submit.click();
  await page.waitForFunction(() => window.calls.length === 3 && !document.querySelector("#nutsDesign").open);
  const [, original, copy] = await page.evaluate(() => window.calls);
  assert.equal(original.outputFormat, "html");
  assert.equal(copy.outputFormat, "markdown");
  assert.doesNotMatch(copy.goal, /制作离线 HTML/);
  assert.equal(original.itemId, 92);
  assert.equal(original.expectedFileHash, "saved");
  assert.match(copy.goal, /以原议题的素材为基础/);
  assert.match(original.goal, /当前 Markdown 文档的正文.*\n设计成课堂演示/);
  assert.equal(original.boardId, "team");
  assert.equal(copy.issueId, "1");
  assert.equal(copy.boardId, "team");
  assert.equal(copy.version, null);
  assert.match(copy.goal, /允许改写成问答/);
  assert.deepEqual(errors, []);
  console.log("Markdown AI design and derivative entry points passed with mocked IPC.");
} finally { await browser.close(); }
