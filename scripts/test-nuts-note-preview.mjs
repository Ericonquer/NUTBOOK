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
    const invoke = async (cmd, args) => {
      switch (cmd) {
        case "external_default_app_guide_status": return {done:true};
        case "nuts_boards": return [{ id: "default", name: "随手记" }, { id: "second", name: "第二张白板" }];
        case "nuts_board_cards": return args.boardId === "second"
          ? [{ id: "far-note", kind: "note", title: "远处灵感", excerpt: "远处灵感", x: 2400, y: -1800 }]
          : window.notes;
        case "nuts_board_note":
          window.notes.push({ id: "note-1", kind: "note", excerpt: args.markdown, title: args.markdown, ...args });
          return "note-1";
        case "nuts_update_note": {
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
  const input = page.locator('#nutsBoardInput');
  const save = page.getByRole('button', { name: '保存修改' });
  await edit.click();
  assert.equal(await input.inputValue(), long);
  assert.equal(await save.isDisabled(), true);
  await input.fill('放弃的改动');
  await page.keyboard.press('Escape');
  await reader.getByText('全文结束标记', { exact: false }).waitFor();
  assert.equal(await edit.evaluate(button => button === document.activeElement), true);
  await edit.click();
  await input.fill('修订过的灵感\n\n保留完整输入');
  await page.evaluate(() => { window.conflictingEdit = true; });
  await input.press('Control+Enter');
  await page.getByText(/灵感已在别处更改/).waitFor();
  assert.equal(await input.inputValue(), '修订过的灵感\n\n保留完整输入');
  await page.evaluate(() => { window.conflictingEdit = false; });
  await input.press('Control+Enter');
  await reader.getByText('保留完整输入').waitFor();
  assert.equal(await edit.evaluate(button => button === document.activeElement), true);
  await page.getByRole('button',{name:'返回白板',exact:true}).click();
  await card.focus();
  await page.keyboard.press('Enter');
  await reader.getByText('保留完整输入').waitFor();
  await page.getByRole('button',{name:'返回白板',exact:true}).click();
  assert.equal(await card.locator('.nuts-card-copy').textContent(), '修订过的灵感\n\n保留完整输入');
  console.log('NUT edit passed: full source, focus, cancel, conflict, save, reader and board refresh.');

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
