import assert from "node:assert/strict";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { chromium } from "playwright";

const browser = await chromium.launch();
try {
  const page = await browser.newPage();
  await page.goto(pathToFileURL(resolve("dist/index.html")).href);
  await page.evaluate(() => {
    document.getElementById("nutsWorkspace").hidden = false;
    const dialog = document.getElementById("nutsReviewDialog");
    dialog.querySelector("h2").textContent = "课堂反馈卡 · 审阅";
    dialog.querySelector("article").textContent = "验收正文。".repeat(1000);
    dialog.querySelector("footer button").textContent = "提交并开放修订";
    dialog.showModal();
  });
  for (const width of [560, 1100, 1440]) {
    await page.setViewportSize({ width, height: 800 });
    const positions = [];
    for (const [left, exportText] of [["", ""], ["有 3 条批注待提交", ""], ["", "已导出到 /Users/example/长路径/验收稿件.md"], ["提交失败，请重试。".repeat(25), "导出失败，请重新选择文件夹。".repeat(15)]]) {
      const geometry = await page.evaluate(([left, exportText]) => {
        const footer = document.querySelector("#nutsReviewDialog footer");
        const [status, exported] = footer.querySelectorAll('[role="status"]');
        status.textContent = left; exported.textContent = exportText;
        const parent = footer.getBoundingClientRect();
        const button = footer.querySelector("button").getBoundingClientRect();
        return { rightInset: parent.right - button.right, bottomInset: parent.bottom - button.bottom, overflow: footer.scrollWidth - footer.clientWidth };
      }, [left, exportText]);
      positions.push(geometry);
      assert.ok(Math.abs(geometry.rightInset - 18) < 1, JSON.stringify({ width, geometry }));
      assert.ok(Math.abs(geometry.bottomInset - 12) < 1, JSON.stringify({ width, geometry }));
      assert.ok(geometry.overflow <= 1, JSON.stringify({ width, geometry }));
    }
    console.log(JSON.stringify({ width, positions }));
  }
  // Exercise the actual review controller after changing the footer structure.
  await page.evaluate(async () => {
    document.getElementById("nutsReviewDialog").close();
    window.failQueue = true;
    await window.openNutbookNutsReview({
      invoke: async command => {
        if (command === "nuts_queue_review" && window.failQueue) throw new Error("测试提交失败");
        return [];
      },
      copy: chinese => chinese,
      markdownToHtml: () => "<p>虚构课堂反馈卡验收正文。</p>",
      wireExport: (button, status) => { button.onclick = () => { status.textContent = "测试导出反馈"; }; },
      issueId: "footer-test", version: 1, markdown: "虚构课堂反馈卡验收正文。",
      canEdit: true, pointerOpened: false, onQueued: () => { window.queued = true; },
    });
  });
  const dialog = page.locator("#nutsReviewDialog");
  const submit = dialog.locator("footer > button");
  assert.equal(await submit.isDisabled(), true);
  const whole = dialog.getByRole("button", { name: "整篇意见" });
  assert.equal(await whole.getAttribute("title"), null);
  await whole.hover();
  await page.waitForFunction(() => {
    const tip = window.__nutbookChipTipController.floatingTip;
    return tip?.textContent === "整篇意见" && tip.style.opacity === "1";
  });
  await whole.click();
  for (const width of [560, 1100, 1440]) {
    await page.setViewportSize({ width, height: 800 });
    const spacing = await dialog.locator("form").evaluate(form => {
      const input = form.querySelector("textarea");
      const [save, cancel] = form.querySelectorAll("button");
      input.focus();
      const field = input.getBoundingClientRect(), first = save.getBoundingClientRect(), second = cancel.getBoundingClientRect();
      const css = getComputedStyle(input);
      return { vertical: first.top - field.bottom, horizontal: second.left - first.right,
        ring: parseFloat(css.outlineWidth) + parseFloat(css.outlineOffset),
        focused: input === document.activeElement, outlineStyle: css.outlineStyle,
        radius: parseFloat(css.borderTopLeftRadius), shadow: css.boxShadow };
    });
    assert.equal(spacing.focused, true);
    assert.equal(spacing.outlineStyle, "none");
    assert.ok(spacing.radius > 0);
    assert.ok(spacing.shadow.includes("inset"));
    assert.ok(spacing.vertical > spacing.ring + 2, JSON.stringify({ width, spacing }));
    assert.ok(spacing.horizontal >= 8, JSON.stringify({ width, spacing }));
  }
  await dialog.locator("textarea").fill("请补充一个课堂使用边界。");
  await dialog.locator('form button[type="submit"]').click();
  await dialog.locator(".nuts-review-tools button").nth(2).click();
  await dialog.getByText("测试导出反馈", { exact: true }).waitFor();
  await submit.click();
  await dialog.getByText(/测试提交失败/).waitFor();
  assert.equal(await submit.isDisabled(), false);
  await page.evaluate(() => { window.failQueue = false; });
  await submit.click();
  assert.equal(await page.evaluate(() => window.queued), true);
  assert.equal(await dialog.evaluate(node => node.open), false);
  console.log("Review controller passed: export feedback, submit failure/retry, and close");
} finally { await browser.close(); }
