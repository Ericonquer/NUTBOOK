import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';

const html = readFileSync('dist/index.html', 'utf8');
const start = html.indexOf('      function canShowDesktopToast()');
const end = html.indexOf('      function showToast(', start);
assert.ok(start >= 0 && end > start);
const presentation = html.slice(start, end);
const exportRenderer = html.slice(html.indexOf('      function renderMarkdownExportDialogV2()'),
  html.indexOf('        els.exportScrim.querySelector("[data-export-split-cancel]")'));
const exportOpenStart = html.indexOf('      async function openMarkdownExportDialog()');
const exportOpen = html.slice(exportOpenStart, html.indexOf('      async function exportActiveMarkdownHtml()', exportOpenStart));
assert.ok(exportRenderer.includes('data-export-submit') && exportOpen.includes('renderMarkdownExportDialog()'));
assert.doesNotMatch(exportRenderer, /data-enable-system-notifications|data-open-notification-settings|notificationPermissionFeedback/);
assert.doesNotMatch(exportOpen, /desktop_notification_offer/);
const runtime = html.match(/      function isRuntimeHostTab\(tab\) \{[\s\S]*?\n      \}/)?.[0];
assert.ok(runtime);
const summaryStart = html.indexOf("      let startupReviewSummaryInFlight");
const summaryEnd = html.indexOf("      window.__NUTBOOK_DESKTOP_REVIEWS__", summaryStart);
assert.ok(summaryStart >= 0 && summaryEnd > summaryStart);
const reviewSummary = html.slice(summaryStart, summaryEnd);

function fixture(initialFileType, { fullscreen = false, initialDrainComplete = true } = {}) {
  const calls = [];
  const frames = [];
  let type = initialFileType;
  const button = { isConnected: true, getClientRects: () => [{}] };
  const toast = {
    firstChild: null,
    classList: { contains: name => name === 'open' && toast.firstChild !== null },
    querySelector: () => button,
  };
  const coordinator = { initialDrainComplete, draining: !initialDrainComplete };
  const context = vm.createContext({
    window: { requestAnimationFrame: callback => frames.push(callback) },
    document: { visibilityState: 'visible' },
    els: {
      toast,
      appShell: { classList: { contains: name => fullscreen && name === 'runtime-focus-mode' } },
    },
    getActiveTab: () => ({ preview: { fileType: type } }),
    t: key => key,
    nutsCopy: text => text,
    externalOpenCoordinator: coordinator,
    showToast: (text, options) => {
      calls.push(['toast', text, options.action?.label]);
      toast.firstChild = { text };
      return toast;
    },
    invoke: async (command, args) => {
      calls.push([command, args?.id ?? args?.count]);
      return true;
    },
  });
  vm.runInContext(runtime + presentation + reviewSummary, context);
  return {
    message: () => context.window.__NUTBOOK_DESKTOP_MESSAGE__({ id: 'result', message: 'PDF exported' }),
    offer: () => context.window.__NUTBOOK_DESKTOP_PERMISSION_OFFER__(),
    summary: count => context.window.__NUTBOOK_DESKTOP_REVIEW_SUMMARY__(count),
    finishInitialOpen: () => {
      coordinator.initialDrainComplete = true;
      coordinator.draining = false;
    },
    runFrames: () => Promise.all(frames.splice(0).map(frame => frame())),
    switchTo: newType => { type = newType; },
    calls,
  };
}

for (const type of ['html', 'html-runtime', 'html-runtime-external']) {
  const html = fixture(type);
  html.offer();
  await html.runFrames();
  html.message();
  assert.deepEqual(html.calls, [['deliver_desktop_notification_in_system', 'result']]);
}
const fullscreen = fixture('markdown', { fullscreen: true });
fullscreen.message();
assert.deepEqual(fullscreen.calls, [['deliver_desktop_notification_in_system', 'result']]);

const markdown = fixture('markdown');
markdown.offer();
await markdown.runFrames();
markdown.message();
assert.deepEqual(markdown.calls, [
  ['toast', 'markdown.notificationOffer', 'markdown.enableSystemNotifications'],
  ['desktop_notification_offer_shown', undefined],
  ['toast', 'PDF exported', 'markdown.openDesktopMessage'],
]);

const switched = fixture('markdown');
switched.offer();
switched.switchTo('html-runtime');
await switched.runFrames();
assert.equal(switched.calls.some(([command]) => command === 'desktop_notification_offer_shown'), false);
const coldStart = fixture(undefined, { initialDrainComplete: false });
coldStart.summary(4);
await coldStart.runFrames();
assert.deepEqual(coldStart.calls, [], 'wait for the initial external file to open');

coldStart.switchTo('html-runtime-external');
coldStart.finishInitialOpen();
coldStart.summary(4);
await coldStart.runFrames();
assert.deepEqual(coldStart.calls, [], 'HTML refuses the toast and keeps the full count');

coldStart.switchTo(undefined);
coldStart.summary(4);
coldStart.summary(4);
await coldStart.runFrames();
coldStart.summary(4);
assert.deepEqual(coldStart.calls, [
  ['toast', '有 4 份 NUTS 稿件待审', undefined],
  ['desktop_review_summary_shown', 4],
], 'return to the library presents and acknowledges the summary once');

const interrupted = fixture('markdown');
interrupted.summary(2);
interrupted.message();
await interrupted.runFrames();
assert.equal(interrupted.calls.some(([event]) => event === 'desktop_review_summary_shown'), false);
interrupted.summary(2);
await interrupted.runFrames();
assert.deepEqual(interrupted.calls.at(-1), ['desktop_review_summary_shown', 2]);
console.log('Desktop notification presentation passed: HTML routing, permission offers, and deferred startup review summary.');
