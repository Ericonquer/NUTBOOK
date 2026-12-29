import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { chromium } from 'playwright';
import vm from 'node:vm';
// Exercise the actual host bridge: returning to the reader must not restore
// its suspended pre-save EditorView or stale raw content.
const host = readFileSync('dist/index.html','utf8');
const sourceSaved = host.match(/sourceSaved: (async saved => \{[\s\S]*?\n              \}),/)[1];
const readerTab = {id:1, preview:{raw:'old'}, detail:{}, draft:'old', isDirty:false};
const readerCalls = [];
const readerContext = { tab:readerTab, destroyMarkdownEditorSession:id=>readerCalls.push(id), loadItems:async()=>{}, appState:{items:[{id:1,fileName:'new.md'}]}, renderTabs:()=>readerCalls.push('tabs') };
await vm.runInNewContext(`(${sourceSaved})`,readerContext)({source:'new',saved:{renderedHtml:'<p>new</p>',fileHash:'new-hash',modifiedAt:'now'}});
assert.equal(readerTab.preview.raw,'new');
assert.equal(readerTab.draft,'new');
assert.equal(readerTab.markdownBaseline,'new');
assert.equal(readerTab.detail.fileHash,'new-hash');
assert.equal(readerTab.isDirty,false);
assert.deepEqual(readerCalls,[1,'tabs']);
const browser = await chromium.launch({ headless: true });
try {
  const page = await browser.newPage({ viewport: { width: 1200, height: 900 } });
  async function copyBodyFor(platform){
    const tab=page.getByRole('tab',{name:{wechat:'WeChat',x:'X Articles',weibo:'Weibo Articles'}[platform],exact:true});
    if(await tab.getAttribute('aria-selected')!=='true')await tab.click();
    await page.locator(`.formatting-preview [data-copy-platform="${platform}"]`).click();
  }
  const uncheckedRequests = [];
  page.on('request', request => { if (request.url().startsWith('https://example.com/')) uncheckedRequests.push(request.url()); });
  await page.setContent('<div id="viewer" style="height:700px"></div>');
  // Include the actual host cascade: the reading editor is hidden by default.
  const hostStyles = [...readFileSync('dist/index.html', 'utf8').matchAll(/<style[^>]*>([\s\S]*?)<\/style>/g)].map(match => match[1]).join('\n');
  await page.addStyleTag({ content: hostStyles });
  await page.addStyleTag({ content: readFileSync('dist/markdown-formatting.css', 'utf8') });
  await page.addScriptTag({ content: readFileSync('dist/i18n.js', 'utf8') });
  await page.addScriptTag({ content: readFileSync('dist/markdown-formatting.js', 'utf8') });
  await page.evaluate(() => {
    window.nutbookNutsAgent = {
      providers: [{value:'codex',label:'Codex'},{value:'workbuddy',label:'WorkBuddy'}],
      defaultProvider: () => 'codex',
      selectProvider: (_, select) => select('workbuddy')
    };
    window.fixture = { saved: null, revision: null, calls: [], choice: 'continue', destroyed: 0, restored: 0, value: 'original' };
    window.bridge = {
      language: () => fixture.language || 'en-US', copyText: async value => { fixture.xText = value; }, activeId: () => 1, container: document.querySelector('#viewer'),
      suspend() {}, restore() { fixture.restored++; }, error: e => e.message || String(e), resolveImage: src => src,
      confirm: async () => fixture.choice,
      chooseSave: async ({leaving}) => leaving ? (fixture.choice === 'save' ? 'overwrite' : fixture.choice) : 'overwrite',
      editor: async () => ({ create: async options => {
        const input = document.createElement('textarea'); input.value = options.markdown;
        input.setAttribute('data-fixture-editor', ''); options.root.append(input);
        input.addEventListener('input', () => { fixture.value = input.value; options.onChange(input.value); });
        fixture.input = input;
        return { getMarkdown: () => input.value, destroy: () => { fixture.destroyed++; }, focus: () => input.focus() };
      } }),
      invoke: async (command, args) => {
        fixture.calls.push(command);
        if (command === 'load_formatting_draft') return { draft: structuredClone(fixture.saved), revision: fixture.revision, source: tab.preview.raw };
        if (command === 'commit_formatting_markdown') {
          if (fixture.failCommit) throw new Error('EDIT_CONFLICT');
          if (fixture.cancelCopy) return null;
          if (args.saveCopy) { fixture.copy = args.markdown; return {overwritten:false}; }
          if (args.expectedSource !== tab.preview.raw) throw new Error('EDIT_CONFLICT');
          // Model portable imported-image serialization performed by the backend.
          let source = args.markdown;
          for (const [src,data] of Object.entries(args.assets)) if (src.startsWith('nutbook-image-')) source = source.split(src).join(data);
          tab.preview.raw = source;
          fixture.committed = source;
          return {overwritten:true,source};
        }
        if (command === 'render_formatting_markdown' && args.markdown === 'alignment fixture') return '<h1>Heading</h1><div align="center"><p><em>Centered caption</em></p></div>';
        if (command === 'render_formatting_markdown') return args.markdown.includes('missing') ? '<p>text</p><img src="missing.png">' : '<h1>Heading</h1>'+Array.from({length:70}, (_,i)=>`<p>Paragraph ${i} ${args.markdown}</p>`).join('');
        if (command === 'validate_formatting_image_data') return null;
        if (command === 'read_formatting_image') throw new Error('missing');
        if (command === 'save_formatting_draft') {
          if (fixture.failSave) throw new Error('EDIT_CONFLICT');
          fixture.saved = structuredClone(args.draft); fixture.revision = 'revision-1';
          if (fixture.pauseSave) await new Promise(resolve => { fixture.resolveSave = resolve; });
          return fixture.revision;
        }
        throw new Error(command);
      }
    };
    window.tab = { id:1, item:{fileName:'acceptance.md'}, preview:{raw:'original'} };
  });
  await page.evaluate(() => NutbookFormatting.open(bridge, tab));
  const input = page.locator('[data-fixture-editor]');
  assert.equal(await page.locator('.formatting-editor').isVisible(), true, 'host styles must not hide publishing editor');
  await input.fill('alignment fixture');
  await page.waitForFunction(() => document.querySelector('.formatting-preview p[align="center"]'));
  assert.equal(await page.locator('.formatting-preview p[align="center"]').evaluate(n => getComputedStyle(n).textAlign), 'center');
  assert.equal(await page.locator('.formatting-preview p[align="center"] em').textContent(), 'Centered caption');
  assert.equal(await page.locator('.formatting-preview').innerText().then(v => v.includes('<div')), false);
  await input.fill('edited');
  await page.waitForTimeout(300);
  await page.evaluate(() => { document.querySelector('.formatting-preview').scrollTop = 800; });
  await input.fill('edited twice');
  await page.waitForTimeout(300);
  assert.equal(await page.evaluate(() => document.querySelector('.formatting-preview').scrollTop), 800, 'preview updates retain scroll position');
  assert.equal(await page.evaluate(() => fixture.destroyed), 0, 'typing never remounts the editor');
  await page.getByRole('tab', { name:'Original', exact:true }).click();
  await page.waitForFunction(() => document.querySelector('.formatting-original h1'));
  assert.equal(await page.locator('.formatting-original [contenteditable=true]').count(), 0);
  assert.equal(await page.getByRole('tab', { name:'Original', exact:true }).getAttribute('aria-selected'), 'true');
  await page.getByRole('tab', { name:'Publishing draft', exact:true }).click();
  assert.equal(await input.inputValue(), 'edited twice');
  await page.evaluate(() => { fixture.failSave = true; });
  assert.equal(await page.evaluate(() => NutbookFormatting.save()), false);
  assert.equal(await input.inputValue(), 'edited twice');
  await page.evaluate(() => { fixture.failSave = false; fixture.pauseSave = true; window.saving = NutbookFormatting.save(); });
  await page.waitForFunction(() => fixture.resolveSave);
  await input.fill('new text during save');
  await page.evaluate(() => fixture.resolveSave());
  assert.equal(await page.evaluate(() => saving), true);
  assert.equal(await page.locator('.formatting-header [role=status]').textContent(), 'Unsaved', 'late save must not clear newer edits');
  assert.equal(await page.evaluate(() => fixture.saved.markdown), 'edited twice', 'saved revision is frozen');
  assert.equal(await page.evaluate(() => NutbookFormatting.leave(1)), false, 'continue keeps the session');
  await page.evaluate(() => { fixture.choice = 'discard'; });
  assert.equal(await page.evaluate(() => NutbookFormatting.leave(1)), true);
  assert.equal(await page.evaluate(() => tab.preview.raw), 'edited twice', 'explicit overwrite updates source; discarding newer edits preserves it');
  await page.evaluate(() => { fixture.pauseSave = false; return NutbookFormatting.open(bridge, tab); });
  assert.equal(await input.inputValue(), 'edited twice', 'reopen loads the explicitly updated source');
  // Choosing Save on leave cannot discard input typed while the save is in flight.
  await input.fill('save on leave');
  await page.evaluate(() => {
    fixture.choice = 'save'; fixture.pauseSave = true; fixture.resolveSave = null;
    window.leavingWithSave = NutbookFormatting.leave(1);
  });
  await page.waitForFunction(() => fixture.resolveSave);
  await input.fill('newer edit while leaving');
  await page.evaluate(() => fixture.resolveSave());
  assert.equal(await page.evaluate(() => leavingWithSave), false, 'leave keeps newer unsaved input');
  assert.equal(await input.inputValue(), 'newer edit while leaving');
  assert.equal(await page.evaluate(() => fixture.saved.markdown), 'save on leave');
  await page.evaluate(() => { fixture.pauseSave = false; fixture.choice = 'continue'; });
  await input.fill('missing');
  await page.waitForTimeout(300);
  assert.match(await page.locator('[role=alert]').textContent(), /missing.png/);
  await input.dispatchEvent('compositionstart');
  assert.equal(await page.evaluate(() => NutbookFormatting.save()), false, 'save refuses composition');
  await input.dispatchEvent('compositionend');
  await page.evaluate(() => { fixture.choice = 'discard'; return NutbookFormatting.leave(1); });
  // Async opening must not appear after a leave invalidated its generation.
  await page.evaluate(() => {
    const invoke = bridge.invoke;
    fixture.originalInvoke = invoke;
    bridge.invoke = async (cmd,args) => { if (cmd === 'load_formatting_draft') await new Promise(resolve => { fixture.resolveOpen = resolve; }); return invoke(cmd,args); };
    window.opening = NutbookFormatting.open(bridge,tab);
  });
  await page.waitForFunction(() => fixture.resolveOpen);
  await page.evaluate(async () => { await NutbookFormatting.leave(1); fixture.resolveOpen(); await opening; });
  assert.equal(await page.locator('.formatting-workspace').count(), 0, 'stale open is discarded');
  await page.evaluate(async () => {
    bridge.invoke = fixture.originalInvoke;
    fixture.choice = 'discard';
    fixture.saved = {version:1,source:'old source',markdown:'obsolete draft',assets:{},settings:{theme:'reading'}};
    tab.preview.raw = 'fresh original';
    await NutbookFormatting.open(bridge,tab);
    fixture.defaultChooseSave = bridge.chooseSave; delete bridge.chooseSave;
  });
  assert.equal(await input.inputValue(), 'fresh original', 'latest disk source always wins over an independently edited old draft');
  assert.equal(await page.locator('.formatting-theme-name').textContent(),'Longform','theme survives source synchronization');
  await input.fill('copy edits');
  await page.evaluate(() => { window.dialogSave = NutbookFormatting.save(); });
  await page.getByRole('button',{name:'Cancel',exact:true}).click();
  assert.equal(await page.evaluate(() => dialogSave),false);
  assert.equal(await input.inputValue(),'copy edits');
  await page.evaluate(() => { fixture.cancelCopy = true; window.dialogSave = NutbookFormatting.save(); });
  await page.getByRole('button',{name:'Save a copy',exact:true}).click();
  assert.equal(await page.evaluate(() => dialogSave),false,'canceling file picker keeps draft unsaved');
  await page.evaluate(() => { fixture.cancelCopy = false; window.dialogSave = NutbookFormatting.save(); });
  await page.getByRole('button',{name:'Save a copy',exact:true}).click();
  assert.equal(await page.evaluate(() => dialogSave),true);
  assert.equal(await page.evaluate(() => fixture.copy),'copy edits');
  assert.equal(await page.evaluate(() => tab.preview.raw),'fresh original','Save a copy preserves original');
  await page.evaluate(async () => { await NutbookFormatting.leave(1); await NutbookFormatting.open(bridge,tab); });
  assert.equal(await input.inputValue(),'fresh original','copy content never becomes the next publishing source');
  await input.fill('keep on conflict');
  await page.evaluate(() => { tab.preview.raw = 'external edit'; window.dialogLeave = NutbookFormatting.leave(1); });
  const saveDialog = page.getByRole('dialog', {name:'Save article edits'});
  assert.equal(await saveDialog.locator('[title], [data-tooltip], [role="tooltip"]').count(),0);
  const continueEditing = saveDialog.getByRole('button', {name:'Keep editing', exact:true});
  const overwriteOriginal = saveDialog.getByRole('button', {name:'Overwrite original', exact:true});
  assert.equal(await continueEditing.evaluate(button => button === document.activeElement), true);
  assert.deepEqual(await overwriteOriginal.evaluate(button => {
    const style = getComputedStyle(button);
    const reference = document.createElement('button');
    reference.className = 'button button-primary';
    document.body.append(reference);
    const sharedStyle = getComputedStyle(reference);
    const matchesSharedStyle = style.color === sharedStyle.color && style.backgroundColor === sharedStyle.backgroundColor && style.fontSize === sharedStyle.fontSize;
    reference.remove();
    return [matchesSharedStyle, getComputedStyle(button.closest('dialog')).borderRadius];
  }), [true, '20px']);
  await overwriteOriginal.click();
  assert.equal(await page.evaluate(() => dialogLeave),false,'external source conflict blocks save and leave');
  assert.equal(await input.inputValue(),'keep on conflict');
  await page.evaluate(() => { window.dialogLeave = NutbookFormatting.leave(1); });
  await page.keyboard.press('Escape');
  assert.equal(await page.evaluate(() => dialogLeave),false,'Escape keeps editing');
  await page.evaluate(() => { window.dialogLeave = NutbookFormatting.leave(1); });
  await page.getByRole('button',{name:'Discard changes',exact:true}).click();
  assert.equal(await page.evaluate(() => dialogLeave),true);
  assert.equal(await page.evaluate(() => tab.preview.raw),'external edit');
  await page.evaluate(() => NutbookFormatting.open(bridge,tab));
  await input.fill('overwrite with original visible');
  await page.getByRole('tab',{name:'Original',exact:true}).click();
  await page.evaluate(() => { window.dialogSave = NutbookFormatting.save(); });
  await page.getByRole('button',{name:'Overwrite original',exact:true}).click();
  assert.equal(await page.evaluate(() => dialogSave),true);
  assert.match(await page.locator('.formatting-original').textContent(),/overwrite with original visible/,'visible read-only source refreshes immediately after overwrite');
  await page.evaluate(() => NutbookFormatting.leave(1));
  await page.evaluate(() => { bridge.chooseSave = fixture.defaultChooseSave; });
  await page.addScriptTag({ content: readFileSync('dist/assets/markdown-editor.js', 'utf8'), type: 'module' });
  await page.waitForFunction(() => Boolean(window.NutbookMarkdownEditor?.create));
  await page.evaluate(async () => {
    bridge.invoke = fixture.originalInvoke;
    bridge.editor = async () => window.NutbookMarkdownEditor;
    const ordinaryInvoke = bridge.invoke;
    bridge.wechatDelivery = true;
    bridge.invoke = async (command,args) => {
      if(command === 'wechat_delivery_status') return fixture.realDeliveryState || {running:false,stage:'idle'};
      if(command === 'publishing_runtime_status') return {ready:true};
      if(command === 'start_wechat_delivery') {fixture.realSentJob=args.job;return fixture.realDeliveryState={jobId:args.job.id,running:false,stage:'verified'};}
      return ordinaryInvoke(command,args);
    };
    fixture.saved = null; fixture.revision = null;
    tab.preview.raw = '# Draft title\n\noriginal';
    await NutbookFormatting.open(bridge, tab);
    window.ClipboardItem = class { constructor(data) { this.data = data; } };
    Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { write: async items => {
      const item = items[0];
      const html = await item.data['text/html'];
      const plain = await item.data['text/plain'];
      fixture.clipboard = { html: await html.text(), plain: await plain.text() };
    } } });
  });
  const publishingTitle = page.locator('.formatting-editor .ProseMirror h1').first();
  assert.equal(await publishingTitle.isVisible(),true,'publishing title is not hidden by reader styles');
  await publishingTitle.click();
  await publishingTitle.evaluate(node => { const selection = getSelection(); selection.collapse(node.firstChild,0); });
  await page.keyboard.type('Edited ');
  assert.equal(await publishingTitle.textContent(),'Edited Draft title');
  assert.equal(await page.evaluate(() => NutbookFormatting.save()),true);
  assert.match(await page.evaluate(() => fixture.saved.markdown), /# Edited Draft title/);
  assert.equal(await page.locator('.formatting-header [role=status]').textContent(),'Saved','successful save converges to normalized baseline');
  await page.getByRole('button',{name:'Send to WeChat',exact:true}).click();
  await page.getByRole('button',{name:'Save and send draft',exact:true}).click();
  await page.waitForFunction(()=>fixture.realSentJob);
  assert.equal(await page.locator('.formatting-header [role=status]').textContent(),'Saved','real Milkdown remains Saved after save-and-send without new input');
  await page.getByRole('button',{name:'Close sending window',exact:true}).click();
  await page.evaluate(()=>{bridge.wechatDelivery=false;});
  await page.evaluate(() => { fixture.confirmCount = 0; fixture.beforeTitleConfirm = bridge.confirm; bridge.confirm = (...args) => { fixture.confirmCount++; return fixture.beforeTitleConfirm(...args); }; });

  await page.evaluate(async () => { await NutbookFormatting.leave(1); await NutbookFormatting.open(bridge,tab); });
  assert.equal(await publishingTitle.textContent(),'Edited Draft title','title survives save and reopen');
  assert.equal(await page.evaluate(() => fixture.confirmCount),0,'saved title returns without unsaved prompt');
  await publishingTitle.click();
  await publishingTitle.evaluate(node => getSelection().collapse(node.firstChild,0));
  await page.keyboard.type('Discarded ');
  await page.evaluate(() => { fixture.choice = 'discard'; });
  await page.evaluate(async () => { await NutbookFormatting.leave(1); await NutbookFormatting.open(bridge,tab); });
  assert.equal(await publishingTitle.textContent(),'Edited Draft title','discard returns to last saved title');
  await page.evaluate(() => { fixture.choice = 'continue'; bridge.confirm = fixture.beforeTitleConfirm; });

  const phoneButton = page.getByRole('button', { name:'Toggle phone preview width', exact:true });
  await phoneButton.hover();
  const tooltipLayout = await phoneButton.evaluate(button => {
    const tip = button.querySelector('[role=tooltip]'); const r = tip.getBoundingClientRect();
    let clipped = false;
    for (let parent = tip.parentElement; parent; parent = parent.parentElement) {
      const style = getComputedStyle(parent); const bounds = parent.getBoundingClientRect();
      if (['hidden','clip','auto','scroll'].includes(style.overflowX) && (r.left < bounds.left || r.right > bounds.right)) clipped = true;
      if (['hidden','clip','auto','scroll'].includes(style.overflowY) && (r.top < bounds.top || r.bottom > bounds.bottom)) clipped = true;
    }
    return { clipped, visible:getComputedStyle(tip).visibility, withinViewport:r.left >= 0 && r.right <= innerWidth };
  });
  assert.equal(tooltipLayout.clipped, false, 'phone tooltip stays outside clipping ancestors');
  assert.equal(tooltipLayout.visible, 'visible');
  assert.equal(tooltipLayout.withinViewport, true);
  const draftBeforeLocale = await page.locator('.ProseMirror').textContent();
  await page.evaluate(() => { fixture.language = 'zh-CN'; NutbookFormatting.refreshLanguage(); });
  assert.match(await page.locator('.formatting-header strong').textContent(), /Markdown 排版中心/);
  assert.equal(await page.getByRole('tab', { name:'发布稿', exact:true }).count(), 1);
  assert.equal(await page.locator('.markdown-insert-trigger').getAttribute('aria-label'), await page.evaluate(() => NutbookI18n.lookup('markdown.openInsertMenu','zh-CN')));
  assert.equal(await page.getByRole('button', { name:'复制正文', exact:true }).locator('[role=tooltip]').textContent(), '复制正文');
  await page.evaluate(() => { fixture.language = 'en-US'; NutbookFormatting.refreshLanguage(); });
  assert.match(await page.locator('.formatting-header strong').textContent(), /Markdown Formatting Center/);
  assert.equal(await page.getByRole('button', { name:'Copy body', exact:true }).locator('[role=tooltip]').textContent(), 'Copy body');
  assert.equal(await page.locator('.markdown-insert-trigger').getAttribute('aria-label'), await page.evaluate(() => NutbookI18n.lookup('markdown.openInsertMenu','en-US')));
  assert.equal(await page.locator('.ProseMirror').textContent(), draftBeforeLocale, 'locale changes never translate document text');
  assert.equal(await page.locator('.formatting-workspace .ProseMirror').count(), 1, 'real Milkdown mounts');
  assert.equal(await page.locator('.formatting-workspace .ProseMirror').isVisible(), true, 'real editor remains visible under host CSS');
  await page.locator('.ProseMirror p').last().click();
  await page.keyboard.press('End');
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('Enter');
  await page.locator('.ProseMirror p').filter({ has: page.locator('br.ProseMirror-trailingBreak') }).last().click();
  await page.waitForTimeout(350);
  await page.keyboard.press('ArrowLeft');
  await page.waitForFunction(() => document.querySelector('.formatting-editor-overlay .markdown-insert-menu.visible'));
  const insertBounds = await page.locator('.markdown-insert-trigger').evaluate(button => {
    const b = button.getBoundingClientRect(); const pane = button.closest('.formatting-left').getBoundingClientRect();
    return { inside:b.left >= pane.left && b.right <= pane.right && b.top >= pane.top && b.bottom <= pane.bottom,
      hittable:button.contains(document.elementFromPoint(b.left+b.width/2,b.top+b.height/2)) };
  });
  assert.equal(insertBounds.inside, true, 'insert trigger fits the publishing pane at an empty paragraph');
  assert.equal(insertBounds.hittable, true, 'insert trigger is not clipped or covered');
  await page.locator('.markdown-insert-trigger').click();
  assert.equal(await page.locator('.markdown-insert-menu.open').count(), 1);
  await page.locator('.ProseMirror').click();
  await page.keyboard.press('Control+z');

  await page.locator('.formatting-workspace .ProseMirror').click();
  await page.keyboard.press('End');
  await page.keyboard.type(' edit in Milkdown');
  await copyBodyFor('wechat');
  await page.waitForFunction(() => fixture.clipboard);
  assert.doesNotMatch(await page.evaluate(() => fixture.clipboard.html), /<h1|formatting-article-title|Copy article title/, 'WeChat clipboard contains only the themed body');
  assert.match(await page.evaluate(() => fixture.clipboard.plain), /^Paragraph/);
  await page.getByRole('button',{name:'Copy article title',exact:true}).click();
  assert.equal(await page.evaluate(() => fixture.xText),'Heading');
  assert.match(await page.evaluate(() => fixture.clipboard.html), /edit in Milkdown/, 'immediate copy flushes editor');
  assert.equal(await page.evaluate(() => NutbookFormatting.save()), true);
  assert.match(await page.evaluate(() => fixture.saved.markdown), /edit in Milkdown/);
  await page.evaluate(async () => { await NutbookFormatting.leave(1); await NutbookFormatting.open(bridge, tab); });
  assert.equal(await page.locator('.formatting-workspace .ProseMirror').isVisible(), true, 'reopened real editor is visible');
  assert.match(await page.locator('.formatting-workspace .ProseMirror').textContent(), /edit in Milkdown/, 'real editor reopens saved publishing changes');
  await page.getByRole('tab', { name:'Original', exact:true }).click();
  assert.equal(await page.locator('.formatting-workspace .ProseMirror').isVisible(), false);
  assert.equal(await page.getByRole('button', { name:'Undo', exact:true }).isDisabled(), true);
  await page.waitForFunction(() => document.querySelector('.formatting-original h1'));
  assert.match(await page.locator('.formatting-original').textContent(), /edit in Milkdown/, 'read-only original reflects the explicitly committed edits');
  await page.getByRole('tab', { name:'Publishing draft', exact:true }).click();
  assert.equal(await page.locator('.formatting-workspace .ProseMirror').isVisible(), true);
  await page.evaluate(() => {
    fixture.preXInvoke = bridge.invoke;
    fixture.xHtml = '<h1>Article title</h1><p>中文 English <strong>bold</strong><em>italic</em><del>deleted</del><code>inline</code></p><h4>Small heading</h4><ul><li>one</li></ul><ol><li>numbered</li></ol><p><a href="https://example.com/article">Article</a><a href="javascript:alert(1)">unsafe</a></p><pre><code>const x = &lt;tag&gt;;\n  next();</code></pre><table><tr><th>A</th><th>B</th></tr><tr><td>1</td><td>2</td></tr></table><hr><img src="missing.png" alt="First image">';
    bridge.invoke = (command,args) => command === 'render_formatting_markdown' ? Promise.resolve(fixture.xHtml) : fixture.preXInvoke(command,args);
    fixture.clipboard = null;
  });
  const draftBeforeX = await page.locator('.ProseMirror').textContent();
  const phoneBeforeX = await phoneButton.boundingBox();
  await page.getByRole('tab', { name:'X Articles', exact:true }).click();
  await page.waitForFunction(() => document.querySelector('.formatting-x-title h1')?.textContent === 'Article title');
  const unavailableTheme = page.getByRole('button',{name:'Themes are unavailable in X',exact:true});
  assert.equal(await unavailableTheme.getAttribute('aria-disabled'),'true');
  assert.equal(await unavailableTheme.evaluate(node => getComputedStyle(node).cursor),'default');
  await unavailableTheme.hover();
  assert.equal(await unavailableTheme.locator('[role=tooltip]').textContent(),'Themes are unavailable in X');
  await unavailableTheme.dispatchEvent('click');
  assert.equal(await unavailableTheme.getAttribute('aria-expanded'),'false');
  assert.equal(await page.locator('.formatting-x-title h1').textContent(),'Article title');
  assert.equal((await phoneButton.boundingBox()).x,phoneBeforeX.x,'phone button remains at the right edge in both modes');
  assert.equal(await page.getByRole('tab',{name:'X Articles',exact:true}).getAttribute('aria-selected'),'true');
  assert.equal(await page.getByRole('tab',{name:'X Articles',exact:true}).evaluate(node => getComputedStyle(node).borderBottomColor),'rgb(0, 0, 0)','selected underline survives button focus');
  assert.equal(await page.locator('.formatting-x-article .formatting-x-image').count(),1);
  await page.getByRole('button', { name:'Copy article title', exact:true }).click();
  await page.waitForFunction(() => fixture.xText === 'Article title');
  await copyBodyFor('x');
  await page.waitForFunction(() => fixture.clipboard);
  const xPayload = await page.evaluate(() => fixture.clipboard);
  assert.match(xPayload.html,/<strong>bold<\/strong>/);
  assert.match(xPayload.html,/<h3>Small heading<\/h3>/);
  assert.match(xPayload.html,/<ol><li>numbered<\/li><\/ol>/);
  assert.match(xPayload.html,/href="https:\/\/example.com\/article"/);
  assert.match(xPayload.html,/const x = &lt;tag&gt;;<br>  next\(\);/);
  assert.match(xPayload.html,/A \| B<br>1 \| 2/);
  assert.match(xPayload.html,/<p>\[Image position 1: First image\]<\/p>/);
  assert.doesNotMatch(xPayload.html,/<hr|\[Divider\]|———/);
  assert.equal(await page.locator('.formatting-x-notice').count(),0,'help is outside article preview');
  assert.equal(await page.locator('.formatting-header [role=status]').textContent(),'Body copied · 1 image to add');
  assert.doesNotMatch(xPayload.html,/<section|<article/,'X clipboard must not wrap blocks in a container that flattens nested Draft blocks');
  assert.doesNotMatch(xPayload.html,/<img|<pre|<table|style=|class=|javascript:|Article title|References/);
  assert.match(xPayload.plain,/• one/);
  assert.match(xPayload.plain,/1\. numbered/);
  assert.match(xPayload.plain,/Article \(https:\/\/example.com\/article\)/);
  assert.equal(await page.locator('.ProseMirror').textContent(),draftBeforeX,'preview and copy never modify publishing content');
  await page.evaluate(() => {
    fixture.originalXHtml = fixture.xHtml;
    fixture.xHtml = '<h1>Title</h1><p>before <strong><img src="a.png" alt="A">middle <img src="b.png" alt="B"> after</strong></p><hr><p>end</p>';
    fixture.clipboard = null;
  });
  await copyBodyFor('x');
  await page.waitForFunction(() => fixture.clipboard);
  assert.deepEqual(await page.evaluate(() => {
    const doc = new DOMParser().parseFromString(fixture.clipboard.html,'text/html');
    return [...doc.body.children].map(node => [node.tagName,node.textContent.trim()]);
  }),[['P','before'],['P','[Image position 1: A]'],['P','middle'],['P','[Image position 2: B]'],['P','after'],['P','end']],'inline images split their paragraph without losing text or image order');
  await page.evaluate(() => { fixture.xHtml = '<h1>Title</h1><p>No images</p><hr>'; fixture.clipboard = null; });
  await copyBodyFor('x');
  await page.waitForFunction(() => fixture.clipboard && document.querySelector('.formatting-header [role=status]').textContent === 'Body copied');
  assert.doesNotMatch(await page.evaluate(() => fixture.clipboard.html),/<hr|Divider/);
  await page.evaluate(() => { fixture.xHtml = fixture.originalXHtml; });
  // Images use a distinct native PNG transport; failures cannot report success.
  await page.evaluate(() => {
    bridge.nativeClipboard = true;
    fixture.imageReject = false;
    const invoke = bridge.invoke;
    bridge.invoke = async (command,args) => {
      if (command === 'read_formatting_image') return 'data:image/png;base64,aGVsbG8=';
      if (command === 'write_formatting_image_clipboard') { fixture.imageClipboard = args.data; return {verified:!fixture.imageReject}; }
      return invoke(command,args);
    };
  });
  // The first preview intentionally failed loading; retry resolves the same cached source.
  await page.getByRole('button',{name:'Retry failed images',exact:true}).click();
  await page.waitForFunction(() => document.querySelector('.formatting-x-image img')?.getAttribute('src'));
  await page.getByRole('button',{name:'Copy this image',exact:true}).click();
  await page.waitForFunction(() => fixture.imageClipboard);
  assert.equal(await page.evaluate(() => fixture.imageClipboard),'data:image/png;base64,aGVsbG8=');
  await page.evaluate(() => { fixture.imageReject = true; });
  await page.getByRole('button',{name:'Copy this image',exact:true}).click();
  await page.waitForFunction(() => document.querySelector('[role=alert]').textContent.includes('Image copy failed'));
  await page.evaluate(() => { fixture.language = 'zh-CN'; NutbookFormatting.refreshLanguage(); });
  assert.equal(await page.getByRole('button',{name:'复制文章标题',exact:true}).count(),1);
  assert.equal(await page.getByRole('button',{name:'X 不支持主题',exact:true}).getAttribute('aria-disabled'),'true');
  await page.evaluate(() => { fixture.language = 'en-US'; NutbookFormatting.refreshLanguage(); });
  await page.getByRole('tab',{name:'WeChat',exact:true}).click();
  assert.equal(await page.getByRole('button',{name:'Theme and formatting',exact:true}).isDisabled(),false);
  await page.evaluate(() => { bridge.invoke = fixture.preXInvoke; bridge.nativeClipboard = false; });
  // Weibo exports semantic HTML without themes, URL footnotes or X downgrades.
  await page.evaluate(() => {
    fixture.beforeWeiboInvoke = bridge.invoke;
    fixture.clipboard = null;
    bridge.invoke = (command,args) => command === 'render_formatting_markdown'
      ? Promise.resolve('<h1>Weibo title</h1><p><a href="https://example.com">Link</a></p><ul><li><p>Bullet</p></li></ul><ol><li>Number</li></ol><pre><code>code</code></pre><table><tr><td>Cell</td></tr></table><img src="weibo.png" alt="Weibo image">')
      : command === 'read_formatting_image' ? Promise.resolve('data:image/png;base64,aGVsbG8=') : fixture.beforeWeiboInvoke(command,args);
  });
  await page.getByRole('tab',{name:'Weibo Articles',exact:true}).click();
  await page.waitForFunction(() => document.querySelector('.formatting-weibo-article h1')?.textContent === 'Weibo title');
  assert.equal(await page.getByRole('tab',{name:'Weibo Articles',exact:true}).evaluate(node => getComputedStyle(node).borderBottomWidth),'2px');
  assert.match(await page.locator('.formatting-hint').textContent(), /platform icons/);
  assert.equal((await phoneButton.boundingBox()).x,phoneBeforeX.x);
  assert.equal(await page.getByRole('button',{name:'Themes are unavailable in Weibo',exact:true}).getAttribute('aria-disabled'),'true');
  await page.getByRole('button',{name:'Copy article title',exact:true}).click();
  await page.waitForFunction(() => fixture.xText === 'Weibo title');
  await copyBodyFor('weibo');
  await page.waitForFunction(() => fixture.clipboard);
  const weiboPayload = await page.evaluate(() => fixture.clipboard);
  assert.match(weiboPayload.html, /<a href="https:\/\/example.com">Link<\/a>/);
  assert.match(weiboPayload.html, /<ul><li>Bullet<\/li><\/ul>/);
  assert.match(weiboPayload.html, /<ol><li>Number<\/li><\/ol>/);
  assert.match(weiboPayload.html, /<pre><code>code/);
  assert.match(weiboPayload.html, /<table>/);
  assert.match(weiboPayload.html, /<img[^>]*src="data:image\/png;base64,aGVsbG8="/);
  assert.doesNotMatch(weiboPayload.html, /style=|<section|References|image position|Weibo title|data-article-title/i);
  await page.getByRole('tab',{name:'WeChat',exact:true}).click();
  await page.evaluate(() => { bridge.invoke = fixture.beforeWeiboInvoke; });
  // Summary metadata stays outside body/source and persists only when adopted/saved.
  await page.getByRole('button',{name:'Summary / Lead',exact:true}).click();
  const summary = page.getByRole('textbox',{name:'WeChat summary',exact:true});
  await page.locator('.formatting-editor .ProseMirror p').first().click();
  await page.keyboard.down('Shift');
  for (let i = 0; i < 5; i++) await page.keyboard.press('ArrowLeft');
  await page.keyboard.up('Shift');
  await page.waitForFunction(() => document.querySelector('.markdown-format-toolbar.visible'));
  await page.getByRole('button',{name:'Use selected text',exact:true}).click();
  assert.equal(await summary.evaluate(node => node.readOnly),true);
  assert.equal(await page.locator('.markdown-format-toolbar.visible').count(),0,'selected-text transfer collapses PM selection and closes toolbar');
  await page.getByRole('button',{name:'Cancel candidate',exact:true}).click();
  assert.equal(await page.getByRole('button',{name:'Extract candidate'}).count(),0);
  await summary.fill('Manual summary.');
  await page.evaluate(() => {
    const original = bridge.invoke;
    bridge.invoke = async (cmd,args) => {
      if (cmd !== 'nuts_generate_summary') return original(cmd,args);
      fixture.summaryArgs = args;
      return new Promise(resolve => { fixture.generate = resolve; });
    };
  });
  const generate = page.getByRole('button',{name:'Generate',exact:true});
  const checkGenerationIcon = async (name, disabled = false) => {
    const control = page.getByRole('button',{name, exact:true});
    assert.equal(await control.isDisabled(),disabled);
    assert.equal(await control.locator('svg path').count(),1);
    assert.equal(await control.locator('.formatting-tooltip').textContent(),name);
    assert.equal(await control.evaluate(button => [...button.childNodes].some(n=>n.nodeType===3 && n.textContent.trim())),false);
    assert.equal(await control.evaluate(button => getComputedStyle(button).backgroundColor),'rgba(0, 0, 0, 0)');
    return control.locator('svg path').getAttribute('d');
  };
  const originalPath = await checkGenerationIcon('Generate');
  assert.equal(originalPath, await page.locator('.formatting-header button:has(.formatting-tooltip)').filter({hasText:'Summary / Lead'}).first().locator('svg path').getAttribute('d'));
  await generate.focus();
  await generate.hover();
  assert(await generate.locator('.formatting-tooltip').isVisible());
  await page.mouse.move(0,0);
  await page.getByRole('button',{name:'Choose Agent · Codex'}).click();
  await page.getByRole('button',{name:'Choose Agent · WorkBuddy'}).waitFor();
  assert.equal(await page.evaluate(() => fixture.summaryArgs),undefined,'Picking a provider must never generate');
  await generate.click();
  await page.waitForFunction(() => fixture.generate);
  await page.mouse.move(0,0);
  assert.notEqual(await checkGenerationIcon('Generating · Cancel'),originalPath);
  await page.evaluate(() => { fixture.generate('New lead'); fixture.generate=null; });
  await page.waitForFunction(() => document.querySelector('.formatting-summary textarea').value === 'New lead');
  assert.equal(await checkGenerationIcon('Generate'),originalPath);
  assert.equal(await page.evaluate(() => fixture.summaryArgs.provider),'workbuddy');
  assert.equal(await page.evaluate(() => fixture.summaryArgs.platform),'wechat');
  await summary.press('Control+z');
  assert.equal(await summary.inputValue(),'Manual summary.');
  await generate.click();
  await page.waitForFunction(() => fixture.generate);
  await summary.fill('Edited while waiting');
  await page.evaluate(() => { fixture.generate('Late lead'); fixture.generate=null; });
  await generate.waitFor();
  assert.equal(await summary.inputValue(),'Edited while waiting');
  await summary.fill('Manual summary.');
  await page.evaluate(() => { fixture.beforeSummaryInvoke=bridge.invoke; });
  const useSelection = async () => {
    await page.locator('.formatting-editor .ProseMirror p').first().click();
    await page.keyboard.down('Shift');
    for (let i=0; i<5; i++) await page.keyboard.press('ArrowLeft');
    await page.keyboard.up('Shift');
    await page.waitForFunction(() => document.querySelector('.markdown-format-toolbar.visible'));
    await page.getByRole('button',{name:'Use selected text',exact:true}).click();
    await page.waitForFunction(() => document.querySelector('.formatting-summary textarea').readOnly);
  };
  await useSelection();
  assert.ok(await summary.inputValue());
  await checkGenerationIcon('Generate',true);
  assert.equal(await page.locator('.formatting-summary textarea').count(),1);
  const summaryActions = page.locator('.formatting-summary-actions');
  assert.equal(await summaryActions.evaluate(node => getComputedStyle(node).justifyContent),'flex-end');
  assert.equal(await summaryActions.evaluate(node => getComputedStyle(node).gap),'12px');
  assert.equal(await summaryActions.locator('button').first().getAttribute('aria-label'),'Cancel candidate');
  assert.equal(await page.evaluate(() => fixture.saved.metadata?.wechat || ''),'');
  await page.getByRole('button',{name:'Cancel candidate',exact:true}).click();
  assert.equal(await summary.inputValue(),'Manual summary.');
  assert.equal(await summary.getAttribute('readonly'),null);
  await useSelection();
  const selectedText = await summary.inputValue();
  assert.ok(selectedText);
  await page.getByRole('button',{name:'Use candidate',exact:true}).click();
  assert.equal(await summary.inputValue(),selectedText);
  await summary.focus();
  await page.keyboard.press('Control+z');
  assert.equal(await summary.inputValue(),'Manual summary.');
  await page.keyboard.press('Control+Shift+z');
  assert.equal(await summary.inputValue(),selectedText);
  await page.getByRole('tab',{name:'Weibo Articles',exact:true}).click();
  const lead = page.getByRole('textbox',{name:'Weibo lead',exact:true});
  assert.equal(await lead.inputValue(),'');
  await generate.click();
  await page.waitForFunction(() => fixture.generate);
  await page.getByRole('button',{name:'Generating · Cancel',exact:true}).click();
  await page.evaluate(() => { fixture.generate('Cancelled'); fixture.generate=null; });
  assert.equal(await lead.inputValue(),'');
  await generate.click();
  await page.waitForFunction(() => fixture.generate);
  assert.equal(await page.evaluate(() => fixture.summaryArgs.platform),'weibo');
  await page.evaluate(() => { fixture.generate('Generated lead'); fixture.generate=null; });
  await generate.waitFor();
  assert.equal(await lead.inputValue(),'Generated lead');
  await lead.press('Control+z');
  assert.equal(await lead.inputValue(),'');
  await generate.click();
  await page.waitForFunction(() => fixture.generate);
  await page.getByRole('tab',{name:'WeChat',exact:true}).click();
  await page.evaluate(() => { fixture.generate('Stale response'); fixture.generate=null; });
  assert.equal(await summary.inputValue(),selectedText);
  await page.getByRole('tab',{name:'Weibo Articles',exact:true}).click();
  assert.equal(await lead.inputValue(),'');
  await lead.fill('Independent lead.');
  assert.equal(await page.evaluate(() => NutbookFormatting.save()),true);
  await page.evaluate(async () => { await NutbookFormatting.leave(1); await NutbookFormatting.open(bridge,tab); });
  await page.getByRole('button',{name:'Summary / Lead',exact:true}).click();
  assert.equal(await summary.inputValue(),selectedText);
  await page.getByRole('tab',{name:'Weibo Articles',exact:true}).click();
  assert.equal(await lead.inputValue(),'Independent lead.');
  await lead.fill('x'.repeat(45));
  await page.getByRole('button',{name:'Copy summary / lead',exact:true}).click();
  assert.match(await page.locator('[role=alert]').textContent(),/exceeds the limit/);
  await page.getByRole('tab',{name:'X Articles',exact:true}).click();
  const disabledSummary = page.getByRole('button',{name:'Summary / lead is unavailable in X',exact:true});
  assert.equal(await disabledSummary.getAttribute('aria-disabled'),'true');
  await disabledSummary.dispatchEvent('click');
  assert.equal(await page.locator('.formatting-summary').isVisible(),false);
  await page.getByRole('tab',{name:'WeChat',exact:true}).click();
  await page.evaluate(() => { bridge.invoke = fixture.beforeSummaryInvoke; });
  await page.evaluate(async () => {
    fixture.choice = 'discard'; await NutbookFormatting.leave(1);
    fixture.saved = {version:1,source:'Body only',markdown:'### Existing subheading\n\nBody only',assets:{}};
    fixture.revision = 'title-fallback'; tab.preview.raw = '### Existing subheading\n\nBody only'; tab.item.fileName = 'Fallback article.md';
    await NutbookFormatting.open(bridge,tab);
  });
  assert.equal(await page.locator('.formatting-editor .ProseMirror h1').textContent(),'Fallback article');
  assert.match(await page.locator('.formatting-editor .ProseMirror').textContent(),/Existing subheading/);
  assert.equal(await page.locator('.formatting-header [role=status]').textContent(),'Unsaved','generated filename title needs explicit save');
  assert.equal(await page.evaluate(() => NutbookFormatting.save()),true);
  assert.match(await page.evaluate(() => fixture.saved.markdown),/# Fallback article/);
  await page.evaluate(() => { fixture.choice = 'continue'; });
  // Native transport receives the same frozen HTML and must acknowledge readback.
  await page.evaluate(() => {
    const invoke = bridge.invoke;
    bridge.nativeClipboard = true;
    bridge.invoke = async (command, args) => {
      if (command === 'render_formatting_markdown') return '<h1>Heading</h1><p>中文 <a href="https://example.com">普通链接</a></p><pre><code>const a = 1;</code></pre><img src="second.png">';
      if (command === 'read_formatting_image') return 'data:image/png;base64,aGVsbG8=';
      if (command === 'write_formatting_clipboard') {
        fixture.nativeClipboard = args;
        return { verified: !fixture.nativeReject };
      }
      return invoke(command, args);
    };
  });
  await copyBodyFor('wechat');
  await page.waitForFunction(() => fixture.nativeClipboard);
  const nativeHtml = await page.evaluate(() => fixture.nativeClipboard.html);
  assert.match(nativeHtml, /src="data:image\/png;base64,aGVsbG8="/);
  assert.doesNotMatch(nativeHtml, /line-height:\s*\d+(?:\.\d+)?;/, 'export cannot use unitless line-height');
  assert.doesNotMatch(nativeHtml, /<h1|Heading/, 'native WeChat copy also excludes the title');
  assert.match(nativeHtml, /line-height:\s*28\.9px/);
  assert.match(nativeHtml, /23\.8px/);
  assert.match(nativeHtml, /href="https:\/\/example.com"/, 'ordinary links retain href');
  assert.match(nativeHtml, /\[1\] https:\/\/example.com/, 'literal URL survives platform anchor removal');
  const referenceSizes = await page.evaluate(html => {
    const doc = new DOMParser().parseFromString(html, 'text/html');
    const heading = [...doc.querySelectorAll('h3')].find(node => node.textContent === 'References');
    return [heading?.style.fontSize, heading?.nextElementSibling?.style.fontSize, doc.querySelector('p a')?.style.fontSize];
  }, nativeHtml);
  assert.deepEqual(referenceSizes.slice(0, 2), ['13px', '13px'], 'reference heading and URLs export compact font sizes');
  assert.notEqual(referenceSizes[2], '13px', 'ordinary body links keep their body sizing');
  await page.evaluate(() => { fixture.nativeClipboard = null; });
  await copyBodyFor('x');
  await page.waitForFunction(() => fixture.nativeClipboard);
  assert.doesNotMatch(await page.evaluate(() => fixture.nativeClipboard.html),/<section|<article|<h1/,'native X payload is an unwrapped block fragment too');
  assert.match(await page.evaluate(() => fixture.nativeClipboard.html),/<p>\[Image position 1:/);
  await page.evaluate(() => { fixture.nativeReject = true; });
  await copyBodyFor('wechat');
  await page.waitForFunction(() => document.querySelector('[role=alert]').textContent.includes('Rich copy failed'));
  assert.match(await page.locator('[role=alert]').textContent(), /Rich copy failed/, 'failed native readback never claims success');
  await page.evaluate(() => NutbookFormatting.leave(1));
  // Theme settings and image caches persist independently of the source.
  await page.evaluate(async () => {
    fixture.saved = null; fixture.revision = null; fixture.nativeReject = false;
    bridge.nativeClipboard = false;
    bridge.invoke = fixture.originalInvoke;
    await NutbookFormatting.open(bridge, tab);
  });
  await page.getByRole('button', { name:'Theme and formatting', exact:true }).click();
  const settingsLayout = await page.evaluate(() => {
    const panel = document.querySelector('.formatting-settings').getBoundingClientRect();
    const columns = document.querySelector('.formatting-columns').getBoundingClientRect();
    const workspace = document.querySelector('.formatting-workspace').getBoundingClientRect();
    const themes = document.querySelector('.formatting-themes');
    return { noOverlap:panel.bottom <= columns.top, fullWidth:Math.abs(panel.width-columns.width)<1,
      withinWorkspace:panel.left>=workspace.left && panel.right<=workspace.right,
      textOnly:!themes.querySelector('.formatting-theme-sample'),
      grouped:themes.getBoundingClientRect().right <= document.querySelector('.formatting-adjustments').getBoundingClientRect().left,
      stacked:getComputedStyle(document.querySelector('.formatting-adjustments')).flexDirection === 'column',
      thin:getComputedStyle(document.querySelector('.formatting-settings')).scrollbarWidth };
  });
  assert.equal(settingsLayout.noOverlap, true, 'theme settings occupy flow space above both columns');
  assert.equal(settingsLayout.fullWidth, true, 'theme settings do not consume preview width');
  assert.equal(settingsLayout.withinWorkspace, true);
  assert.equal(settingsLayout.textOnly, true);
  assert.equal(settingsLayout.grouped, true, 'templates are left of adjustments');
  assert.equal(settingsLayout.stacked, true, 'adjustments form a vertical group');
  assert.equal(settingsLayout.thin, 'thin');
  const upcoming = page.getByRole('button', { name:'More templates coming soon', exact:true });
  assert.equal(await upcoming.getAttribute('aria-disabled'), 'true');
  const themeBeforeUpcoming = await page.locator('.formatting-theme-name').textContent();
  await upcoming.evaluate(node => node.click());
  assert.equal(await page.locator('.formatting-theme-name').textContent(), themeBeforeUpcoming, 'future template placeholder never changes the current theme');
  assert.equal(await page.locator('.formatting-settings-head').getByRole('button', { name:'Reset theme', exact:true }).count(), 1);

  for (const [key, label, expectedColor, expectedFont] of [
    ['simple','Paper','rgb(245, 245, 247)','Inter'],
    ['reading','Longform','','Inter'],
    ['tech','Whitespace','','Inter'],
    ['newspaper','Newspaper','rgb(250, 249, 245)','Georgia'],
    ['fine','Fine lines','','Inter'],
    ['minimal','Minimal','rgb(247, 247, 249)','Inter']
  ]) {
    await page.getByRole('button', { name:label, exact:true }).click();
    await page.waitForFunction(({color,font}) => {
      const section = document.querySelector('.formatting-preview>section');
      return section?.style.background === color && section?.style.fontFamily.includes(font);
    }, { color:expectedColor, font:expectedFont });
    assert.equal(await page.evaluate(() => NutbookFormatting.save()), true);
    assert.equal(await page.evaluate(() => fixture.saved.settings.theme), key);
    await page.evaluate(() => { fixture.clipboard = null; });
    await copyBodyFor('wechat');
    await page.waitForFunction(() => fixture.clipboard);
    const output = await page.evaluate(() => {
      const template = document.createElement('template'); template.innerHTML = fixture.clipboard.html;
      const section = template.content.querySelector('section');
      return { background:section.style.background, font:section.style.fontFamily, html:fixture.clipboard.html };
    });
    assert.equal(output.background, expectedColor, `${label} copy uses the preview surface`);
    assert.ok(output.font.includes(expectedFont), `${label} copy preserves its font`);
    assert.doesNotMatch(output.html, /line-height:\s*\d+(?:\.\d+)?;/);
    await page.evaluate(async () => { await NutbookFormatting.leave(1); await NutbookFormatting.open(bridge, tab); });
    assert.equal(await page.locator('.formatting-theme-name').textContent(), label);
    await page.getByRole('button', { name:'Theme and formatting', exact:true }).click();
  }
  await page.getByRole('button', { name:'Longform', exact:true }).click();
  await page.getByRole('slider', { name:'Font size', exact:true }).fill('18');
  assert.equal(await page.evaluate(() => NutbookFormatting.save()), true);
  assert.equal(await page.evaluate(() => fixture.saved.settings.theme), 'reading');
  assert.equal(await page.evaluate(() => fixture.saved.settings.size), 18);
  await page.evaluate(async () => { await NutbookFormatting.leave(1); await NutbookFormatting.open(bridge, tab); });
  assert.equal(await page.locator('.formatting-theme-name').textContent(), 'Longform');
  await page.evaluate(async () => {
    const canvas = document.createElement('canvas'); canvas.width = 16; canvas.height = 16;
    fixture.png = canvas.toDataURL('image/png');
    const data = new DataTransfer();
    const blob = await new Promise(resolve => canvas.toBlob(resolve, 'image/png'));
    data.items.add(new File([blob], 'paste.png', { type:'image/png' }));
    const body = document.querySelector('.ProseMirror'); body.focus();
    const selection = getSelection(); selection.selectAllChildren(body); selection.collapseToEnd();
    body.dispatchEvent(new ClipboardEvent('paste', { clipboardData:data, bubbles:true, cancelable:true }));
  });
  await page.waitForFunction(() => document.querySelector('.ProseMirror img:not(.ProseMirror-separator)'));
  await page.evaluate(() => { fixture.language = 'zh-CN'; NutbookFormatting.refreshLanguage(); fixture.language = 'en-US'; NutbookFormatting.refreshLanguage(); });
  await page.getByRole('button', { name:'Undo', exact:true }).click();
  assert.equal(await page.locator('.ProseMirror img:not(.ProseMirror-separator)').count(), 0, 'toolbar undo uses editor image history');
  assert.equal(await page.locator('.formatting-header [role=status]').textContent(), 'Saved', 'undoing an image restores the saved document baseline despite retained history assets');
  await page.keyboard.press('Control+Shift+z');
  // ProseMirror adds an empty separator img beside inline image cursors.
  assert.equal(await page.locator('.ProseMirror img:not(.ProseMirror-separator)').count(), 1);
  assert.equal(await page.evaluate(() => NutbookFormatting.save()), true);
  assert.match(await page.evaluate(() => fixture.saved.markdown), /nutbook-image-/);
  assert.equal(await page.evaluate(() => Object.values(fixture.saved.assets).some(v => v === fixture.png)), true);
  await page.evaluate(async () => { await NutbookFormatting.leave(1); await NutbookFormatting.open(bridge, tab); });
  await page.waitForFunction(() => document.querySelector('.ProseMirror img:not(.ProseMirror-separator)')?.getAttribute('src')?.startsWith('data:image/png;base64,'));
  assert.match(await page.locator('.ProseMirror img:not(.ProseMirror-separator)').first().getAttribute('src'), /^data:image\/png;base64,/);
  // A remote image is fetched once, then remains usable offline after reopening.
  await page.evaluate(async () => {
    await NutbookFormatting.leave(1);
    fixture.saved = null; fixture.revision = null; fixture.remoteCalls = 0;
    tab.preview.raw = '![remote](https://example.com/photo.png)';
    const base = fixture.originalInvoke;
    bridge.invoke = async (cmd, args) => {
      if (cmd === 'render_formatting_markdown') return '<p><img src="https://example.com/photo.png" alt="remote"></p>';
      if (cmd === 'fetch_formatting_image') { fixture.remoteCalls++; if (fixture.offline) throw new Error('offline'); return fixture.png; }
      return base(cmd, args);
    };
    await NutbookFormatting.open(bridge, tab);
    await NutbookFormatting.save();
    await NutbookFormatting.leave(1);
    fixture.offline = true;
    await NutbookFormatting.open(bridge, tab);
  });
  assert.equal(uncheckedRequests.length, 0, 'editor DOM cannot request unchecked network image URLs');
  assert.equal(await page.evaluate(() => fixture.remoteCalls), 1, 'cached remote image does not refetch on save/reopen');
  assert.match(await page.locator('.formatting-preview img').getAttribute('src'), /^data:image\/png;base64,/);
  assert.equal(await page.locator('[role=alert]').textContent(), '');
  await page.evaluate(() => NutbookFormatting.leave(1));
  // A slow response cannot repopulate a disposed workspace; leave cancels it.
  await page.evaluate(() => {
    fixture.saved = null; fixture.revision = null; fixture.choice = 'discard'; fixture.cancelled = []; fixture.slowFetches = 0;
    bridge.invoke = async (cmd, args) => {
      if (cmd === 'load_formatting_draft') return { draft:null, revision:null, source:'![slow](https://example.com/slow.png)' };
      if (cmd === 'render_formatting_markdown') return '<img src="https://example.com/slow.png"><img src="https://example.com/next.png">';
      if (cmd === 'fetch_formatting_image') { fixture.slowFetches++; return new Promise(resolve => { fixture.finishRemote = () => resolve(fixture.png); }); }
      if (cmd === 'cancel_formatting_image') { fixture.cancelled.push(args.requestId); return true; }
      return fixture.originalInvoke(cmd,args);
    };
    window.remoteOpening = NutbookFormatting.open(bridge, tab);
  });
  await page.waitForFunction(() => fixture.finishRemote);
  assert.equal(await page.evaluate(() => NutbookFormatting.leave(1)), true);
  assert.equal(await page.evaluate(() => fixture.cancelled.length), 1);
  await page.evaluate(async () => { fixture.finishRemote(); await remoteOpening; });
  assert.equal(await page.locator('.formatting-workspace').count(), 0);
  assert.equal(await page.evaluate(() => fixture.slowFetches), 1, 'closing must not start later images in the queue');
  console.log('Formatting clipboard: explicit pixel line heights, inline images and native readback failures passed (transport harness).');
  console.log('Markdown formatting workspace: scroll, source isolation, save conflict, late save, reopen, IME and stale opening passed (browser harness; not native/platform acceptance).');
} finally { await browser.close(); }
