import { checkNestedCorner, checkTabContour } from "./corner-assertions.mjs";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { chromium, webkit } from "playwright";

const browser = await (process.env.NUTBOOK_CAPTURE_BROWSER === "webkit" ? webkit : chromium).launch();
try {
  const page = await browser.newPage({ viewport: { width: 1080, height: 730 } });
  const errors = [];
  page.on("pageerror", e => errors.push(e.message));
  page.setDefaultTimeout(6000);
  await page.addInitScript(image => {
    const rows = [{id:"old",kind:"link",title:"旧网页标题",url:"https://example.com/article",x:60,y:80},
      {id:"failed",kind:"link",title:"example.invalid",url:"https://example.invalid/story",x:320,y:80}];
    window.__TAURI_INTERNALS__ = { transformCallback: () => 1, invoke: async (cmd, args) => {
      switch (cmd) {
        case "external_default_app_guide_status": return {done:true};
        case "nuts_list": return [{id:"topic",title:"阅读计划",status:"draft",source_name:"网页",board_id:"default"}];
        case "nuts_issue_context": return {task:{goal:"阅读"},rules:{name:"灵感白板",text:"",version:1},
          materials:[{...rows[0], body:rows[0].url}]};
        case "nuts_scene_catalog": return {scenes:[{id:"quick", name:"Quick", tasks:[]}]};
        case "nuts_board_config": return {scene:"quick", rules:{name:"灵感白板",text:"",version:1}};
        case "nuts_boards": return [{id:"default",name:"灵感白板"},{id:"other",name:"参考资料"}];
        case "nuts_board_cards": return args.boardId === "default" ? structuredClone(rows) : [];
        case "nuts_board_link": rows.push({id:"new",kind:"link",title:"example.org",url:args.text,x:580,y:80}); return "new";
        case "nuts_refresh_link_preview": {
          if (args.cardId === "failed") { window.failedAttempts = (window.failedAttempts || 0) + 1; throw Error("Offline"); }
          const preview = {page_title:"如何整理日常阅读素材",description:"从收藏、标注到写作，建立一套能持续使用的阅读习惯。",preview_image:image};
          const row = rows.find(r => r.id === args.cardId);
          Object.assign(row, preview, {title:row.custom_title || preview.page_title,preview_ready:true});
          return preview;
        }
        case "nuts_edit_link": {
          const row = rows.find(r => r.id === args.cardId);
          Object.assign(row, {custom_title:args.edit.title, title:args.edit.title || row.page_title || new URL(row.url).hostname,link_note:args.edit.note});
          return;
        }
        case "show_context_menu": window.menuRequest=args; return;
        case "open_external_url_command": window.opened=args.payload.url; return;
        case "list_items": return {items:[],total:0};
        default: return [];
      }
    }};
  }, "data:image/png;base64," + readFileSync("dist/assets/nuts/nut-icon-v7.png").toString("base64"));
  await page.goto(pathToFileURL(resolve("dist/index.html")).href);
  await page.keyboard.press("Control+n");
  await page.locator("#nutsBoardCancel").click();
  const toggle = page.locator("#nutsLinkLayout");
  const old = page.locator('.nuts-card[data-card-id="old"]');
  const dialog = page.locator("#nutsLinkDialog");
  const save = dialog.locator('button[type="submit"]');
  await old.locator("img").waitFor();
  await page.evaluate(() => {
    const data = new DataTransfer();
    data.setData("text/plain","https://example.org/post");
    document.dispatchEvent(new ClipboardEvent("paste",{clipboardData:data}));
  });
  await page.locator('.nuts-card[data-card-id="new"] img').waitFor();
  assert.equal(await old.getAttribute("data-layout"),"small");
  async function checkCorners(target, radius) {
    const paint = await target.evaluate(el => {
      const style = getComputedStyle(el);
      return {
        radius: style.borderRadius, shape: style.borderShape || "none",
        image: decodeURIComponent(style.borderImageSource), clip: style.clipPath,
      };
    });
    assert.equal(paint.radius, radius + "px");
    assert.equal(paint.clip, "none", "The frame must not clip focus rings or child tooltips");
    if (radius === 999 || radius === 0) {
      assert.equal(paint.shape, "none");
      assert.equal(paint.image, "none");
    } else if (paint.shape !== "none") {
      assert.equal(paint.shape.match(/curve to/g)?.length, 8);
    } else {
      assert.match(paint.image, /data:image\/svg\+xml/);
      assert.equal(paint.image.match(/C[0-9]/g)?.length, 8);
    }
    return paint;
  }
  await checkCorners(old, 9);
  await checkTabContour(page.locator('#nutsBoardList .nuts-board-tab[aria-current="page"]'), 6);
  await checkNestedCorner(page.locator("#nutsPan"), "#nutsViewTools");
  await checkNestedCorner(page.locator("#nutsSearchButton"), "#nutsSearchField");
  await page.locator("#nutsBoardRules").click();
  await checkCorners(page.locator("#nutsRulesDialog[open]"), 12);
  await page.keyboard.press("Escape");
  await page.locator("#nutsRulesDialog").waitFor({ state: "hidden" });
  const before = await old.boundingBox();
  const checkFeedback = async pattern => {
    const toast = page.locator(".toast.open");
    assert.match(await toast.innerText(), pattern);
    // Compare the painted geometry, not just the identical 16px SVG elements.
    const [folder, skills, layout] = await page.locator(
      "#nutsOpenBoardFolder svg, #nutsBoardSkills svg, #nutsLinkLayout svg"
    ).evaluateAll(icons => icons.map(svg => {
      const box = svg.getBBox();
      const stroke = parseFloat(getComputedStyle(svg).strokeWidth);
      const scale = svg.getBoundingClientRect().width / svg.viewBox.baseVal.width;
      return [(box.width + stroke) * scale, (box.height + stroke) * scale];
    }));
    for (const axis of [0, 1]) {
      assert.ok(layout[axis] <= Math.max(folder[axis], skills[axis]) + 0.1,
        "Layout icon exceeds adjacent icons: " + JSON.stringify({folder, skills, layout}));
    }
    const box = await toast.boundingBox();
    const viewport = await page.locator("#nutsBoardViewport").boundingBox();
    for (const [axis, size] of [["x","width"],["y","height"]]) {
      assert.ok(Math.abs(box[axis]+box[size]/2-viewport[axis]-viewport[size]/2)<1, "Center feedback in board on "+axis);
    }
    assert.equal(await toast.locator("button").count(), 0);
    assert.equal(await toast.evaluate(el => getComputedStyle(el).pointerEvents), "none");
    assert.equal(await toggle.getAttribute("aria-label"), await toggle.getAttribute("data-tooltip"));
    if (process.env.NUTS_LINK_SCREENSHOT) {
      await page.waitForFunction(() => getComputedStyle(document.querySelector(".toast.open")).opacity === "1");
      await page.screenshot({path:process.env.NUTS_LINK_SCREENSHOT + "." + (await toast.innerText()).split("：").at(-1) + ".png"});
    }
  };
  await toggle.click();
  await checkFeedback(/大图|Large/);
  assert.equal(await old.getAttribute("data-layout"),"large");
  assert.ok((await old.boundingBox()).height > before.height);
  await checkNestedCorner(old.locator(".nuts-link-cover"), ".nuts-card");
  assert.equal(await old.locator(".nuts-link-cover").evaluate(el => getComputedStyle(el).borderBottomLeftRadius), "0px");
  await old.click({button:"right"});
  await page.waitForFunction(() => window.menuRequest?.kind === "nuts-board-link-card");
  await page.evaluate(() => window.__NUTBOOK_CONTEXT_ACTION__(window.menuRequest.token,"nuts-link-layout"));
  const layouts = dialog.locator(".nuts-link-options button");
  await layouts.first().waitFor();
  await checkCorners(dialog, 20);
  await checkCorners(dialog.locator("textarea"), 6);
  await checkCorners(save, 999);
  const selectedLayout = await checkCorners(layouts.and(dialog.locator('[aria-pressed=true]')), 6);
  if (selectedLayout.shape === "none") assert.match(selectedLayout.image, /stroke="#5e5e63"/);
  assert.equal(await layouts.locator("svg").count(), 4);
  for (const option of await layouts.all()) {
    assert.equal(await option.textContent(), "");
    assert.ok(await option.getAttribute("aria-label"));
    assert.equal(await option.getAttribute("data-tooltip"), await option.getAttribute("aria-label"));
  }
  assert.equal(await dialog.locator('[value="large"] svg').innerHTML(), await toggle.locator("svg").innerHTML());
  await dialog.locator('[value="small"]').click();
  await save.click();
  await toggle.click();
  assert.equal(await old.getAttribute("data-layout"),"small");
  assert.equal(await page.locator('[data-card-id="new"] img').count(),0);
  await old.locator(".nuts-link-more").click();
  await dialog.locator("input").fill("我的阅读清单");
  await dialog.locator("textarea").fill("下次分享时用第三节的例子。");
  await save.click();
  assert.match(await old.innerText(),/第三节/);
  await old.click({button:"right"});
  await page.evaluate(() => window.__NUTBOOK_CONTEXT_ACTION__(window.menuRequest.token,"nuts-refresh-link"));
  await old.locator(".nuts-link-more").click();
  await dialog.locator("textarea").fill("丢弃");
  await page.keyboard.press("Escape");
  assert.match(await old.innerText(),/第三节/);
  await toggle.click();
  await toggle.click();
  await old.locator("strong").dblclick();
  assert.equal(await page.evaluate(()=>window.opened),"https://example.com/article");
  const failed = page.locator('.nuts-card[data-card-id="failed"]');
  const actions = failed.locator(".nuts-card-caption button");
  assert.deepEqual(await actions.evaluateAll(items => items.map(item => item.dataset.action)), ["retry", "more"],
    "Only one footer control should open the link editor");
  assert.equal(await failed.locator(".nuts-card-copy button").count(), 0);
  // Exercise every rendered action in these surfaces, including newly added icons.
  // User titles, URL tooltips, notes and input values must never be auto-translated.
  async function checkLocalizedActions(selector, locale) {
    const buttons = await page.locator(selector).evaluateAll(nodes => nodes.map(el => ({
      name: el.id || el.dataset.action || el.value || el.className,
      tip: el.dataset.tooltip, label: el.getAttribute("aria-label"),
    })));
    assert.ok(buttons.length > 0, selector);
    for (const {name, tip, label} of buttons) {
      assert.ok(tip && label === tip, name + " needs matching tooltip and accessible name");
      assert.equal(/\p{Script=Han}/u.test(tip), locale === "zh-CN", name + " stale tooltip: " + tip);
    }
  }
  const originalRetry = await actions.first().elementHandle();
  for (const [locale, labels] of [
    ["en-US", ["Reload link preview", "Edit link"]],
    ["zh-CN", ["重新获取链接预览", "编辑链接信息"]],
  ]) {
    await page.locator("#settingsButton").click();
    await page.locator('[data-open-settings-tab="preferences"]').click();
    await page.locator("#settingsLanguageSelect").selectOption(locale);
    await page.locator("#closeSettingsButton").click();
    assert.deepEqual(await actions.evaluateAll(items => items.map(item => item.dataset.tooltip)), labels);
    assert.deepEqual(await actions.evaluateAll(items => items.map(item => item.getAttribute("aria-label"))), labels);
    assert.equal(await originalRetry.evaluate(el => el.isConnected), true);
    assert.equal(await old.locator(".nuts-link-more").getAttribute("data-tooltip"), labels[1]);
    await checkLocalizedActions(".nuts-board-actions button:visible, #nutsBoard .nuts-card button:visible", locale);
    for (const button of await actions.all()) {
      await button.hover();
      assert.equal(await button.evaluate(el => getComputedStyle(el, "::after").content),
        JSON.stringify(await button.getAttribute("aria-label")));
    }
    await old.locator(".nuts-link-more").click();
    await checkLocalizedActions("#nutsLinkDialog .nuts-link-options button", locale);
    assert.equal(await dialog.locator("input").inputValue(), "我的阅读清单");
    assert.equal(await dialog.locator("textarea").inputValue(), "下次分享时用第三节的例子。");
    await page.keyboard.press("Escape");
    assert.match(await old.innerText(), /我的阅读清单/);
    assert.equal(await page.evaluate(() => window.failedAttempts), 1);
  }
  const boxes = await actions.evaluateAll(items => items.map(item => {
    const style = getComputedStyle(item);
    return { ...item.getBoundingClientRect().toJSON(), label:item.getAttribute("aria-label"),
      tip:item.dataset.tooltip, text:item.textContent, background:style.backgroundColor };
  }));
  assert.match(boxes[0].tip, /^(重新获取链接预览|Reload link preview)$/);
  for (const box of boxes) {
    assert.ok(box.label && box.label === box.tip && !box.text);
    assert.equal(box.background, "rgba(0, 0, 0, 0)");
    assert.equal(box.y, boxes[0].y);
  }
  assert.ok(boxes[0].right <= boxes[1].left);
  const selected = await failed.getAttribute("aria-pressed");
  if (process.env.NUTS_LINK_ACTIONS) {
    await page.waitForFunction(() => getComputedStyle(document.getElementById("nutsLinkToast")).opacity === "0");
    await failed.screenshot({path:process.env.NUTS_LINK_ACTIONS});
  }
  for (const action of await actions.all()) {
    assert.equal(await action.evaluate(el => el.closest("[title]")?.title), "");
    await action.hover();
    assert.ok(await action.evaluate(el => getComputedStyle(el,"::after").content.includes(el.dataset.tooltip)));
  }
  await actions.first().focus();
  await page.keyboard.press("Enter");
  await page.waitForFunction(() => window.failedAttempts === 2);
  assert.equal(await dialog.isVisible(), false);
  assert.equal(await failed.getAttribute("aria-pressed"), selected);
  await actions.last().click();
  assert.equal(await failed.getAttribute("aria-pressed"), selected);
  if (process.env.NUTS_LINK_DIALOG) {
    await page.mouse.move(0, 0);
    await dialog.screenshot({path:process.env.NUTS_LINK_DIALOG});
  }
  await dialog.locator("textarea").fill("稍后阅读");
  await save.click();
  await page.locator('.nuts-board-tab[data-board-id="other"]').click();
  await old.waitFor({state:"detached"});
  assert.match(await toggle.getAttribute("aria-label"),/小图|Small/);
  await page.locator('.nuts-board-tab[data-board-id="default"]').click();
  await old.waitFor();
  assert.match(await old.innerText(),/第三节/);
  assert.equal(await old.getAttribute("data-layout"),"small");
  assert.equal(await page.locator('.nuts-card[data-card-id="new"]').getAttribute("data-layout"),"large");
  await toggle.click();
  await checkFeedback(/纯文字|Text/);
  await page.setViewportSize({width:1440,height:920});
  await checkFeedback(/纯文字|Text/);
  await toggle.click();
  await checkFeedback(/小图|Small/);
  await toggle.click();
  await checkFeedback(/大图|Large/);
  assert.equal(await page.locator('.nuts-card[data-card-id="new"]').getAttribute("data-layout"),"large");
  if (process.env.NUTS_LINK_SCREENSHOT) {
    await page.waitForFunction(() => !document.querySelector(".toast.open"));
    await page.screenshot({path:process.env.NUTS_LINK_SCREENSHOT});
  }
  await page.locator("#nutsManageIssues").click();
  await page.locator('[data-nuts-issue="topic"]').click();
  const row = page.locator(".nuts-material-link-row").filter({hasText:"我的阅读清单"});
  await row.locator("[data-nuts-link-edit]").click();
  assert.match(await dialog.locator("textarea").inputValue(),/第三节/);
  await dialog.locator("textarea").fill("来自议题的说明");
  await save.click();
  await row.getByText("来自议题的说明").first().waitFor();
  await page.locator("#nutsEntry").click();
  await old.getByText("来自议题的说明").waitFor();
  assert.deepEqual(errors,[]);
  console.log("NUTS link cards passed");
} finally { await browser.close(); }
