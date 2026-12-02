import assert from 'node:assert/strict';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { chromium } from 'playwright';
const browser = await chromium.launch();
try {
  const page = await browser.newPage({ viewport: { width: 1100, height: 800 } });
  page.setDefaultTimeout(10000);
  const errors = [];
  page.on('pageerror', error => errors.push(error.message));
  await page.addInitScript(() => {
    localStorage.setItem('nutbook.agentIntegrationGuideShown','1');
    window.testCalls = []; window.connected = false; window.codexConnected = false; window.failDetect = false;
    window.statuses = ['openclaw','hermes','claude-code','codex','workbuddy'].map(agentId => ({agentId,displayName:({'claude-code':'Claude Code',codex:'Codex',workbuddy:'WorkBuddy',hermes:'Hermes',openclaw:'OpenClaw'})[agentId],agentDetected:agentId!=='hermes',packageStatus:agentId==='codex'?'outdated':'missing',runtimeStatus:'unverified',cliStatus:'compatible'}));
    window.__TAURI__ = { event: { listen: async () => () => {} } };
    window.__TAURI_INTERNALS__ = { transformCallback: () => 1, invoke: async (cmd,args) => {
      switch(cmd) {
        case 'external_default_app_guide_status': return {done:true};
        case 'list_items': return {items:[],total:0};
        case 'get_nbskill_agent_status': if(window.failDetect) throw Error('test detection failure'); return window.statuses;
        case 'install_nbskill_agents': case 'repair_nbskill_agents': case 'remove_nbskill_agents': {
          window.testCalls.push({cmd,args});
          for (const id of args.payload.agentIds) Object.assign(window.statuses.find(s=>s.agentId===id),{packageStatus:cmd==='remove_nbskill_agents'?'missing':'compatible',runtimeStatus:'verified'});
          return args.payload.agentIds.map(agentId=>({agentId,status:'ok'}));
        }
        case 'nuts_agent_status': return {available:true,connected:args?.provider==='codex'?window.codexConnected:window.connected,active_issue:null};
        case 'nuts_agent_connect': if(args?.provider==='codex'){window.codexConnected=true;return;} window.testCalls.push({cmd}); if(window.deferLogin) return new Promise((done,fail)=>{window.loginDone=done;window.loginFail=fail;}); window.connected=true; return;
        case 'nuts_agent_cancel': window.loginFail(Error('Cancelled')); return;
        case 'nuts_agent_disconnect': if(args?.provider==='codex'){window.codexConnected=false;return;} window.testCalls.push({cmd}); window.connected=false; return;
        default: return [];
      }
    }};
  });
  await page.goto(pathToFileURL(resolve('dist/index.html')).href);
  await page.locator('#settingsButton').click();
  await page.getByRole('button',{name:'Agent 接入',exact:true}).click();
  const agent = id => page.locator(`[data-nbskill-agent-id="${id}"]`);
  const primary = page.locator('#settingsRefreshNbskillStatusButton');
  const repair = page.locator('#settingsCopyNbskillPromptButton');
  const connect = page.locator('#nutsAgentConnect');
  const status = page.locator('#nutsAgentConnectionStatus');
  await page.locator('#settingsAgentName').filter({hasText:/^Codex$/}).waitFor();
  assert.deepEqual(await page.locator('[data-nbskill-agent-id]').evaluateAll(nodes=>nodes.map(node=>node.dataset.nbskillAgentId)),['codex','workbuddy','claude-code','openclaw','hermes']);
  await page.locator('#settingsNbskillEnhancementHint').focus();
  await page.keyboard.press('Enter');
  assert.deepEqual(await page.locator('[data-agent-help] h4').allTextContents(),['产物接入','任务执行']);
  assert.equal(await page.locator('[data-agent-help="execution"] p').textContent(),'让 Agent 执行议题任务，结果回到 NUTBOOK 审阅。');
  await page.keyboard.press('Escape');
  assert.equal(await page.locator('#settingsNbskillEnhancementHint').evaluate(n=>n===document.activeElement),true);
  assert.equal(await repair.isEnabled(),true);
  await repair.click();
  await page.locator('#settingsAgentArtifactStatus').filter({hasText:/^已启用$/}).waitFor();
  assert.equal(await repair.isDisabled(),true);
  await page.locator('#settingsNbskillEnhancementHint').click();
  assert.equal(await page.locator('[data-agent-help]').count(),2);
  assert.equal(await page.locator('[data-agent-integration-copy]').count(),0);
  assert.equal(await page.locator('#agentIntegrationHelpTitle').textContent(),'Agent 接入说明');
  assert.equal(await page.locator('.agent-integration-help-card .confirm-actions').count(),0);
  assert.equal(await page.locator('[data-agent-help] > svg').count(),2);
  await page.locator('.agent-integration-help-card').screenshot({path:'/tmp/nutbook-agent-help-compact.png'});
  const closeBox = await page.locator('[data-agent-integration-close]').boundingBox();
  const helpBox = await page.locator('.agent-integration-help-card').boundingBox();
  assert.ok(helpBox.x+helpBox.width-closeBox.x-closeBox.width<=22);
  await page.keyboard.press('Tab');
  assert.equal(await page.locator('[data-agent-integration-close]').evaluate(n=>n===document.activeElement),true);
  await page.locator('[data-agent-integration-close]').click();
  await primary.click();
  await page.locator('#confirmScrim [data-confirm-cancel]').click();
  assert.equal(await page.locator('#settingsAgentArtifactStatus').textContent(),'已启用');
  await primary.click(); await page.locator('#confirmScrim [data-confirm-ok]').click();
  await page.locator('#settingsAgentArtifactStatus').filter({hasText:/^未启用$/}).waitFor();
  await primary.click();
  await page.locator('#settingsAgentArtifactStatus').filter({hasText:/^已启用$/}).waitFor();
  const calls = await page.evaluate(()=>window.testCalls.filter(c=>c.args));
  assert.deepEqual(calls.map(c=>[c.cmd,c.args.payload.agentIds]),[['repair_nbskill_agents',['codex']],['remove_nbskill_agents',['codex']],['install_nbskill_agents',['codex']]]);
  await agent('hermes').click(); assert.equal(await primary.isDisabled(),true);
  assert.equal(await connect.isDisabled(),true); assert.equal(await status.textContent(),'尚未接入');
  await agent('codex').focus(); await page.keyboard.press('ArrowDown');
  assert.equal(await agent('workbuddy').getAttribute('aria-checked'),'true');
  assert.equal(await page.locator('#settingsTabAgents').getAttribute('aria-selected'),'true');
  await connect.click(); await status.filter({hasText:/^已连接$/}).waitFor();
  await connect.click(); await page.locator('#confirmScrim [data-confirm-ok]').click();
  await status.filter({hasText:/^未连接$/}).waitFor();
  await connect.click(); await status.filter({hasText:/^已连接$/}).waitFor();
  await page.locator('#nutsAgentReconnect').click();
  await status.filter({hasText:/^已连接$/}).waitFor();
  // Login continues across Agent selection; its progress must not overwrite another Agent.
  await page.evaluate(()=>window.deferLogin=true);
  await page.locator('#nutsAgentReconnect').click();
  await agent('codex').click(); await status.filter({hasText:/^未连接$/}).waitFor();
  await page.evaluate(()=>window.loginDone());
  await agent('workbuddy').click(); await status.filter({hasText:/^已连接$/}).waitFor();
  await page.locator('#nutsAgentReconnect').click();
  await connect.click();
  await status.filter({hasText:/^已取消连接操作$/}).waitFor();
  assert.equal(await connect.getAttribute('aria-label'),'断开 WorkBuddy');
  // Explicitly no unrelated right-click menu on the settings content.
  assert.equal(await page.locator('#settingsAgentsSection').evaluate(node=>!node.dispatchEvent(new MouseEvent('contextmenu',{bubbles:true,cancelable:true}))),true);
  // Tooltip uses a body-level surface, complete viewport bounds, and no absolute pseudo bubble.
  for (const width of [560,1100,1440]) {
    await page.setViewportSize({width,height:800});
    await agent('hermes').hover();
    const tip = page.locator('#agentSettingsTooltip');
    await tip.waitFor({state:'visible'});
    if(width===1100) await page.screenshot({path:'/tmp/nutbook-agent-settings-tooltip.png'});
    const box=await tip.boundingBox(); assert.ok(box.x>=0 && box.x+box.width<=width && box.y>=0 && box.y+box.height<=800);
    assert.equal(await tip.evaluate(n=>n.parentElement===document.body),true);
    assert.equal(await agent('hermes').evaluate(n=>getComputedStyle(n,'::after').display),'none');
    await primary.focus();
    await agent('workbuddy').click(); await connect.focus();
    await page.mouse.move(0,0);
    assert.equal(await connect.evaluate(n=>getComputedStyle(n).backgroundColor),'rgba(0, 0, 0, 0)');
    const card=await page.locator('.agent-settings-detail').evaluate(n=>({bg:getComputedStyle(n).backgroundColor,radius:getComputedStyle(n).borderRadius}));
    assert.notEqual(card.bg,'rgba(0, 0, 0, 0)'); assert.equal(card.radius,'14px');
  }
  await page.locator('#settingsTabSkills').click();
  assert.equal(await page.locator('#settingsSkillsSection #nutsAgentConnect').count(),0);
  assert.equal(await page.locator('#settingsProjectArtifactsSubsection').isVisible(),true);
  await page.locator('#settingsArtifactTabSkills').click();
  assert.equal(await page.locator('#settingsSkillArtifactsSubsection').isVisible(),true);
  await page.locator('#settingsTabAgents').click();
  await page.evaluate(()=>{window.failDetect=true;window.dispatchEvent(new Event('focus'));});
  await page.locator('#settingsNbskillInstallFeedback').filter({hasText:'检测失败'}).waitFor();
  assert.equal(await primary.isDisabled(),true);
  await page.locator('#closeSettingsButton').click();
  assert.equal(await page.locator('#agentSettingsTooltip').evaluate(n=>n.hidden),true);
  await page.evaluate(()=>localStorage.setItem('nutbook.language','en-US'));
  await page.emulateMedia({colorScheme:'dark',reducedMotion:'reduce'});
  await page.reload();
  await page.locator('#settingsButton').click();
  await page.getByRole('button',{name:'Agent',exact:true}).click();
  await page.locator('#settingsTabAgents').filter({hasText:/^Agent$/}).waitFor();
  await page.locator('[data-nbskill-agent-id="workbuddy"]').click();
  await page.locator('#nutsAgentConnect').focus();
  await page.locator('#agentSettingsTooltip').waitFor({state:'visible'});
  assert.equal(await page.locator('#agentSettingsTooltip').textContent(),'Connect WorkBuddy');
  await page.locator('#closeSettingsButton').click();
  // The HTML runtime's settings surface boots the same formal panel directly.
  await page.addInitScript(()=>{window.__NUTBOOK_SETTINGS_OVERLAY__=true;window.__NUTBOOK_SETTINGS_OVERLAY_TAB__='agents';window.__NUTBOOK_SETTINGS_OVERLAY_MODE__='panel';});
  await page.reload();
  await page.locator('#settingsAgentsSection').waitFor({state:'visible'});
  await page.locator('#settingsAgentName').filter({hasText:/^Codex$/}).waitFor();
  assert.equal(await page.locator('[data-host-settings-tab="agents"] .menu-option-label').textContent(),'Agent');
  assert.deepEqual(errors,[]);
  console.log('Agent settings passed: selected scope, enable/repair/remove, connect/disconnect/reconnect, selection during login, stale guards, keyboard, tooltip bounds, discovery preserved (mock native storage).');
} finally { await browser.close(); }
