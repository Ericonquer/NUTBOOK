import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import vm from 'node:vm';

const html = readFileSync('dist/index.html', 'utf8');
const start = html.indexOf('      let desktopReviewsReady = false;');
const end = html.indexOf('      async function openNutsIssue(id)', start);
assert.ok(start >= 0 && end > start);
const review = html.slice(start, end);
const issueId = 'f142b536-ee37-40aa-bff9-7c65ec130459';
const request = {id:`nuts:${issueId}:2`, issueId, version: 2};

async function run({runtimeId, ready = true, choice, saved = false, sourceMode = 'markdown', allowSwitch = true, actualVersion = 2, queued = request, alreadyReviewing = false, retryExplicitly = false, changedWhileSaving = false}) {
  const calls = [];
  const previous = {
    id: 'source', item: {fileName: 'editing.md'}, preview: {fileType: sourceMode, raw: 'baseline'},
    draft: 'unsaved text', markdownBaseline: 'baseline', isDirty: true
  };
  let onReviewClosed;
  let dequeues = 0;
  const reviewDialog = {
    open: alreadyReviewing,
    addEventListener: (event, handler) => {
      assert.equal(event, 'close');
      onReviewClosed = handler;
    }
  };
  let active = previous;
  const notifications = Array.isArray(queued) && queued.length ? [...queued] : [queued];
  let clearedIntents = 0;
  const context = vm.createContext({
    window: {},
    htmlRuntimeViewStateSurfaceToken: () => 42,
    document: {getElementById: () => reviewDialog},
    nutsCopy: text => text,
    showToast: text => calls.push(['toast', text]),
    showDesktopToast: text => calls.push(['toast', text]),
    normalizeError: String,
    markdownToHtml() {},
    wireNutsMarkdownExport() {},
    loadNutsIssues() {},
    convergePendingMarkdownTitle: () => true,
    captureActiveMarkdownDraft() {},
    isMarkdownTabDirty: tab => tab.isDirty,
    confirmMarkdownUnsavedClose: async () => { calls.push(['confirm']); return choice; },
    saveMarkdownTab: async tab => {
      calls.push(['save']);
      if (saved && !changedWhileSaving) tab.isDirty = false;
      return saved;
    },
    destroyMarkdownEditorSession: id => calls.push(['discard', id]),
    activateNutsTab: async (issue, _management, _candidate, _note, draft) => {
      if (!allowSwitch) return;
      active = { id: draft.runtime_id ?? `nuts:review:${issue.id}:${draft.version}`, nutsIssueId: issue.id,
        nutsReview: { issue, draft }, viewState: { surfaceToken: ready ? 42 : 41 } };
      calls.push(['review', issue.id, draft.version]);
      reviewDialog.open = true;
    },
    getActiveTab: () => active,
    invoke: async (command, args) => {
      if (command === 'desktop_review_next') {
        dequeues += 1;
        return notifications.shift() ?? null;
      }
      if (command === 'desktop_review_clear_intents') {
        clearedIntents += notifications.splice(0).length;
        return true;
      }
      if (command === 'nuts_list') return [{id: issueId, status: 'review', latest_version: actualVersion}];
      if (command === 'nuts_drafts') return [{version: actualVersion, runtime_id: runtimeId, markdown: '# Draft'}];
      if (command === 'desktop_review_opened') calls.push(['read', args.id]);
      else assert.fail(command);
    }
  });
  await vm.runInContext(review + '; desktopReviewsReady = true; window.__NUTBOOK_DESKTOP_REVIEWS__();', context);
  const dequeuesWithDialogOpen = dequeues;
  if (alreadyReviewing) {
    reviewDialog.open = false;
    assert.equal(typeof onReviewClosed, 'function');
    await onReviewClosed();
  }
  if (retryExplicitly) {
    await vm.runInContext("window.__NUTBOOK_DESKTOP_REVIEWS__()", context);
    assert.equal(dequeues, 2, 'the watcher wakeup observes a cleared queue');
    notifications.push(request);
    await vm.runInContext("window.__NUTBOOK_DESKTOP_REVIEWS__()", context);
  }
  return {calls, previous, dialogOpened: reviewDialog.open, remainedEditing: active === previous, dequeuesWithDialogOpen, clearedIntents};
}

