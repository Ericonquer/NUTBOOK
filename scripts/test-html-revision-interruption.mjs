import assert from "node:assert/strict";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { chromium } from "playwright";

const browser = await chromium.launch();
try {
  const page = await browser.newPage();
  await page.goto(pathToFileURL(resolve("dist/index.html")).href);
  await page.waitForFunction(() => typeof NutbookRevisions?.create === "function");
  await page.evaluate(async () => {
    document.querySelector(".main-shell").classList.remove("home-mode");
    document.querySelector(".viewer-pane").style.display = "grid";
    const tab = { id: 42, item: { filePath: "/samples/ordinary.html" }, preview: { fileType: "html-runtime" } };
    window.attempts = [];
    window.feedback = [];
    window.markerScripts = [];
    const events = new Map();
    window.progress = stage => events.get("document-revision-progress")({ payload: { itemId: tab.id, stage } });
    localStorage.setItem("nutbook.document-revision./samples/ordinary.html", JSON.stringify({
      returned: true, // An earlier build left a completed round gate in storage.
      notes: [{ target: { kind: "whole", id: "saved-note" }, text: "Make the picture green.", color: "yellow" }],
    }));
    const controller = NutbookRevisions.create({
      active: () => tab, english: () => true, syncHtml: async () => {},
      listen: async (event, handler) => { events.set(event, handler); },
      error: error => error.message,
      feedback: (_, message) => feedback.push(message),
      refresh: async (_, result) => { window.written = result.body; },
      invoke: async (command, args) => {
        if (command === "eval_html_runtime_script_command") markerScripts.push(args.script);
        if (command === "pending_document_revision") return { candidate: null, interrupted: true };
        if (command === "dispatch_document_revision") {
          attempts.push(args.annotations);
          if (attempts.length === 3) return "ready";
          return new Promise((_, reject) => { window.failRevision = reject; });
        }
        if (command === "cancel_html_document_revision") window.failRevision(new Error("Task cancelled"));
        if (command === "apply_document_revision") return { body: "<svg><circle fill='green'/></svg>" };
      },
    });
    window.resyncMarkers = () => controller.syncHtmlMarkers(tab.id);
    await controller.panel(tab);
  });

  const pane = page.locator(".document-revision-pane");
  await pane.getByText(/interrupted when the app restarted/).waitFor();
  assert.equal(await pane.getByText("Make the picture green.").count(), 1);
  const dispatch = async () => {
    await pane.locator(".nuts-picker-trigger").click();
    await page.getByRole("option", { name: "Codex" }).click();
    await pane.getByRole("button", { name: "Dispatch 1" }).click();
  };

  await dispatch();
  await pane.getByText("Preparing materials and starting Codex…").waitFor();
  await page.waitForFunction(() => typeof window.failRevision === "function");
  await page.evaluate(() => progress("reconnecting"));
  await pane.getByText("Reconnecting to the model service…").waitFor();
  await pane.getByRole("button", { name: "Cancel revision" }).click();
  await pane.getByText(/The revision was cancelled/).waitFor();
  assert.deepEqual(await page.evaluate(() => feedback), []);
  await dispatch();
  await page.waitForFunction(() => attempts.length === 2);
  await page.evaluate(() => window.failRevision(new Error("HTML_REVISION_TIMED_OUT")));
  await pane.getByText(/did not return a draft within 10 minutes/).waitFor();
  assert.equal(await pane.getByText("Make the picture green.").count(), 1);
  await dispatch();
  await page.waitForFunction(() => window.written?.includes("green"));
  assert.deepEqual(await page.evaluate(() => attempts.map(notes => notes[0].text)), Array(3).fill("Make the picture green."));
  await pane.locator(".review-round-notice").waitFor({ state: "hidden" });
  assert.equal(await pane.getByRole("button", { name: "Open new version" }).count(), 0);
  assert.equal(await pane.locator("li").count(), 0);
  assert.equal(await pane.getByRole("button", { name: "Whole document" }).isEnabled(), true);
  await page.evaluate(() => {
    markerScripts.length = 0;
    resyncMarkers();
  });
  assert.match(await page.evaluate(() => markerScripts.at(-1)), /,\[\],true,true\]\)/);
  await pane.getByRole("button", { name: "Whole document" }).click();
  assert.equal(await pane.locator("textarea").isVisible(), true);
  console.log("HTML revision restart, progress, cancellation, timeout and retry passed with mocked Agent IPC.");
} finally {
  await browser.close();
}
