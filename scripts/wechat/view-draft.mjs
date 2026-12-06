/** Open a verified draft in the publishing browser without running a delivery adapter. */
import {titleSelector} from './delivery.mjs';

const titleSelectors = {
 wechat: titleSelector,
 weibo: 'textarea',
 x: '[data-testid="composer"]'
};

function draftKey(platform, address) {
 try {
  const url = new URL(address);
  if (url.protocol !== 'https:' || url.port || url.username || url.password) return null;
  let id;
  if (platform === 'wechat' && url.hostname === 'mp.weixin.qq.com' && url.pathname === '/cgi-bin/appmsg') {
   id = url.searchParams.get('appmsgid');
  } else if (platform === 'weibo' && url.hostname === 'card.weibo.com' && url.pathname === '/article/v5/editor') {
   id = /^#\/draft\/(\d+)$/.exec(url.hash)?.[1];
  } else if (platform === 'x' && url.hostname === 'x.com') {
   id = /^\/compose\/articles\/edit\/(\d+)$/.exec(url.pathname)?.[1];
  }
  return /^[1-9]\d*$/.test(id || '') ? id : null;
 } catch { return null; }
}

export async function showVerifiedDraft(session, platform, journal) {
 if (journal?.stage !== 'verified') throw Error('VIEW_UNAVAILABLE');
 const expected = draftKey(platform, journal.editUrl);
 if (!expected || !session.context) throw Error('VIEW_UNAVAILABLE');
 const matches = page => draftKey(platform, page.url()) === expected;
 let editor = session.context.pages().find(matches);
 if (!editor) {
  editor = await session.context.newPage();
  try {
   const target = new URL(journal.editUrl);
   if (platform === 'wechat') {
    await editor.goto('https://mp.weixin.qq.com/', {waitUntil:'domcontentloaded'});
    const home = new URL(editor.url());
    const token = home.searchParams.get('token');
    if (home.origin !== 'https://mp.weixin.qq.com' || home.pathname !== '/cgi-bin/home' || !token) {
     throw Error('VIEW_LOGIN_EXPIRED');
    }
    target.searchParams.set('token', token);
   }
   await editor.goto(target.href, {waitUntil:'domcontentloaded'});
   if (!matches(editor)) throw Error('VIEW_WRONG_DRAFT');
   await editor.locator(titleSelectors[platform]).first().waitFor({timeout:15000});
  } catch (error) {
   await editor.close().catch(()=>{});
   throw error;
  }
 }
 const shown = await session.show(editor);
 if (!shown || !matches(shown)) throw Error('VIEW_WRONG_DRAFT');
 await shown.locator(titleSelectors[platform]).first().waitFor({timeout:15000});
}
