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
    window.notes = [];
    window.exitRequested = false;
    const invoke = async (cmd, args) => {
      switch (cmd) {
        case "external_default_app_guide_status": return {done:true};
        case "nuts_boards": return [{ id: "default", name: "随手记" }];
        case "nuts_board_cards": return window.notes;
        case "nuts_board_note":
          window.notes.push({ id: "note-1", kind: "note", excerpt: args.markdown, title: args.markdown, ...args });
          return "note-1";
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
  await page.getByRole('button',{name:'返回白板',exact:true}).click();
  await card.focus();
  await page.keyboard.press('Enter');
  await reader.getByText('全文结束标记',{exact:false}).waitFor();
  await page.getByRole('button',{name:'返回白板',exact:true}).click();
  assert.equal(await card.locator('.nuts-card-copy').textContent(),long);
  console.log('NUT preview passed: six-line bound, complete data, short height, double-click/keyboard full tab and return.');
} finally { await browser.close(); }
