import assert from 'node:assert/strict';
import {showVerifiedDraft} from './wechat/view-draft.mjs';

const wechat = 'https://mp.weixin.qq.com';
const target = wechat + '/cgi-bin/appmsg?action=edit&appmsgid=42';
const journal = {stage: 'verified', editUrl: target};

function page(initial, navigate = (url => url)) {
  let url = initial;
  const visits = [];
  return {
    visits,
    url: () => url,
    async goto(address) { visits.push(address); url = navigate(address); },
    locator(selector) {
      assert.ok(selector);
      return {first: () => ({waitFor: async () => {}})};
    },
    async close() {}
  };
}

const current = page(target + '&token=local-live-session');
const another = page(target.replace('42', '43'));
await showVerifiedDraft({
  context: {
    pages: () => [current, another],
    newPage: async () => assert.fail('should reuse the verified live draft')
  },
  async show(editor) { assert.equal(editor, current); return editor; }
}, 'wechat', journal);
assert.deepEqual(current.visits, []);

const fresh = page('about:blank', address => address === wechat + '/'
  ? wechat + '/cgi-bin/home?token=fresh-test-token'
  : address);
await showVerifiedDraft({
  context: {pages: () => [], newPage: async () => fresh},
  async show(editor) { assert.equal(editor, fresh); return editor; }
}, 'wechat', journal);
assert.equal(new URL(fresh.url()).searchParams.get('token'), 'fresh-test-token');
assert.equal(new URL(fresh.url()).searchParams.get('appmsgid'), '42');
assert.equal(journal.editUrl, target);

await assert.rejects(showVerifiedDraft({
  context: {pages: () => [current]},
  async show() { return another; }
}, 'wechat', journal), /VIEW_WRONG_DRAFT/);
await assert.rejects(showVerifiedDraft({
  context: {pages: () => [], newPage: async () => page('about:blank')},
  show: async () => assert.fail('expired session must not acknowledge a successful view')
}, 'wechat', journal), /VIEW_LOGIN_EXPIRED/);
await assert.rejects(showVerifiedDraft({}, 'wechat', {...journal, stage: 'editing'}), /VIEW_UNAVAILABLE/);
console.log('Verified draft view preserves the existing session, obtains a fresh token on restart, and rejects stale login or a mismatched target.');
