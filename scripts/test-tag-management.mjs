import assert from 'node:assert/strict';
import {chromium} from 'playwright';
import {pathToFileURL} from 'node:url';
const browser=await chromium.launch({headless:true});
try{
 const page=await browser.newPage({viewport:{width:1280,height:900}}),errors=[];
 page.on('pageerror',e=>errors.push(e.message));
 await page.goto(pathToFileURL(`${process.cwd()}/dist/index.html`).href,{waitUntil:'domcontentloaded'});
 await page.waitForFunction(()=>typeof renderItems==='function'&&!appState.isBooting);
 await page.evaluate(async()=>{
  mockData.tags=[{id:1,name:'客户'},{id:2,name:'可复用'},{id:3,name:'备选'}];const base=mockData.items[0];
  mockData.items=[1,2,3].map(id=>({...base,id,fileName:`文件${id}.md`,fileType:'markdown',tags:id===1?[mockData.tags[0]]:[]}));
  appState.browseMode='all';appState.appliedSearch='';appState.activeTagFilterIds=[];appState.untaggedFilter=false;
  window.writes=[];const original=invoke;
  invoke=async(command,args={})=>{if(['update_tag','delete_tag','merge_tags','batch_tags'].includes(command)){writes.push({command,args});if(window.failNextTagWrite){window.failNextTagWrite=false;throw new Error('write failure canary');}}return original(command,args);};
  appState.tabs=[{id:1,item:structuredClone(mockData.items[0]),detail:{tags:structuredClone(mockData.items[0].tags)},markdownDirty:true,bodySentinel:{text:'未保存正文'}}];window.bodyReference=appState.tabs[0].bodySentinel;
  await loadTags();await loadItems();await refreshTagDiscovery();
 });
 await page.evaluate(()=>openSettingsTab('tags'));
 const management=page.locator('#settingsTagList');
 assert.equal(await management.locator('.tag-management-row').count(),3);assert.equal(await management.locator('.tag-management-name').first().textContent(),'客户');assert.ok(await management.locator('.tag-management-row').first().evaluate(n=>n.getBoundingClientRect().height)<=32,'Management capsules remain compact');await management.screenshot({path:'/tmp/nutbook-tag-capsules.png'});
 const row=name=>management.locator('.tag-management-row').filter({has:page.locator('.tag-management-name',{hasText:name})});
 const hold=await row('客户').locator('.tag-management-name').boundingBox();await page.mouse.move(hold.x+hold.width/2,hold.y+hold.height/2);await page.mouse.down();await page.waitForTimeout(650);await page.mouse.up();
 await management.getByRole('textbox',{name:'标签名称'}).fill('新客户');
 await management.getByRole('textbox',{name:'标签名称'}).press('Escape');
 assert.equal(await page.evaluate(()=>writes.length),0,'Cancel makes no write');
 await row('客户').locator('.tag-management-name').focus();await page.keyboard.press('F2');
 await management.getByRole('textbox',{name:'标签名称'}).fill('  新客户  ');
 await page.evaluate(()=>window.failNextTagWrite=true);
 await management.getByRole('textbox',{name:'标签名称'}).press('Enter');
 await management.getByRole('alert').filter({hasText:'write failure canary'}).waitFor();
 assert.equal(await management.getByRole('textbox',{name:'标签名称'}).inputValue(),'  新客户  ','Failure retains draft');
 await management.getByRole('textbox',{name:'标签名称'}).press('Enter');
 await row('新客户').waitFor();
 assert.equal(await page.evaluate(()=>appState.tabs[0].item.tags[0].name),'新客户');
 assert.equal(await page.evaluate(()=>appState.tabs[0].bodySentinel===bodyReference&&appState.tabs[0].markdownDirty),true,'Metadata sync preserves body state');
 await row('新客户').locator('.tag-management-name').click();assert.equal(await management.locator('.tag-management-keep').count(),0);await row('可复用').locator('.tag-management-name').click();assert.equal(await row('新客户').locator('.tag-management-keep').textContent(),'✓');assert.equal(await management.locator('.tag-management-keep').count(),1);await management.getByRole('button',{name:'合并到 新客户',exact:true}).click();
 assert.equal(await management.getByRole('combobox').count(),0);assert.match(await management.locator('.tag-management-merge-summary').textContent(),/并入「新客户」/);
 await management.screenshot({path:'/tmp/nutbook-tag-management.png'});
 await management.getByRole('button',{name:'确认合并',exact:true}).click();
 await page.waitForFunction(()=>!appState.tags.some(t=>t.id===2));
 assert.equal(await page.evaluate(()=>mockData.items[0].tags[0].id),1);
 await row('备选').getByRole('button',{name:'删除标签',exact:true}).click();
 assert.match(await management.locator('.tag-management-editor .tag-management-hint').textContent(),/0 个文件/);
 await management.getByRole('button',{name:'取消',exact:true}).click();
 assert.equal(await page.evaluate(()=>mockData.tags.some(t=>t.id===3)),true);
 await page.evaluate(()=>closeSettingsPanel());
 const files = page.locator('[data-open-trigger]');
 await files.first().click({modifiers:['Meta']});
 await files.nth(2).click({modifiers:['Shift']});
 assert.equal(await page.locator('[data-batch-file]:checked').count(),3);
 await files.nth(1).click({modifiers:['Meta']});
 assert.equal(await page.locator('[data-batch-file]:checked').count(),2);
 await page.evaluate(async()=>{
   const original=invoke;
   window.restoreInvoke=()=>{invoke=original;};
   window.sent=[];
   invoke=async(cmd,args)=> {
     if(cmd==='nuts_send_file'){sent.push(args);return String(args.itemId);}
     if(cmd==='nuts_boards')return [{id:'demo',name:'Demo'}];
     if(cmd==='nuts_board_cards')return [{x:20,y:20}];
     return original(cmd,args);
   };
 });
 const sendBoard=page.locator('[data-batch-control="send-board"]');
 await sendBoard.click();
 const boardOption=page.getByRole('menuitem',{name:'Demo',exact:true});
 await boardOption.waitFor();
 await page.keyboard.press('Escape');
 assert(await sendBoard.evaluate(button=>document.activeElement===button));
 await sendBoard.press('ArrowDown');
 await boardOption.press('Enter');
 await page.waitForFunction(()=>sent.length===2&&!appState.tagBatchBusy);
 const sent=await page.evaluate(()=>{restoreInvoke();return window.sent;});
 assert.notEqual(sent[0].x,sent[1].x);
 assert(sent.every(file=>file.boardId==='demo'));
 await page.keyboard.press('Escape');
 assert.equal(await page.locator('[data-batch-file]').count(),0);
 // Selection is explicit. Only first two files are changed; third is never selected.
 if(await page.locator('#tagDiscoveryToggle').getAttribute('aria-expanded')==='false')await page.locator('#tagDiscoveryToggle').click();
 await page.getByRole('button',{name:'选择文件',exact:true}).click();
 await page.locator('[data-batch-file="1"]').check();await page.locator('[data-batch-file="2"]').check();
 const batchStyle=await page.locator('#tagBatchArea').evaluate(node=>({
  border:getComputedStyle(node).borderTopWidth,
  radius:getComputedStyle(node).borderTopLeftRadius,
  buttons:[...node.querySelectorAll('.tag-batch-controls button')].map(button=>[
   button.offsetHeight,getComputedStyle(button).borderTopLeftRadius
  ])
 }));
 assert.deepEqual(batchStyle,{border:'1px',radius:'8px',buttons:Array(4).fill([26,'6px'])});
 assert.deepEqual(await page.locator('#tagBatchArea button').allTextContents(),['添加标签','移除标签','发送到白板 ▾','退出选择']);
 assert.equal(await page.locator('#tagBatchArea button.button-secondary').count(),4);
 assert.equal(await page.locator('[data-batch-control="send-board"]').getAttribute('aria-haspopup'),'menu');
 await page.locator('#tagBatchArea').getByRole('button',{name:'添加标签',exact:true}).click();
 const intentAboveCount=await page.locator('.tag-batch-summary').evaluate(node=>{
  const intent=node.querySelector('.tag-batch-intent').getBoundingClientRect();
  const count=node.querySelector('.tag-batch-count').getBoundingClientRect();
  return intent.left===count.left && intent.bottom<=count.top;
 });
 assert.equal(intentAboveCount,true);
 const batchDivider=page.locator('.tag-batch-summary');
 assert.equal(await batchDivider.evaluate(node=>getComputedStyle(node).borderInlineEndWidth),'1px');
 await page.locator('#tagBatchArea').getByRole('button',{name:'备选',exact:true}).click();
 assert.match(await page.locator('.tag-batch-count').textContent(),/已选择 2 个文件/);
 assert.equal(await page.locator('.tag-batch-options input').count(),0);
 assert.deepEqual(await page.locator('.tag-batch-chip').first().evaluate(node=>[
  node.offsetHeight,getComputedStyle(node).borderTopLeftRadius
 ]),[24,'999px']);
 await page.locator('#tagBatchArea').getByRole('button',{name:'新客户',exact:true}).click();
 assert.equal(await page.locator('#tagBatchArea').getByRole('button',{name:'确认（2）',exact:true}).isEnabled(),true);
 assert.equal(await page.locator('#tagBatchArea [data-tooltip], #tagBatchArea [title], #tagBatchArea [role="tooltip"]').count(),0);
 async function assertBatchMatchesCards() {
  await page.waitForFunction(()=>{
   const bar=document.getElementById('tagBatchArea').getBoundingClientRect();
   const cards=[...document.querySelectorAll('#itemList > .item-card')].map(card=>card.getBoundingClientRect());
   const row=cards.filter(card=>Math.abs(card.top-cards[0].top)<1);
   return Math.abs(bar.left-row[0].left)<1 && Math.abs(bar.right-row.at(-1).right)<1;
  }, null, {timeout:3000});
 }
 await assertBatchMatchesCards();
 await page.setViewportSize({width:640,height:900});
 await assertBatchMatchesCards();
 assert.equal(await batchDivider.evaluate(node=>getComputedStyle(node).borderInlineEndWidth),'0px');
 await page.setViewportSize({width:1280,height:900});
 await assertBatchMatchesCards();
 await page.screenshot({path:'/tmp/nutbook-tag-batch.png'});
 assert.equal(await page.locator('#tagBatchArea').getByRole('button',{name:'新客户',exact:true}).evaluate(node=>node===document.activeElement),true);
 const batchArea=page.locator('#tagBatchArea');
 await batchArea.getByRole('button',{name:'新客户',exact:true}).press('Escape');
 assert.equal(await page.locator('#tagBatchArea').getByRole('button',{name:'添加标签',exact:true}).evaluate(node=>node===document.activeElement),true);
 assert.equal(await page.evaluate(()=>mockData.items[1].tags.length),0);
 await page.locator('#tagBatchArea').getByRole('button',{name:'添加标签',exact:true}).click();
 await page.locator('#tagBatchArea').getByRole('button',{name:'备选',exact:true}).click();
 await page.locator('#tagBatchArea').getByRole('button',{name:'新客户',exact:true}).click();
 await page.evaluate(()=>window.failNextTagWrite=true);
 await page.locator('#tagBatchArea').getByRole('button',{name:'确认（2）',exact:true}).click();
 await page.locator('#tagBatchArea').getByRole('alert').filter({hasText:'write failure canary'}).waitFor();
 assert.equal(await page.locator('#tagBatchArea').getByRole('button',{name:'备选',exact:true}).getAttribute('aria-pressed'),'true');
 assert.deepEqual(await page.evaluate(()=>[...appState.tagBatchSelected]),[1,2]);
 await page.locator('#tagBatchArea').getByRole('button',{name:'确认（2）',exact:true}).click();
 await page.waitForFunction(()=>!appState.tagBatchBusy&&mockData.items[1].tags.length===2);
 assert.deepEqual(await page.evaluate(()=>mockData.items.map(i=>i.tags.map(t=>t.id))),[[1,3],[3,1],[]]);
 await page.locator('#tagBatchArea').getByRole('button',{name:'移除标签',exact:true}).click();
 await page.locator('#tagBatchArea').getByRole('button',{name:'新客户',exact:true}).click();
 await page.locator('#tagBatchArea').getByRole('button',{name:'确认',exact:true}).click();
 await page.waitForFunction(()=>!appState.tagBatchBusy&&mockData.items[0].tags.length===1);
 assert.deepEqual(await page.evaluate(()=>mockData.items.map(i=>i.tags.map(t=>t.id))),[[3],[3],[]]);
 await page.locator('#tagBatchArea').getByRole('button',{name:'退出选择',exact:true}).click();
 assert.equal(await page.locator('[data-batch-file]').count(),0);
 await page.locator('#viewModeButtonHome').click();
 const rows = page.locator('#inspectorRows [data-inspector-item]');
 await rows.first().click({modifiers:['Meta']});
 await rows.nth(2).click({modifiers:['Shift']});
 assert.equal(await page.locator('#inspectorRows [data-batch-file]:checked').count(),3);
 await page.keyboard.press('Escape');
 await page.getByRole('button',{name:'选择文件',exact:true}).click();
 await page.locator('#inspectorRows [data-batch-file="2"]').check();
 assert.deepEqual(await page.evaluate(()=>[...appState.tagBatchSelected]),[2]);
 await page.locator('#tagBatchArea').getByRole('button',{name:'退出选择',exact:true}).click();
 await page.locator('#viewModeButtonHome').click();

 await page.evaluate(async()=>{mockData.tags.push({id:4,name:'合并甲'},{id:5,name:'合并乙'});await loadTags();});
 await page.evaluate(()=>openSettingsTab('tags'));
 for(const name of ['新客户','合并甲','合并乙'])await row(name).locator('.tag-management-name').click();
 await management.getByRole('button',{name:'合并到 新客户',exact:true}).click();
 const mergeWritesBefore=await page.evaluate(()=>writes.filter(w=>w.command==='merge_tags').length);
 await management.getByRole('button',{name:'确认合并',exact:true}).click();
 await page.waitForFunction(()=>!appState.tags.some(t=>t.id===4||t.id===5));
 const mergeWrites=await page.evaluate(()=>writes.filter(w=>w.command==='merge_tags'));
 assert.equal(mergeWrites.length,mergeWritesBefore+1,'All sources use one command');
 assert.deepEqual(mergeWrites.at(-1).args,{sourceIds:[4,5],targetId:1});
 for(const command of ['merge_tags','batch_tags'])assert.deepEqual(await page.evaluate(c=>commandVariants(c,{sourceIds:[4,5],targetId:1}),command),[{payload:{sourceIds:[4,5],targetId:1}}]);
 assert.deepEqual(errors,[]);
 console.log('Tag management and batch browser regression passed (not native acceptance).');
}finally{await browser.close();}
