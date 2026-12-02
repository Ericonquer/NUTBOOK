import assert from 'node:assert/strict';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { chromium } from 'playwright';
const browser = await chromium.launch();
try {
  const page = await browser.newPage({ viewport: { width: 1100, height: 800 } });
  page.setDefaultTimeout(10000);
  const errors = []; page.on('pageerror', error => errors.push(error.message));
  await page.addInitScript(() => {
    const key = 'nuts-reassignment-fixture';
    window.issues = JSON.parse(localStorage.getItem(key) || 'null') || ['alpha','beta'].map(id => ({id,title:`虚构验收 ${id}`,status:'open',source_name:'sample.md',board_id:'default',latest_version:1,result_version:null,agent_provider:'codex'}));
    window.saveIssues = () => localStorage.setItem(key, JSON.stringify(window.issues));
    window.saveIssues(); window.agentCalls = []; window.connected = {codex:true,workbuddy:true};
    window.__TAURI__ = {event:{listen:async(name,listener)=>{ if(name==='nuts-agent-progress')window.listener=listener;return ()=>{}; }}};
    window.__TAURI_INTERNALS__ = {transformCallback:()=>1,invoke:async(cmd,args)=>{
      switch(cmd) {
        case 'external_default_app_guide_status': return {done:true};
        case 'nuts_scene_catalog': return {scenes:[{id:'quick',tasks:[]}]};
        case 'nuts_board_config': return {scene:'quick',rules:{name:'随手记'}};
        case 'nuts_boards': return [{id:'default',name:'随手记'}];
        case 'nuts_list': return structuredClone(window.issues);
        case 'nuts_issue_context': return {task:{goal:'整理虚构资料'},rules:{name:'随手记',text:'',version:1},materials:[]};
        case 'nuts_agent_status': return {available:true,connected:window.connected[args.provider],active_issue:null};
        case 'nuts_agent_dispatch': {
          window.agentCalls.push(args);
          window.listener({payload:{issue_id:args.issueId,event:{type:'stage',stage:'working'}}});
          return new Promise((done,fail)=>{
            window.finishAgent=()=>{
              const issue=window.issues.find(i=>i.id===args.issueId);
              issue.status='review';issue.latest_version+=1;issue.agent_provider=args.provider;window.saveIssues();done(issue.latest_version);
            };
            window.failAgent=fail;
          });
        }
        case 'nuts_agent_cancel': window.failAgent(Error('Task cancelled'));return;
        case 'nuts_drafts': return [{version:window.issues.find(i=>i.id===args.issueId)?.latest_version||1,markdown:'# 虚构验收结果'}];
        case 'list_items': return {items:[],total:0};
        default: return [];
      }
    }};
  });
  const url=pathToFileURL(resolve('dist/index.html')).href;
  const openIssue = async id => {
    await page.keyboard.press('Control+n');
    await page.locator('#nutsBoardInput').waitFor({state:'visible'});
    await page.locator('#nutsBoardCancel').click();
    await page.locator('#nutsManageIssues').click();
    await page.locator(`[data-nuts-issue="${id}"]`).click();
  };
  await page.goto(url); await openIssue('alpha');
  const reassign=page.getByRole('button',{name:'重新指派',exact:true});
  const codex=page.getByRole('button',{name:'继续交给 Codex',exact:true});
  await codex.waitFor(); await reassign.waitFor();
  assert.equal(await codex.getAttribute('aria-haspopup'),null);
  assert.equal(await reassign.locator('svg').count(),1);
  assert.equal(await reassign.getAttribute('data-tooltip'),'重新指派');
  await page.mouse.move(0,0);
  assert.equal(await reassign.evaluate(n=>getComputedStyle(n).backgroundColor),'rgba(0, 0, 0, 0)');
  const toolbar=page.locator('#nutsIssues [data-issue-id="alpha"] .nuts-issue-toolbar');
  const height=await toolbar.evaluate(n=>n.getBoundingClientRect().height);
  await codex.click();
  await page.getByRole('button',{name:'取消 Codex 任务',exact:true}).waitFor();
  assert.equal(await page.locator('.nuts-agent-picker').count(),0);
  assert.equal(await reassign.count(),0); // hidden while the task runs
  assert.equal(await toolbar.evaluate(n=>n.getBoundingClientRect().height),height);
  assert.equal(await page.evaluate(()=>window.agentCalls[0].provider),'codex');
  await page.getByRole('button',{name:'取消 Codex 任务',exact:true}).click();
  await codex.waitFor(); await reassign.waitFor();
  // An unavailable previous provider must not switch or silently open a picker.
  await page.evaluate(()=>window.connected.codex=false);
  await codex.click();
  await page.locator('#nutsIssueMessage').filter({hasText:'Codex 不可用'}).waitFor();
  assert.equal(await page.evaluate(()=>window.agentCalls.length),1);
  assert.equal(await page.locator('.nuts-agent-picker').count(),0);
  await page.evaluate(()=>window.connected.codex=true);
  // Failed reassignment keeps the successful old provider.
  await reassign.click(); await page.getByRole('menuitem',{name:'交给 WorkBuddy',exact:true}).click();
  await page.getByRole('button',{name:'取消 WorkBuddy 任务',exact:true}).waitFor();
  await page.evaluate(()=>window.failAgent(Error('test failure')));
  await codex.waitFor(); await reassign.waitFor();
  await reassign.click(); await page.getByRole('menuitem',{name:'交给 WorkBuddy',exact:true}).click();
  await page.getByRole('button',{name:'取消 WorkBuddy 任务',exact:true}).waitFor();
  await page.evaluate(()=>window.finishAgent());
  await page.getByText('WorkBuddy 已交回第 2 版，请审阅。',{exact:true}).waitFor();
  // Native review queues a revision; reload verifies routing comes from the stored issue.
  await page.evaluate(()=>{window.issues.find(i=>i.id==='alpha').status='open';window.saveIssues();});
  await page.reload(); await openIssue('alpha');
  const workbuddy=page.getByRole('button',{name:'继续交给 WorkBuddy',exact:true});
  await workbuddy.waitFor(); await reassign.waitFor();
  for(const width of [560,1100]) {
    await page.setViewportSize({width,height:800});
    const box=await reassign.boundingBox(); assert.ok(box.x>=0&&box.x+box.width<=width);
    await reassign.focus(); await page.keyboard.press('Tab'); await page.keyboard.press('Shift+Tab');
    assert.equal(await reassign.evaluate(n=>getComputedStyle(n,'::after').visibility),'visible');
  }
  await page.locator('#nutsIssuePage').screenshot({path:'/tmp/nutbook-agent-reassignment.png'});
  await workbuddy.click();
  await page.getByRole('button',{name:'取消 WorkBuddy 任务',exact:true}).waitFor();
  assert.equal(await page.locator('.nuts-agent-picker').count(),0);
  await page.getByRole('button',{name:'取消 WorkBuddy 任务',exact:true}).click();
  await workbuddy.waitFor();
  await page.reload(); await openIssue('beta');
  await codex.waitFor(); // per-issue default was not changed by alpha
  await page.evaluate(()=>localStorage.setItem('nutbook.language','en-US'));
  await page.reload(); await openIssue('alpha');
  await page.getByRole('button',{name:'Continue with WorkBuddy',exact:true}).waitFor();
  await page.getByRole('button',{name:'Reassign task',exact:true}).waitFor();
  assert.deepEqual(errors,[]);
  console.log('Reassignment passed: one-click continuation, explicit switch, unavailable/cancel/failure guards, per-issue persistence/reload, SVG/tooltip, narrow/wide and English (mock native storage).');
} finally {await browser.close();}
