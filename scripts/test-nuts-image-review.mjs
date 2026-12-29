import { checkNestedCorner } from "./corner-assertions.mjs";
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
  const imageData = "data:image/png;base64," + readFileSync(evidence?.picture ?? "dist/assets/nuts/nut-icon-v7.png").toString("base64");
  await page.addInitScript(({imageData}) => {
    window.imageCalls = [];
    window.materialCalls = [];
    window.contextRequests = [];
    window.localStorage.setItem("nutbook.agentIntegrationGuideShown", "1");
    window.testIssue = { id: "agent-test", title: "虚构课堂验收", status: "review", source_name: "sample.md", board_id: "default", result_version: null, latest_version: 2 };
    window.__TAURI__ = { event: { listen: async (name, listener) => { if (name === "nuts-agent-progress") window.agentListener = listener; return () => {}; } } };
    window.__TAURI_INTERNALS__ = { transformCallback: () => 1, invoke: async (cmd, args) => {
      switch (cmd) {
        case "external_default_app_guide_status": return { done: true };
        case "nuts_scene_catalog": return { scenes: [{ id: "quick", tasks: [] }] };
        case "nuts_board_config": return { scene: "quick", rules: { name: "随手记" } };
        case "nuts_boards": return [{ id: "default", name: "随手记" }];
        case "nuts_save_result":
          Object.assign(window.testIssue, {result_version:args.version,status:"done"});
          return {id:91};
        case "nuts_review_timeline": return [[1,[{text:"核对原稿数据"}]]];
        case "nuts_list": return [structuredClone(window.testIssue)];
        case "nuts_issue_context": return { task: { goal: "整理虚构课堂资料" }, rules: { name: "随手记", text: "", version: 1 }, materials: [
          {id: "note", kind: "note", title: "写一条微博", body: "根据这张图写一条虚构微博"},
          {id: "link", kind: "link", title: "example.invalid", body: "https://example.invalid/"},
          {id: "attached", kind: "png", title: "配图.png", body: "Local attachment (png)"},
        ] };
        case "nuts_board_cards": return [
          {id: "standalone", kind: "png", title: "白板原图", x: 70, y: 100},
          {id: "attached", kind: "png", title: "议题原图", x: 360, y: 100, issue_id: "agent-test", issue_title: "虚构课堂验收"},
        ];
        case "open_external_url_command": (window.openedLinks ??= []).push(args.payload.url); return;
        case "nuts_image_thumbnail": return imageData;
        case "show_context_menu": window.contextRequests.push(args); return;
        case "nuts_copy_material_image":
        case "nuts_open_system_material": window.materialCalls.push([cmd, args]); return;
        case "nuts_drafts": return [{ version: 2, markdown: [
          "# 真实回传稿件", "保留正文。", "![真实配图](<assets/returned (1).png>)",
          "[来源](https://example.invalid/post) · [危险](javascript:alert)",
          "![旧图](asset/legacy.png)", "后续正文。",
          "~~~md\n![示例](assets/example.png)\n~~~", "![越界](assets/../private.png)"
        ].join("\n\n") }];
        case "nuts_review_history": {
          const start = "真实回传稿件保留正文。![真实配图](<assets/returned (1).png>)[来源](https://example.invalid/post) · [危险](javascript:alert)![旧图](asset/legacy.png)".length;
          return [{ start, end: start + 4, quote: "后续正文", text: "已保存的标注" }];
        }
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
  for (const [card, kind] of [["standalone", "nuts-board-image-card"], ["attached", "nuts-issue-image-card"]]) {
    const target = page.locator(`#nutsBoardViewport [data-card-id="${card}"].nuts-card`);
    if (!evidence) await checkNestedCorner(target.locator(".nuts-image-thumbnail"), ".nuts-card");
    await target.click({button: "right"});
    await page.waitForFunction(kind => window.contextRequests.at(-1)?.kind === kind, kind);
    await page.evaluate(() => window.__NUTBOOK_CONTEXT_ACTION__(window.contextRequests.at(-1).token, "nuts-copy-image"));
    await page.waitForFunction(card => window.materialCalls.at(-1)?.[1].cardId === card, card);
  }
  await page.locator("#nutsManageIssues").click();
  await page.locator('[data-nuts-issue="agent-test"]').click();
  const link = page.locator(".nuts-material-link-row").filter({ hasText: "example.invalid" });
  const label = link.locator(".nuts-issue-file");
  const arrow = link.locator('[data-nuts-material-action="open"]');
  await label.hover();
  assert.equal(await label.evaluate(node => getComputedStyle(node, "::after").content), "none");
  assert.equal(await arrow.count(), 1);
  const background = node => node.evaluate(el => getComputedStyle(el).backgroundColor);
  const hoverColor = await background(link);
  assert.notEqual(hoverColor, "rgba(0, 0, 0, 0)");
  assert.equal(await background(label), "rgba(0, 0, 0, 0)");
  for (const action of [arrow, link.locator('[data-nuts-material-action="remove"]')]) {
    await action.hover();
    assert.equal(await background(link), hoverColor);
  }
  await arrow.click();
  await label.dblclick();
  await label.press("Enter");
  assert.deepEqual(await page.evaluate(() => window.openedLinks), Array(3).fill("https://example.invalid/"));
  const open = page.getByRole("button", {name: "打开图片", exact: true});
  const copy = page.getByRole("button", {name: "复制图片", exact: true});
  await open.click();
  await copy.focus();
  assert.equal(await copy.getAttribute("data-tooltip"), "复制图片");
  await page.keyboard.press("Enter");
  await page.waitForFunction(() => window.materialCalls.length === 4);
  const row = page.locator(".nuts-material-link-row").filter({hasText: "配图.png"});
  await row.click({button: "right", position: {x: 18, y: 14}});
  await page.waitForFunction(() => window.contextRequests.at(-1)?.kind === "nuts-issue-image-material");
  await page.evaluate(() => window.__NUTBOOK_CONTEXT_ACTION__(window.contextRequests.at(-1).token, "nuts-copy-image"));
  await page.waitForFunction(() => window.materialCalls.length === 5);
  assert.deepEqual(await page.evaluate(() => window.materialCalls.map(([command, {boardId, cardId, issueId}]) => [command, boardId, cardId, issueId])), [
    ["nuts_copy_material_image", "default", "standalone", null],
    ["nuts_copy_material_image", "default", "attached", "agent-test"],
    ["nuts_open_system_material", "default", "attached", "agent-test"],
    ["nuts_copy_material_image", "default", "attached", "agent-test"],
    ["nuts_copy_material_image", "default", "attached", "agent-test"],
  ]);
  await page.locator('[data-version="2"] summary').click();
  const picture = page.locator('.markdown-review-card .nuts-review-document img[alt=真实配图]');
  await picture.waitFor();
  const waitForImages = () => page.waitForFunction(() => {
    const pictures = document.querySelectorAll('.markdown-review-card .nuts-review-document img');
    return pictures.length === 2 && [...pictures].every(image => image.naturalWidth > 0);
  });
  await waitForImages();
  assert.equal(await picture.getAttribute('alt'), '真实配图');
  const article = page.locator('.markdown-review-card .nuts-review-document');
  await article.locator('img[alt=旧图]').waitFor();
  assert.equal(await article.locator('a').count(), 1);
  await article.getByRole('link', {name: '来源'}).click();
  await page.waitForFunction(() => window.openedLinks.at(-1) === 'https://example.invalid/post');
  await article.locator(".nuts-review-marker").waitFor();
  await page.locator(".nuts-review-comment button").filter({hasText: "后续正文"}).click();
  assert.equal(await page.evaluate(() => [...CSS.highlights.values()].flatMap(highlight => [...highlight]).map(String).join("")), "后续正文");
  assert.equal(await article.locator("img").count(), 2);
  for (const width of [1100, 720]) {
    await page.setViewportSize({width,height:800});
    assert.equal(await picture.evaluate(node => node.getBoundingClientRect().width <= node.parentElement.getBoundingClientRect().width + 1), true);
  }
  await page.locator('[data-close-tab="nuts:review:agent-test:2"]').click();
  await picture.waitFor({ state: "detached" });
  await page.locator('[data-tab-id="nuts:issue:agent-test"]').click();
  await page.locator('[data-version="2"] summary').click();
  await picture.waitFor();
  await waitForImages();
  assert.deepEqual(await page.evaluate(() => window.imageCalls), [
    {issueId:'agent-test',version:2,url:'assets/returned (1).png',language:'zh-CN'},
    {issueId:'agent-test',version:2,url:'asset/legacy.png',language:'zh-CN'},
    {issueId:'agent-test',version:2,url:'assets/returned (1).png',language:'zh-CN'},
    {issueId:'agent-test',version:2,url:'asset/legacy.png',language:'zh-CN'}
  ]);
  const pane = page.locator(".nuts-document-review-pane");
  await pane.getByRole("button",{name:"收为成果",exact:true}).click();
  await pane.getByRole("button",{name:"确认收为成果"}).click();
  await pane.getByText("已收为成果 · 第 2 版").waitFor();
  const historyLabel = pane.locator("[data-result-history] summary");
  assert.equal(await historyLabel.evaluate(n=>getComputedStyle(n).listStyleType),"none");
  const before = await historyLabel.evaluate(n=>getComputedStyle(n,"::before").transform);
  assert.notEqual(before,"none");
  await historyLabel.click();
  assert.notEqual(await historyLabel.evaluate(n=>getComputedStyle(n,"::before").transform),before);
  assert.equal(await pane.getByRole("button",{name:"返回议题"}).locator("svg").count(),1);
  assert.equal(await pane.locator("footer .button-primary:visible").textContent(),"在资料库打开");
  await pane.getByText("核对原稿数据").waitFor();
  assert.deepEqual(errors, []);
  console.log('NUTS image actions and returned image review passed: issue entry, version-specific image, narrow/wide fit, close/reopen (mock native storage).');
} finally { await browser.close(); }
