import { readFileSync } from "node:fs";
import assert from "node:assert/strict";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { chromium, webkit } from "playwright";

// Exercise the real board, dialog and navigation. Only the native delivery and
// storage commands are substituted here. OS registration needs a desktop run.
const browser = await (process.env.NUTBOOK_CAPTURE_BROWSER === "webkit" ? webkit : chromium).launch();
try {
  const page = await browser.newPage();
  await page.addInitScript(() => {
    window.notes = JSON.parse(localStorage.getItem("test.nuts.notes") || "[]");
    window.exitRequested = false;
    window.materialOpens = [];
    const invoke = async (cmd, args) => {
      switch (cmd) {
        case "external_default_app_guide_status": return {done:true};
        case "nuts_boards": return [{ id: "default", name: "随手记" }, { id: "second", name: "第二张白板" }];
        case "nuts_board_cards": return args.boardId === "second"
          ? [{ id: "far-note", kind: "note", title: "远处灵感", excerpt: "远处灵感", x: 2400, y: -1800 }]
          : window.notes;
        case "nuts_list": return window.testIssue ? [window.testIssue] : [];
        case "nuts_issue_context": return {
          task: { goal: "整理研究素材" },
          rules: { name: "随手记", version: 1, text: "" },
          materials: [
            ...window.notes.filter(card => card.issue_id === args.issueId)
              .map(card => ({ id: card.id, kind: card.kind, title: card.title, body: card.excerpt })),
            { id: "pdf", kind: "pdf", title: "研究附件.pdf" },
            { id: "markdown", kind: "markdown", title: "研究记录.md" },
            { id: "image", kind: "png", title: "研究图片.png" },
            { id: "link", kind: "link", title: "研究链接", body: "https://example.com/research" },
          ].slice(0, window.singleMaterial ? 1 : undefined),
        };
        case "nuts_open_system_material":
        case "nuts_open_markdown_material":
        case "open_external_url_command":
          window.materialOpens.push([cmd, args.cardId || args.payload.url]);
          return;
        case "nuts_board_note":
          window.notes.push({ id: "note-1", kind: "note", excerpt: args.markdown, title: args.markdown, ...args });
          return "note-1";
        case "nuts_update_note": {
          window.noteWrites = (window.noteWrites || 0) + 1;
          const card = window.notes.find(card => card.id === args.id);
          if (card?.excerpt !== args.expected || window.conflictingEdit) throw new Error("NUT_NOTE_CHANGED");
          card.excerpt = args.markdown;
          card.title = args.markdown.split("\n")[0];
          localStorage.setItem("test.nuts.notes", JSON.stringify(window.notes));
          return;
        }
        case "finalize_html_edit_app_exit_command":
          window.exitRequested = true;
          return;
        case "list_items": return { items: [], total: 0 };
        default: return [];
      }
    };
    window.__TAURI_INTERNALS__ = { invoke, transformCallback: () => 1 };
  });
  page.setDefaultTimeout(10000);
  await page.goto(pathToFileURL(resolve("dist/index.html")).href);
  await page.addScriptTag({ content: readFileSync("dist/assets/markdown-editor.js", "utf8"), type: "module" });
  await page.keyboard.press('Control+n');
  await page.locator('#nutsBoardCancel').click();
  const long = '# 长篇 NUT\n\n' + '这是一段完整的中文验收素材。'.repeat(300) + '\n\n全文结束标记';
  await page.evaluate(text => {window.notes = [
    {id:'long-note',kind:'note',title:'长篇 NUT',excerpt:text,x:30,y:52},
    {id:'short-note',kind:'note',title:'短 NUT',excerpt:'短内容',x:290,y:52}
  ];},long);
  // Switch away/back so the real board reloads its native state.
  await page.locator('#nutsManageIssues').click();
  await page.locator('#nutsEntry').click();
  const card = page.locator('[data-card-id="long-note"].nuts-card');
  await card.waitFor();
  assert.equal(await card.locator('.nuts-card-copy').textContent(),long);
  assert.equal(await card.evaluate(n => n.offsetHeight < 240),true);
  assert.equal(await page.locator('[data-card-id="short-note"].nuts-card').evaluate(n => n.offsetHeight),116);
  await card.dblclick();
  const reader = page.locator('#nutsCandidatePage');
  await reader.getByText('全文结束标记',{exact:false}).waitFor();
  assert.equal(await reader.isVisible(),true);
  const edit = reader.getByRole('button', { name: '编辑灵感' });
  const input = page.locator('#nutsBoardInput:visible, #nutsCandidatePage .ProseMirror[contenteditable=true]:visible');
  const done = reader.getByRole('button', { name: '完成编辑' });
  const save = page.getByRole('button', { name: '保存修改' });
  const appearance = () => reader.locator(".ProseMirror").evaluate(el => {
    const line = el.querySelector("p"), style = getComputedStyle(line), rect = line.getBoundingClientRect();
    return [style.font, style.lineHeight, rect.left, rect.top, rect.width, rect.height];
  });
  const before = await appearance();
  await edit.click();
  await done.click();
  await edit.waitFor();
  assert.equal(await page.evaluate(() => window.noteWrites || 0), 0);
  await edit.click();
  assert.deepEqual(await appearance(), before);
  assert.equal(await input.evaluate(el => getComputedStyle(el).outlineStyle), "none");
  assert.equal(await page.locator("#nutsFormPanel").isVisible(), false);
  assert.equal(await input.locator("h1").innerText(), "长篇 NUT");
  await input.locator("p").first().dblclick();
  const pressed = reader.locator(".markdown-format-toolbar.visible button.active").first();
  await pressed.waitFor();
  assert.deepEqual(await pressed.evaluate(node => [getComputedStyle(node).color, getComputedStyle(node).backgroundColor]),
    ["rgb(255, 255, 255)", "rgb(31, 31, 34)"]);
  await input.press("Control+End");
  await input.press("a");
  await input.press("ControlOrMeta+z");
  assert.equal(await input.locator("h1").innerText(), "长篇 NUT");
  await input.dispatchEvent("compositionstart");
  assert.equal(await done.isDisabled(), true);
  await input.press("Escape");
  assert.equal(await input.isVisible(), true);
  await input.dispatchEvent("compositionend");
  await done.click();
  await edit.waitFor();
  assert.equal(await page.evaluate(() => window.noteWrites || 0), 0);
  await edit.click();
  await input.fill('放弃的改动');
  await page.evaluate(() => window.__NUTBOOK_UPDATE_INTERFACE_LANGUAGE__("en-US"));
  await reader.getByRole("button", { name: "Done editing" }).waitFor();
  assert.equal(await input.innerText(), '放弃的改动');
  await page.evaluate(() => window.__NUTBOOK_UPDATE_INTERFACE_LANGUAGE__("zh-CN"));
  await done.waitFor();
  await page.locator(".tab-chip.active [data-close-tab]").click();
  await page.locator('[data-markdown-close-choice="continue"]').click();
  assert.equal(await input.innerText(), "放弃的改动");
  await page.keyboard.press('Escape');
  await reader.getByText('全文结束标记', { exact: false }).waitFor();
  assert.equal(await edit.evaluate(button => button === document.activeElement), false);
  assert.equal(await edit.evaluate(button => getComputedStyle(button, '::after').visibility), 'hidden');
  await page.mouse.move(0, 0);
  await edit.hover();
  assert.equal(await edit.evaluate(button => getComputedStyle(button, '::after').visibility), 'visible');
  await edit.press('Enter');
  await input.press("ControlOrMeta+a");
  await page.keyboard.insertText("修订过的灵感");
  await input.press("Enter");
  await page.keyboard.insertText("保留完整输入");
  await page.evaluate(() => { window.conflictingEdit = true; });
  await input.press('Control+Enter');
  await page.getByText(/灵感已在别处更改/).waitFor();
  assert.equal(await input.innerText(), '修订过的灵感\n\n保留完整输入');
  await page.evaluate(() => { window.conflictingEdit = false; });
  await input.press('Control+s');
  await reader.getByText('保留完整输入').waitFor();
  assert.equal(await edit.evaluate(button => button === document.activeElement), true);
  await page.getByRole('button',{name:'返回白板',exact:true}).click();
  await page.locator('[data-tab-id="nuts:note:long-note"]').hover();
  await page.locator('[data-close-tab="nuts:note:long-note"]').click();
  await card.focus();
  await page.keyboard.press('Enter');
  await reader.getByText('保留完整输入').waitFor();
  await page.getByRole('button',{name:'返回白板',exact:true}).click();
  assert.equal((await card.locator('.nuts-card-copy').textContent()).trimEnd(), '# 修订过的灵感\n\n保留完整输入');
  console.log('NUT edit passed: full source, focus, cancel, conflict, save, reader and board refresh.');

  const materialText = "研究灵感\n\n第二段完整素材";
  await page.evaluate(markdown => {
    window.singleMaterial = true;
    window.testIssue = { id: "note-issue", title: "研究议题", board_id: "default", status: "open" };
    window.notes.push({ id: "issue-note", kind: "note", title: "研究灵感", excerpt: markdown,
      issue_id: "note-issue", issue_title: "研究议题", x: 540, y: 52 });
  }, materialText);
  await page.locator("#nutsManageIssues").click();
  await page.locator('[data-nuts-issue="note-issue"]').click();
  const material = page.locator('#nutsIssuePage [data-nuts-note-id="issue-note"]');
  const openMaterial = material.getByRole("button", { name: /打开灵感全文/ });
  const editMaterial = material.getByRole("button", { name: "编辑灵感" });
  await editMaterial.waitFor();
  assert.equal(await page.locator("#nutsIssuePage .nuts-material-list > *").count(), 1);
  for (const control of [editMaterial, material.getByRole("button", {name:"移除素材"})]) {
    await control.hover();
    assert.deepEqual(await control.evaluate(button => {
      const row = button.closest(".nuts-issue-note");
      return [getComputedStyle(button,"::after").visibility, getComputedStyle(row).clipPath,
        getComputedStyle(row.parentElement).clipPath];
    }), ["visible","none","none"]);
  }
  await page.evaluate(() => { window.singleMaterial = false; });
  await page.locator("#nutsEntry").click();
  await page.locator(".tab-chip").filter({ hasText: "研究议题" }).click();
  await page.locator("#nutsIssuePage .nuts-material-link-row").first().waitFor();
  await openMaterial.click();
  assert.equal(await reader.isVisible(), false);
  assert.equal(await openMaterial.getAttribute("data-tooltip"), null);
  for (const [title, command, id] of [
    ["研究附件.pdf", "nuts_open_system_material", "pdf"],
    ["研究记录.md", "nuts_open_markdown_material", "markdown"],
    ["研究图片.png", "nuts_open_system_material", "image"],
    ["研究链接", "open_external_url_command", "https://example.com/research"],
  ]) {
    const file = page.locator("#nutsIssuePage .nuts-material-list .nuts-issue-file").filter({ hasText: title });
    const beforeOpens = await page.evaluate(() => window.materialOpens.length);
    await file.click();
    assert.equal(await page.evaluate(() => window.materialOpens.length), beforeOpens);
    await file.dblclick();
    assert.deepEqual(await page.evaluate(() => window.materialOpens.slice(-1)), [[command, id]]);
    assert.equal(await page.evaluate(() => window.materialOpens.length), beforeOpens + 1);
  }
  const fileRow = page.locator("#nutsIssuePage .nuts-material-link-row").filter({ hasText: "研究附件.pdf" });
  await fileRow.getByRole("button", { name: "用系统默认应用打开" }).click();
  assert.deepEqual(await page.evaluate(() => window.materialOpens.slice(-1)), [["nuts_open_system_material", "pdf"]]);
  await openMaterial.press("Enter");
  await reader.getByText("第二段完整素材", { exact: true }).waitFor();
  await reader.getByRole("button", { name: "返回议题" }).click();
  assert.equal(await openMaterial.evaluate(button => document.activeElement === button), true);
  await editMaterial.click();
  assert.equal(await input.inputValue(), materialText);
  await input.fill("临时议题素材修改");
  await page.keyboard.press("Escape");
  assert.equal(await editMaterial.evaluate(button => document.activeElement === button), false);
  assert.equal(await editMaterial.evaluate(button => getComputedStyle(button, "::after").visibility), "hidden");
  await material.getByText("第二段完整素材", { exact: false }).waitFor();
  await editMaterial.press("Enter");
  await page.keyboard.press("Escape");
  assert.equal(await editMaterial.evaluate(button => document.activeElement === button), true);
  await editMaterial.press("Enter");
  await input.fill("修订后的研究灵感\n\n修正后的论点");
  await save.click();
  await material.getByText("修正后的论点", { exact: false }).waitFor();
  assert.equal(await editMaterial.evaluate(button => document.activeElement === button), true);
  await editMaterial.click();
  await input.fill("修订后的研究灵感\n\n修正后的论点\n\n指针操作保存");
  await input.press("Control+Enter");
  await material.getByText("指针操作保存", { exact: false }).waitFor();
  assert.equal(await editMaterial.evaluate(button => document.activeElement === button), false);
  assert.equal(await editMaterial.evaluate(button => getComputedStyle(button, "::after").visibility), "hidden");
  await openMaterial.dblclick();
  await reader.getByText("修正后的论点", { exact: true }).waitFor();
  await reader.getByRole("button", { name: "返回议题" }).click();
  await page.evaluate(() => { window.testIssue.archived_at = 1_800_000_000; });
  await page.locator("#nutsEntry").click();
  await page.locator(".tab-chip").filter({ hasText: "研究议题" }).click();
  await editMaterial.waitFor({ state: "hidden" });
  await openMaterial.dblclick();
  await reader.getByText("修正后的论点", { exact: true }).waitFor();
  assert.equal(await edit.count(), 0);
  await reader.getByRole("button", { name: "返回议题" }).click();
  await page.locator("#nutsEntry").click();
  await card.waitFor();
  console.log("Issue material passed: open full idea, return to the issue, edit in place, cancel, save, reopen and read archived notes.");

  const viewport = page.locator('#nutsBoardViewport');
  const first = page.locator('[data-board-id="default"].nuts-board-tab');
  const second = page.locator('[data-board-id="second"].nuts-board-tab');
  const far = page.locator('[data-card-id="far-note"].nuts-card');
  const center = () => viewport.evaluate(node => {
    const camera = new DOMMatrix(getComputedStyle(node.querySelector('#nutsBoard')).transform);
    return [Math.round((node.clientWidth / 2 - camera.e) / camera.a), Math.round((node.clientHeight / 2 - camera.f) / camera.a), camera.a];
  });
  await page.locator('#nutsZoomIn').click();
  const firstView = await center();
  await second.click();
  await far.waitFor();
  await page.waitForFunction(() => {
    const view = document.getElementById('nutsBoardViewport').getBoundingClientRect();
    const card = document.querySelector('[data-card-id="far-note"]').getBoundingClientRect();
    return card.left >= view.left && card.right <= view.right && card.top >= view.top && card.bottom <= view.bottom;
  });
  await page.locator('#nutsZoomOut').click();
  await viewport.hover();
  await page.mouse.wheel(40, -35);
  await page.waitForFunction(() => Boolean(localStorage.getItem('nutbook.nuts.viewport:second')));
  const secondView = await center();
  await first.click();
  await card.waitFor();
  assert.deepEqual(await center(), firstView);
  await second.click();
  await far.waitFor();
  assert.deepEqual(await center(), secondView);
  await page.setViewportSize({ width: 1020, height: 650 });
  await page.reload();
  await page.locator('#nutsEntry').click();
  await far.waitFor();
  assert.equal(await second.getAttribute('aria-current'), 'page');
  assert.deepEqual(await center(), secondView);
  await page.evaluate(() => localStorage.setItem('nutbook.nuts.viewport:second', JSON.stringify({ x: 20_000, y: -20_000, scale: 1 })));
  await page.reload();
  await page.locator('#nutsEntry').click();
  await far.waitFor();
  const recovered = await center();
  assert.ok(Math.abs(recovered[0] - 2510) < 15);
  assert.ok(Math.abs(recovered[1] - (-1742)) < 40);
  await page.evaluate(() => localStorage.setItem('nutbook.nuts.lastBoard', 'deleted-board'));
  await page.reload();
  await page.locator('#nutsEntry').click();
  await card.waitFor();
  assert.equal(await first.getAttribute('aria-current'), 'page');
  console.log('NUT viewport passed: initial fit, per-board pan and zoom, last board after reload and resize, offscreen and deleted-board fallback.');
} finally { await browser.close(); }
