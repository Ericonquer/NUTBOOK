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
    window.notes = [];
    window.captures = [];
    window.exitRequested = false;
    const invoke = async (cmd, args) => {
      switch (cmd) {
        case "external_default_app_guide_status": return { done: true };
        case "nuts_boards": return [{ id: "default", name: "随手记" }];
        case "nuts_board_cards": return window.notes;
        case "nuts_capture_inbox": return window.captures;
        case "nuts_board_note": {
          const entry = { id: "note-1", kind: "note", excerpt: args.markdown, title: args.markdown, ...args };
          (args.boardId === null ? window.captures : window.notes).push(entry);
          return entry.id;
        }
        case "nuts_update_note": {
          if (args.boardId !== null) throw new Error("Expected an inbox note");
          const entry = window.captures.find(item => item.id === args.id);
          if (entry?.excerpt !== args.expected) throw new Error("NUT_NOTE_CHANGED");
          entry.excerpt = args.markdown;
          return;
        }
        case "nuts_place_inbox_capture": {
          const index = window.captures.findIndex(entry => entry.id === args.id);
          const [entry] = window.captures.splice(index, 1);
          window.notes.push({ ...entry, boardId: args.boardId, x: args.x ?? 30, y: args.y ?? 52 });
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
  await page.goto(pathToFileURL(resolve("dist/index.html")).href);
  await page.addScriptTag({ content: readFileSync("dist/assets/markdown-editor.js", "utf8"), type: "module" });
  const capture = async () => {
    await page.keyboard.press("Control+n");
    await page.locator("#nutsBoardInput").waitFor({ state: "visible" });
  };
  await capture();
  const field = page.locator("#nutsBoardInput");
  await field.waitFor({ state: "visible", timeout: 5000 });
  assert.equal(await field.evaluate(node => node === document.activeElement), true);
  await field.fill("下次观察分组讨论");
  await capture();
  assert.equal(await field.inputValue(), "下次观察分组讨论");
  await field.dispatchEvent("compositionstart");
  await field.press("Control+Enter");
  assert.equal(await page.evaluate(() => window.notes.length), 0);
  await field.dispatchEvent("compositionend");
  await field.press("Control+Enter");
  await page.waitForFunction(() => window.captures.length === 1);
  assert.equal(await page.locator(".nuts-note-card").count(), 0);
  const inbox = page.locator(".nuts-drawer-toggle").first();
  const clickInbox = async () => {
    if (!await inbox.isVisible()) {
      const view = await page.locator("#nutsBoardViewport").boundingBox();
      await page.mouse.move(view.x + 24, view.y + view.height - 4);
    }
    await inbox.click();
  };
  await clickInbox();
  await page.locator(".nuts-drawer-item").filter({ hasText: "下次观察分组讨论" }).click();
  await page.locator("#nutsCandidatePage").getByText("下次观察分组讨论").waitFor();
  await page.getByRole("button", { name: "编辑灵感" }).click();
  assert.equal(await page.locator("#nutsFormPanel").isVisible(), false);
  await page.locator("#nutsCandidatePage .ProseMirror[contenteditable=true]").fill("下次观察分组讨论\n\n补记观察时间");
  await page.getByRole("button", { name: "完成编辑" }).click();
  await page.locator("#nutsCandidatePage").getByText("补记观察时间").waitFor();
  assert.equal(await page.evaluate(() => window.captures.length), 1);
  const detailPlace = page.locator("#nutsCandidatePage").getByRole("button", { name: "放到白板" });
  const position = await detailPlace.evaluate(button => {
    const toolbar = button.closest(".nuts-issue-toolbar").getBoundingClientRect();
    return toolbar.right - button.getBoundingClientRect().right;
  });
  assert.ok(position < 2);
  await detailPlace.click();
  await page.locator(".nuts-note-card").getByText("下次观察分组讨论").waitFor();
  await page.locator(".nuts-note-card").getByText("补记观察时间", { exact: false }).waitFor();
  assert.deepEqual(await page.evaluate(() => [window.notes.map(n => n.boardId), window.captures.length]), [["default"], 0]);
  await page.evaluate(() => {
    for (const [id, text] of [["direct", "直接上板"], ["drag", "拖到指定位置"]]) {
      window.captures.push({ id, title: text, excerpt: text, kind: "note" });
    }
    window.__NUTBOOK_QUICK_NUT_SAVED__(null);
  });
  await clickInbox();
  const direct = page.locator(".nuts-drawer-capture").filter({ hasText: "直接上板" }).getByRole("button", { name: "放到白板" });
  assert.equal(await direct.getAttribute("data-tooltip"), "放到白板");
  assert.equal(await direct.evaluate(node => getComputedStyle(node).backgroundColor), "rgba(0, 0, 0, 0)");
  await direct.focus();
  await page.keyboard.press("Enter");
  await page.locator('.nuts-card[data-card-id="direct"]').waitFor();
  await clickInbox();
  const dragRow = page.getByRole("button", { name: /拖到指定位置/ });
  const rowBox = await dragRow.boundingBox();
  await page.mouse.move(rowBox.x + 40, rowBox.y + 12);
  await page.mouse.down();
  await page.mouse.move(rowBox.x + 65, rowBox.y - 8, { steps: 4 });
  await page.mouse.move(2, 2, { steps: 5 });
  await page.mouse.up();
  assert.equal(await page.evaluate(() => window.captures.length), 1);
  assert.equal(await page.locator("#nutsCandidatePage").isVisible(), false);
  const boardBox = await page.locator("#nutsBoardViewport").boundingBox();
  const target = { x: Math.round(boardBox.x + boardBox.width * .7), y: Math.round(boardBox.y + 130) };
  const expected = await page.locator("#nutsBoard").evaluate((board, point) => {
    const bounds = board.getBoundingClientRect();
    return [Math.round(point.x - bounds.left), Math.round(point.y - bounds.top)];
  }, target);
  await page.mouse.move(rowBox.x + 40, rowBox.y + 12);
  await page.mouse.down();
  await page.mouse.move(target.x, target.y, { steps: 12 });
  await page.locator(".nuts-capture-drag-preview").waitFor();
  await page.mouse.up();
  const droppedCard = page.locator('.nuts-card[data-card-id="drag"]');
  await droppedCard.waitFor();
  assert.deepEqual(await droppedCard.evaluate(node => [node.offsetLeft, node.offsetTop]), expected);
  assert.equal(await page.locator("#nutsCandidatePage").isVisible(), false);
  assert.equal(await page.evaluate(() => window.captures.length), 0);
  await clickInbox();

  await capture();
  await field.fill("待补充的观察");
  await page.locator("#nutsBoardCancel").click();
  await capture();
  assert.equal(await field.inputValue(), "待补充的观察");
  await page.evaluate(() => window.__NUTBOOK_REQUEST_APP_EXIT__());
  await page.waitForFunction(() => window.exitRequested);
  await page.reload();
  await capture();
  assert.equal(await field.inputValue(), "");
  const quick = await browser.newPage({ viewport: { width: 380, height: 328 } });
  await quick.addInitScript(() => {
    window.calls = [];
    window.captureEnglish = true;
    window.__TAURI_INTERNALS__ = { invoke: async (command, args) => {
      window.calls.push({ command, args });
      if (command === "nuts_boards") return [{ id: "default", name: "随手记" }];
      if (command === "quick_nut_generation") return 0;
      if (command === "quick_nut_language") return window.captureEnglish;
      return null;
    } };
  });
  await quick.goto(pathToFileURL(resolve("dist/quick-nut.html")).href);
  await quick.evaluate(() => window.__NUTBOOK_QUICK_NUT_OPEN__(1));
  const quickField = quick.locator("#quickNutText");
  assert.equal(await quickField.evaluate(node => node === document.activeElement), true);
  const quickPin = quick.locator("#quickNutPin");
  const quickSave = quick.locator("#quickNutSave");
  assert.equal(await quickSave.textContent(), "Save NUT");
  assert.equal(await quickSave.isDisabled(), true);
  const assertSaveFits = async text => {
    assert.equal(await quickSave.textContent(), text);
    const layout = await quickSave.evaluate(button => {
      const bounds = button.getBoundingClientRect();
      const text = document.createRange();
      text.selectNodeContents(button);
      const lines = Array.from(text.getClientRects());
      const footer = button.parentElement.getBoundingClientRect();
      return {
        lineCount: lines.length,
        textContained: lines.every(line => line.left >= bounds.left && line.right <= bounds.right &&
          line.top >= bounds.top && line.bottom <= bounds.bottom),
        footerContained: bounds.right <= footer.right,
      };
    });
    assert.deepEqual(layout, { lineCount: 1, textContained: true, footerContained: true });
  };
  await assertSaveFits("Save NUT");
  await quick.evaluate(async () => {
    window.captureEnglish = false;
    await window.__NUTBOOK_QUICK_NUT_OPEN__(1);
  });
  await assertSaveFits("收下 NUT");
  const measureCapture = target => target.locator(".nuts-note-capture").evaluate(form => {
    const origin = (form.closest("dialog") ?? form).getBoundingClientRect();
    return Object.fromEntries(["header", "title", "input", "destination", "save", "icon:last-of-type"].map(part => {
      const [name, pseudo = ""] = part.split(":");
      const node = form.querySelector(".nuts-note-capture-" + name + (pseudo ? ":" + pseudo : ""));
      const rect = node.getBoundingClientRect();
      const css = getComputedStyle(node);
      return [name, {
        x: Math.round(rect.x - origin.x), y: Math.round(rect.y - origin.y),
        width: name === "title" ? undefined : Math.round(rect.width), height: Math.round(rect.height),
        color: css.color, fill: css.backgroundColor, font: css.fontSize,
      }];
    }));
  });
  await page.mouse.move(2, 2);
  await quick.mouse.move(2, 2);
  assert.deepEqual(await measureCapture(page), await measureCapture(quick));
  assert.equal(await page.locator("#nutsBoardInputLabel").textContent(), "记 NUT");
  assert.equal(await page.locator("#nutsCaptureDestinationLabel").textContent(), "保存到");
  assert.equal(await page.locator("#nutsBoardSubmit").isDisabled(), true);
  assert.equal(await page.locator("#nutsBoardCancel").getAttribute("data-tooltip"), "关闭");
  assert.equal(await page.locator("#nutsBoardInput").evaluate(el => getComputedStyle(el).outlineWidth), "1px");
  await field.fill("两处窗口都可以直接记下这条想法");
  await quickField.fill("两处窗口都可以直接记下这条想法");
  assert.equal(await page.locator("#nutsBoardSubmit").isEnabled(), true);
  assert.equal(await quickSave.isEnabled(), true);
  assert.deepEqual(await measureCapture(page), await measureCapture(quick));
  await field.clear();
  await quickField.clear();
  await page.keyboard.press("Escape");
  await page.locator("#nutsFormPanel").waitFor({ state: "hidden" });

  await quick.evaluate(async () => {
    window.captureEnglish = true;
    await window.__NUTBOOK_QUICK_NUT_OPEN__(1);
  });
  const colors = await quickSave.evaluate(button => {
    const style = getComputedStyle(button);
    return {
      text: style.color,
      fill: style.backgroundColor,
      opacity: style.opacity,
      panel: getComputedStyle(button.form).backgroundColor,
      body: getComputedStyle(document.body).backgroundColor,
    };
  });
  assert.deepEqual(colors, {
    text: "rgb(94, 94, 99)",
    fill: "rgb(238, 238, 240)",
    opacity: "1",
    panel: "rgb(249, 249, 251)",
    body: "rgba(0, 0, 0, 0)",
  });
  const tooltipOpacity = () => quickPin.evaluate(node => getComputedStyle(node, "::after").opacity);
  await quickPin.hover();
  assert.equal(await tooltipOpacity(), "1");
  await quick.mouse.move(2, 2);
  await quickField.focus();
  await quick.keyboard.press("Tab");
  await quickPin.focus();
  assert.equal(await quickPin.evaluate(node => node === document.activeElement), true);
  assert.equal(await tooltipOpacity(), "1");
  assert.equal(await quickPin.getAttribute("data-tooltip"), await quickPin.getAttribute("aria-label"));
  await quickField.fill("A desktop note");
  await assertSaveFits("Save NUT");
  await quickSave.click();
  await quick.waitForFunction(() => window.calls.some(entry => entry.args?.action === "hide"));
  assert.deepEqual(await quick.evaluate(() => window.calls.filter(entry => entry.command === "nuts_board_note").map(entry => entry.args.boardId)), [null]);
  assert.equal(await quick.evaluate(() => document.getAnimations().length), 0);
  assert.equal(await quick.locator("#quickNutMark").count(), 0);
  await quick.evaluate(() => window.__NUTBOOK_QUICK_NUT_OPEN__(2));
  assert.equal(await quickField.inputValue(), "");
  await quick.locator("#quickNutPin").click();
  assert.equal(await quick.locator("#quickNutPin").getAttribute("aria-pressed"), "true");
  await quickField.fill("A pinned desktop note");
  await quick.locator("#quickNutBoard").getByRole("button").first().click();
  await quick.getByRole("option", { name: "Quick notes" }).click();
  await quick.locator("#quickNutSave").click();
  await quick.getByRole("button", { name: "New NUT" }).waitFor();
  assert.equal(await quickField.inputValue(), "A pinned desktop note");
  assert.equal(await quickField.getAttribute("readonly"), "");
  assert.deepEqual(await quick.evaluate(() => window.calls.filter(entry => entry.command === "nuts_board_note").map(entry => entry.args.boardId)), [null, "default"]);
  assert.equal(await quick.evaluate(() => window.calls.filter(entry => entry.args?.action === "hide").length), 1);
  await quick.locator("#quickNutClose").click();
  await quick.waitForFunction(() => window.calls.filter(entry => entry.args?.action === "hide").length === 2);
  assert.equal(await quick.evaluate(() => document.getAnimations().length), 0);
  console.log("Board capture and independent NUT window regressions passed.");
} finally {
  await browser.close();
}