const continued = await run({choice:'continue'});
assert.deepEqual(continued.calls, [['confirm']]);
assert.equal(continued.previous.draft, 'unsaved text');
assert.equal(continued.remainedEditing, true);
const failedSave = await run({choice:'save', saved:false});
assert.deepEqual(failedSave.calls,[['confirm'],['save']]);
assert.equal(failedSave.remainedEditing, true);
const discarded = await run({choice:'discard'});
assert.deepEqual(discarded.calls, [['confirm'],['discard','source'],['review',issueId,2],['read',request.id]]);
assert.equal(discarded.previous.draft, 'baseline');
const saved = await run({choice:'save', saved:true});
assert.deepEqual(saved.calls,[['confirm'],['save'],['review',issueId,2],['read',request.id]]);
const keptHtml = await run({sourceMode:'html-runtime',allowSwitch:false});
assert.deepEqual(keptHtml.calls, []);
assert.equal(keptHtml.remainedEditing, true);
const outdated = await run({actualVersion:3});
assert.equal(outdated.dialogOpened,false);
assert.equal(outdated.calls[0][0],'toast');
assert.deepEqual(outdated.calls.slice(1), [['read', request.id]]);
const htmlOpened = await run({sourceMode:'html-runtime', runtimeId:-7});
assert.deepEqual(htmlOpened.calls, [['review',issueId,2],['read',request.id]]);
const htmlPending = await run({sourceMode:'html-runtime', runtimeId:-7, ready:false});
assert.deepEqual(htmlPending.calls, [['review',issueId,2]]);
const htmlCancelled = await run({sourceMode:'html-runtime', runtimeId:-7, allowSwitch:false});
assert.deepEqual(htmlCancelled.calls, []);
const malformed = await run({queued: []});
assert.equal(malformed.dequeuesWithDialogOpen, 1);
assert.deepEqual(malformed.calls, []);
const queuedWhileReviewing = await run({alreadyReviewing: true, choice: 'save', saved: true});
assert.equal(queuedWhileReviewing.dequeuesWithDialogOpen, 0);
assert.deepEqual(queuedWhileReviewing.calls, [['confirm'],['save'],['review',issueId,2],['read',request.id]]);
const secondRequest = {...request, id: 'second-notification'};
const consecutive = [request, secondRequest];
for (const choice of ['continue', 'save']) {
  const stopped = await run({choice, queued: consecutive});
  assert.equal(stopped.clearedIntents, 1);
  assert.equal(stopped.dequeuesWithDialogOpen, 1);
  assert.equal(stopped.remainedEditing, true);
  assert.deepEqual(stopped.calls, choice === 'save' ? [['confirm'], ['save']] : [['confirm']]);
}
const changedDuringSave = await run({choice: 'save', saved: true, changedWhileSaving: true, queued: consecutive});
assert.equal(changedDuringSave.clearedIntents, 1);
assert.equal(changedDuringSave.remainedEditing, true);
assert.deepEqual(changedDuringSave.calls, [['confirm'], ['save']]);
const retry = await run({choice: 'continue', queued: consecutive, retryExplicitly: true});
assert.deepEqual(retry.calls, [['confirm'], ['confirm']]);
console.log('Review notification regression passed: unsaved edits, cancellation of queued clicks, explicit retry and stale drafts.');

const revisionOpen = html.slice(html.indexOf('      window.__NUTBOOK_OPEN_REVISED_DOCUMENT__'),
  html.indexOf('      function renderDocumentMoreMenu()'));
const revisionRequest = {id:'revision-sample', itemId:42, review:false};

async function openRevision({fileType = 'html-runtime', opened = 'markdown', review = false, alreadyOpen = false, failPanel = false} = {}) {
  const calls = [];
  let tab = {id: alreadyOpen ? 42 : 17, preview: {fileType}};
  const context = vm.createContext({
    window: {},
    getActiveTab: () => tab,
    openItem: async itemId => {
      calls.push(['navigate', itemId]);
      if (opened) tab = {id: itemId, preview: {fileType: opened}};
    },
    documentRevisions: () => ({panel: async target => {
      calls.push(['panel', target.id]);
      if (failPanel) throw new Error('panel failed');
    }}),
    invoke: async (command, request) => {
      assert.equal(command, 'desktop_revision_opened');
      calls.push(['read', request.id, request.itemId]);
    },
    setStatus: error => calls.push(['error', error]),
    normalizeError: error => error.message,
  });
  vm.runInContext(revisionOpen, context);
  await context.window.__NUTBOOK_OPEN_REVISED_DOCUMENT__({...revisionRequest, review});
  return calls;
}

const readRevision = ['read', revisionRequest.id, revisionRequest.itemId];
for (const fileType of ['html-runtime', 'html-runtime-external', 'markdown']) {
  assert.deepEqual(await openRevision({fileType}), [['navigate', 42], readRevision]);
}
assert.deepEqual(await openRevision({opened:null}), [['navigate', 42]]);
assert.deepEqual(await openRevision({opened:'markdown-loading'}), [['navigate', 42]]);
assert.deepEqual(await openRevision({fileType:'markdown', alreadyOpen:true}), [readRevision]);
assert.deepEqual(await openRevision({review:true}), [['navigate',42], ['panel',42], readRevision]);
assert.deepEqual(await openRevision({review:true, failPanel:true}), [['navigate',42], ['panel',42], ['error','panel failed']]);
console.log('Revision notification navigation and acknowledgement checks passed.');
