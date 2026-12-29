/* P0 formatting workspace: isolated from the source editor and HTML runtime. */
(function () {
  const messages = {
    'zh-CN': { title: '排版发布', workspaceTitle: 'Markdown 排版中心', trial: '公众号', source: '原文', draft: '发布稿', undo: '撤销', preview: 'Nutbook 预览', save: '保存发布稿', back: '返回阅读', copy: '复制到公众号', copyX: '复制到 X Articles', copiedX: '正文已复制', copyXError: '文字复制失败，当前稿件仍保留。', copied: '已复制，请到公众号后台粘贴检查', busy: '正在处理…', dirty: '未保存', saved: '已保存', image: '插入图片', imageHelp: '可粘贴截图、图片文件、以 PNG/JPEG/WebP/GIF 结尾的图片地址，或 Markdown 图片语法；单张 ≤10 MB。普通网址保留为链接。', localOnly: '图片随发布稿缓存保存。', imageError: '图片无法转换，请检查路径、格式和大小：', copyError: '图文复制失败；稿件仍保留。', compose: '请先完成中文输入', fallback: '编辑器加载失败，已切换为 Markdown 源码编辑', changed: '原文件已变化，发布稿仍保留创建时快照。', gate: '公众号会再次处理样式和图片，请保存草稿后检查预览。X Articles 复制正文格式；标题和图片单独添加。微博尚未开放。', invalid: '发布稿格式不支持，未覆盖已有文件', conflict: '保存失败（可能存在版本冲突），当前稿件仍保留：', failedImages: '以下图片未能转换，已阻止图文复制。请修复后重试：', editor: '发布稿编辑区', theme: '主题与排版', themeUnavailable: 'X 不支持主题', moreThemes: '更多模板将陆续加入', simple: '白纸', reading: '长文', tech: '留白', newspaper: '报纸', fine: '细线', minimal: '简约', size: '正文字号', leading: '行距', radius: '图片圆角', reset: '恢复主题默认', close: '收起主题面板', retry: '重试失败图片', phone: '切换手机宽度预览', help: '图片与复制说明', importBusy: '正在处理图片…', sourceReadonly: '原文只读', tooLarge: '图片超出限制：单张 10 MB、总计 24 MB、边长 8192 像素。', insertHelp: '可直接粘贴图片，或在正文空行使用插图按钮。', saveError: '保存失败，当前稿件仍保留。', loading: '正在打开排版工作区…', references: '参考链接', linkNote: '普通外链能否点击以公众号后台为准；文末会保留网址。' },
    'en-US': { title: 'Format', workspaceTitle: 'Markdown Formatting Center', trial: 'WeChat', source: 'Original', draft: 'Publishing draft', undo: 'Undo', preview: 'Nutbook preview', save: 'Save publishing draft', back: 'Back to reading', copy: 'Copy to WeChat', copyX: 'Copy to X Articles', copiedX: 'Body copied', copyXError: 'Text copy failed. Your draft is retained.', copied: 'Copied. Paste into the WeChat editor and check.', busy: 'Processing…', dirty: 'Unsaved', saved: 'Saved', image: 'Insert image', imageHelp: 'Paste a screenshot, image file, PNG/JPEG/WebP/GIF URL, or Markdown image syntax. ≤10 MB each. Other URLs remain links.', localOnly: 'Images are cached with the publishing draft.', imageError: 'Cannot convert image; check path, format and size: ', copyError: 'Rich copy failed. Your draft is retained.', compose: 'Finish composing text first', fallback: 'Editor failed to load. Markdown source editing is available.', changed: 'The source file changed. The original draft snapshot is retained.', gate: 'WeChat processes styles and images again. Save your platform draft and check its preview. X Articles copies formatted text; add the title and images separately. Weibo is not available yet.', invalid: 'Unsupported draft format. The existing file was not overwritten.', conflict: 'Save failed (possible revision conflict). Your draft is retained: ', failedImages: 'Copy blocked because these images could not be converted. Fix them and retry:', editor: 'Publishing draft editor', theme: 'Theme and formatting', themeUnavailable: 'Themes are unavailable in X', moreThemes: 'More templates coming soon', simple: 'Paper', reading: 'Longform', tech: 'Whitespace', newspaper: 'Newspaper', fine: 'Fine lines', minimal: 'Minimal', size: 'Font size', leading: 'Line spacing', radius: 'Image corners', reset: 'Reset theme', close: 'Close theme panel', retry: 'Retry failed images', phone: 'Toggle phone preview width', help: 'Image and copy help', importBusy: 'Importing image…', sourceReadonly: 'Read-only source', tooLarge: 'Image limit exceeded: 10 MB each, 24 MB total, 8192 pixels per side.', insertHelp: 'Paste an image, or use the image button in an empty paragraph.', saveError: 'Save failed. Your draft is retained.', loading: 'Opening the formatting workspace…', references: 'References', linkNote: 'Clickable external links depend on the WeChat editor. URLs are also retained at the end.' }
  };
  Object.assign(messages['zh-CN'], { experimental:'实验性', experimentalHelp:'自动提取仍在实验中，请检查并编辑结果。', wechatNoTitle:'未找到一级标题，请填写文章标题', summaryUnavailable:'X 不使用摘要 / 导语', summary:'摘要 / 导语', summaryWechat:'公众号摘要', summaryWeibo:'微博导语', extract:'提取候选', useSelection:'从选中文字填入', adopt:'采用', cancelCandidate:'取消', candidate:'提取候选（采用后替换）', copySummary:'复制摘要 / 导语', summaryCopied:'已复制', noCandidate:'未找到合适短句，请手动填写或选取正文。', noSelection:'请先在发布稿中选择文字。', summaryTooLong:'内容超出字数限制，请缩短后复制。', weiboTab:'微博文章', weiboThemeUnavailable:'微博不支持主题', weiboNoTitle:'未找到一级标题，请在微博中填写标题', copyWeibo:'复制到微博文章', copiedWeibo:'已复制，请到微博文章粘贴检查', helpBrief:'点击顶栏平台图标发送草稿；手动投递可在预览顶部复制标题和正文。图片单张 ≤10 MB；手动复制到 X 时，图片需单独添加并删除占位。', xMode:'X Articles 预览', wechatMode:'公众号预览', xTab:'X Articles', wechatTab:'公众号', copyTitle:'复制文章标题', copiedTitle:'标题已复制', copyImage:'复制此图片', copiedImage:'图片已复制', imageCopyError:'图片复制失败，请重试', xImages:'图片（按正文顺序）', xImage:'图片', xNotice:'X 预览仅供参考。分隔线省略，代码和表格转为引用文字。手动复制时，请将图片添加到编号占位处，再删除占位文字。', noTitle:'未找到一级标题，请在 X 中填写标题', imagePosition:'插图位置', xCode:'代码', xTable:'表格', xPending:'{count} 张图片待添加', xPendingOne:'1 张图片待添加'  });
  Object.assign(messages['en-US'], { experimental:'Experimental', experimentalHelp:'Automatic extraction is experimental. Review and edit the result.', wechatNoTitle:'No H1 title found. Enter an article title.', summaryUnavailable:'Summary / lead is unavailable in X', summary:'Summary / Lead', summaryWechat:'WeChat summary', summaryWeibo:'Weibo lead', extract:'Extract candidate', useSelection:'Use selected text', adopt:'Use candidate', cancelCandidate:'Cancel candidate', candidate:'Candidate (apply to replace)', copySummary:'Copy summary / lead', summaryCopied:'Copied', noCandidate:'No suitable short sentence. Edit manually or select text.', noSelection:'Select text in the publishing draft first.', summaryTooLong:'Text exceeds the limit. Shorten it before copying.', weiboTab:'Weibo Articles', weiboThemeUnavailable:'Themes are unavailable in Weibo', weiboNoTitle:'No H1 title found. Enter a title in Weibo.', copyWeibo:'Copy to Weibo Article', copiedWeibo:'Copied. Paste into Weibo Articles and check.', helpBrief:'Use the platform icons to send drafts. For manual posting, copy the title and body from the preview. Images allow 10 MB each; when copying to X manually, add images separately and remove placeholders.', xMode:'X Articles preview', wechatMode:'WeChat preview', xTab:'X Articles', wechatTab:'WeChat', copyTitle:'Copy article title', copiedTitle:'Title copied', copyImage:'Copy this image', copiedImage:'Image copied', imageCopyError:'Image copy failed. Please retry.', xImages:'Images (in body order)', xImage:'Image', xNotice:'X preview is approximate. Dividers are omitted; code and tables become quoted text. When copying manually, add each image at its numbered placeholder, then remove the placeholder.', noTitle:'No H1 title found. Enter a title in X.', imagePosition:'Image position', xCode:'Code', xTable:'Table', xPending:'{count} images to add', xPendingOne:'1 image to add'  });
  Object.assign(messages['zh-CN'], { deliveryBusy:'另一个草稿正在发送，请完成后再试。', sendWeibo:'发送到微博草稿箱', deliveryWeiboIntro:'发送到微博长文章草稿箱，不会正式发布。默认使用正文首图作为封面。', rememberWeibo:'仅在本机保持微博登录', weiboDeliveryLimit:'微博标题最多32字，导语最多44字。', sendWechat:'发送到公众号', deliveryPreviousIncomplete:'发现上次未完成的公众号草稿。点击“重试发送”将新建草稿发送，旧草稿会保留。', retryDelivery:'重试发送', recreateDraft:'重新创建草稿', sendNow:'保存并发送草稿', deliveryIntro:'发送到公众号草稿箱，不会正式发布。默认使用正文首图作为封面。', rememberLogin:'仅在本机保持公众号登录', cancelDelivery:'取消发送', viewDraft:'查看草稿', deliverySave:'正在保存发布稿…', deliveryConnecting:'正在连接公众号…', deliveryScan:'请在打开的窗口扫码登录', deliveryUploading:'正在上传图片…', deliveryWriting:'正在填写图文…', deliveryCover:'正在设置封面…', deliverySaving:'正在保存公众号草稿…', deliveryVerifying:'正在重开核对草稿…', deliveryUnconfirmed:'尚未确认完整保存，请先检查公众号草稿箱；当前不能安全地自动新建。', deliveryIncomplete:'发送未完成，请点击“重试发送”。系统会检查并恢复，原草稿会保留。', deliveryUnavailable:'公众号中的原草稿已不可用，可能已删除或发表。请先检查公众号草稿箱和发表记录。', deliveryLocked:'该稿件仍有发送任务占用，请稍后重试。', deliveryReuse:'正在核对已发送的草稿…', deliveryDone:'草稿已保存并核对，请查看排版。', deliveryCancelled:'已取消，公众号可能保留未完成的草稿。', deliveryFailed:'发送未完成；本地发布稿仍保留。', deliveryNoRuntime:'公众号投递运行环境不可用。', deliveryBackground:'离开此页面后发送仍会继续；可返回查看状态。' });
  Object.assign(messages['en-US'], { deliveryBusy:'Another draft is being sent. Try again when it finishes.', sendWeibo:'Send to Weibo drafts', deliveryWeiboIntro:'Save a Weibo article draft without publishing. The first body image is used as the cover.', rememberWeibo:'Keep Weibo signed in on this device', weiboDeliveryLimit:'Weibo titles allow 32 characters and summaries 44.', sendWechat:'Send to WeChat', deliveryPreviousIncomplete:'An unfinished WeChat draft from the previous attempt was found. Retry sending will create a new draft; the old draft will be retained.', retryDelivery:'Retry sending', recreateDraft:'Create a new draft', sendNow:'Save and send draft', deliveryIntro:'Save to WeChat drafts without publishing. The first body image is used as the cover.', rememberLogin:'Keep WeChat signed in on this device', cancelDelivery:'Cancel sending', viewDraft:'View draft', deliverySave:'Saving publishing draft…', deliveryConnecting:'Connecting to WeChat…', deliveryScan:'Scan the QR code in the opened window', deliveryUploading:'Uploading images…', deliveryWriting:'Filling article…', deliveryCover:'Setting cover…', deliverySaving:'Saving WeChat draft…', deliveryVerifying:'Reopening and verifying draft…', deliveryUnconfirmed:'A complete save is not confirmed. Check WeChat drafts before creating another draft.', deliveryIncomplete:'Sending did not complete. Retry sending to check and recover; the original is retained.', deliveryUnavailable:'The original WeChat draft is unavailable. Check drafts and publication history.', deliveryLocked:'Another task is using this draft. Try again shortly.', deliveryReuse:'Verifying the existing draft…', deliveryDone:'Draft saved and verified. Check its formatting.', deliveryCancelled:'Cancelled. WeChat may retain an unfinished draft.', deliveryFailed:'Sending did not complete. Your local draft is retained.', deliveryNoRuntime:'WeChat delivery runtime is unavailable.', deliveryBackground:'Sending continues after leaving this page. Return to check its status.' });
  Object.assign(messages['zh-CN'], {deliveryClose:'关闭发送窗口'});
  Object.assign(messages['en-US'], {deliveryClose:'Close sending window'});
  Object.assign(messages["zh-CN"], {"runtimeTitle": "检查自动发送所需的工具", "runtimeHelp": "复制内容包含本次检查结果和安装命令，交给 Agent 即可。", "runtimeCopy": "复制安装命令", "runtimeAgent": "复制给 Agent 安装", "runtimeCheck": "重新检查", "runtimeChecking": "正在检查本机 Node.js 和浏览器…", "runtimeMissing": "部分工具尚不可用。", "runtimeCheckFailed": "检查未完成，请重试；不会自动安装。", "runtimeCopied": "已复制。完成后请重新检查。", "runtimeCopyFailed": "复制失败，请重试，或切换到手动安装后选择并复制命令。", "runtimeAgentPrompt": "以下检查结果由 NUTBOOK 提供，请先核对当前环境，不要重复安装 Node 或浏览器。缺少 Node 时安装系统 Node.js 22 或 24；浏览器验证失败时先诊断，不要另装一套。下载前告知预计流量和磁盘占用，经我确认后执行。不要修改项目文件、默认浏览器或登录资料，不要发送草稿。完成后提醒我回到 NUTBOOK 重新检查：", "runtimeAgentPreview": "请帮我配置 NUTBOOK 自动发送所需的工具。优先使用本机已有程序，只补缺失项；安装前请告知下载量和空间占用，等我确认后再执行。", "runtimeFootnote": "仅补缺失项；安装不会登录账号或发送草稿。", "runtimeManual": "手动安装", "runtimeManualHelp": "先按检查结果准备系统 Node.js 22 或 24。下方命令会复用已有程序，仅在缺少浏览器时补装共享 Chromium。", "runtimeAgentCopied": "已复制检查结果，粘贴给 Agent 即可。", "runtimeAgentTab": "交给 Agent", "runtimeMethod": "安装方式", "runtimeCopyHelp": "不安装也可在预览中复制草稿，手动粘贴到平台。", "runtimeNode": "Node.js", "runtimeBrowser": "浏览器", "runtimeReadyState": "可复用", "runtimeAvailableState":"已找到，发送时验证", "runtimeMissingState": "未找到", "runtimeIncompatibleState": "不兼容或验证失败", "runtimeUncheckedState": "待 Node 可用后检查", "runtimeNodeSize": "缺少兼容 Node：请安装系统 Node.js 22 或 24，预计下载 30–60 MB、占用 80–150 MB；浏览器用量检查后确定。", "runtimeBrowserSize": "浏览器：下载约 150–250 MB，占用约 400–600 MB（共享缓存）。", "runtimeRepair": "已有程序验证失败，请先更新或诊断；不会重复安装。", "runtimeXMissing": "X 需要 Google Chrome，请先安装系统 Chrome；不会另装 Chromium。体积以 Chrome 安装页为准。", "runtimeDriverInvalid": "发布驱动损坏，请重新安装 NUTBOOK。"});
  Object.assign(messages["en-US"], {"runtimeTitle": "Check tools for automatic delivery", "runtimeHelp": "The copied instructions include these check results and the setup command. Paste them into your agent, then return to check again.", "runtimeCopy": "Copy install command", "runtimeAgent": "Copy setup for agent", "runtimeCheck": "Check again", "runtimeChecking": "Checking local Node.js and browser…", "runtimeMissing": "Some tools are not available yet.", "runtimeCheckFailed": "Check did not finish. Try again; nothing is installed automatically.", "runtimeCopied": "Copied. Check again when finished.", "runtimeCopyFailed": "Copy failed. Try again, or switch to manual setup to select and copy the command.", "runtimeAgentPrompt": "NUTBOOK provided the checks below. Verify the current environment before acting; do not install duplicate Node or browsers. If Node is missing, install system Node.js 22 or 24. Diagnose browser verification failures before adding another browser. With my confirmation, proceed only after explaining estimated download and disk usage. Do not modify project files, the default browser or login profiles, and do not send drafts. Remind me to return to NUTBOOK and check again:", "runtimeAgentPreview": "Please help me set up NUTBOOK for automatic delivery. Reuse existing tools and add only missing items. Explain download and disk usage, then wait for my confirmation before installing.", "runtimeFootnote": "Only missing items are installed; setup does not sign in or send drafts.", "runtimeManual": "Install manually", "runtimeManualHelp": "Use system Node.js 22 or 24 as indicated above. This command reuses existing tools and installs shared Chromium only when no browser is found.", "runtimeAgentCopied": "Checks copied. Paste them into your agent.", "runtimeAgentTab": "Ask your agent", "runtimeMethod": "Setup method", "runtimeCopyHelp": "You can also copy your draft from the preview and paste it into a platform without setup.", "runtimeNode": "Node.js", "runtimeBrowser": "Browser", "runtimeReadyState": "Ready to reuse", "runtimeAvailableState":"Found; checked when sending", "runtimeMissingState": "Not found", "runtimeIncompatibleState": "Incompatible or verification failed", "runtimeUncheckedState": "Check after Node is available", "runtimeNodeSize": "Compatible Node is missing: install system Node.js 22 or 24. Estimate: 30–60 MB download, 80–150 MB disk; browser requirements are checked afterward.", "runtimeBrowserSize": "Only the browser is missing. Estimate: 150–250 MB download, 400–600 MB disk in the shared cache.", "runtimeRepair": "An existing tool failed verification. Update or diagnose it first; no duplicate is installed.", "runtimeXMissing": "X needs system Google Chrome. Install Chrome first; a separate Chromium is not installed. See Chrome setup for its size.", "runtimeDriverInvalid": "The publishing driver is damaged. Reinstall NUTBOOK."});
  let active = null;
  let openGeneration = 0;
  const styleMap = {
    h1: 'font-size:32px;font-weight:700;margin:24px 0;color:#000;line-height:40px;letter-spacing:-0.02em;',
    h2: 'font-size:24px;font-weight:600;margin:32px 0 16px;color:#000;line-height:32px;letter-spacing:-0.01em;',
    h3: 'font-size:19px;font-weight:700;margin:24px 0 14px;line-height:28.5px;',
    p: 'margin:0 0 18px;line-height:28.8px;',
    blockquote: 'margin:18px 0;padding:8px 16px;border-left:3px solid #7e7576;color:#555;background:#f3f3f5;',
    pre: 'white-space:pre-wrap;overflow-wrap:anywhere;padding:16px;background:#f4f4f4;border-radius:6px;font-size:13px;line-height:20.8px;',
    code: 'font-family:monospace;background:#f4f4f4;font-size:14px;',
    table: 'border-collapse:collapse;width:100%;font-size:14px;margin:18px 0;',
    th: 'border:1px solid #ddd;padding:8px;background:#f4f4f4;text-align:left;',
    td: 'border:1px solid #ddd;padding:8px;',
    img: 'max-width:100%;height:auto;display:block;margin:18px auto;',
    li: 'margin:6px 0;line-height:28.8px;',
    a: 'color:#1a1c1d;text-decoration:underline;'
  };
  Object.assign(messages['zh-CN'], {sendX:'发送到 X 草稿箱',deliveryXIntro:'将打开 Chrome 上传并保存 X 草稿，不会发布。首次需登录，发送期间请勿关闭浏览器。',rememberX:'仅在本机保持 X 登录',deliveryXLogin:'请在浏览器登录 X，完成后点击“已登录，继续”。',deliveryXContinue:'已登录，继续',xLoginIncomplete:'未检测到 X 登录完成。请先在浏览器进入 X 首页。',xBrowserClosed:'浏览器已关闭，请重新发送。',xChromeRequired:'请先安装 Google Chrome，再发送 X 草稿。'});
  Object.assign(messages['en-US'], {sendX:'Send to X drafts',deliveryXIntro:'Chrome will upload and save your X draft without publishing. Sign in on first use and keep Chrome open while sending.',rememberX:'Keep X signed in on this device',deliveryXLogin:'Sign in to X in the browser, then click “Signed in, continue”.',deliveryXContinue:'Signed in, continue',xLoginIncomplete:'X sign-in is not complete. Open the X home page in the browser first.',xBrowserClosed:'The browser was closed. Send again to continue.',xChromeRequired:'Install Google Chrome to send X drafts.'});
  function text(key) { return (messages[active?.bridge.language() || active?.language] || messages['zh-CN'])[key]; }
  Object.assign(messages['zh-CN'], {copyBody:'复制正文',gifClipboardUnavailable:'当前浏览器无法复制 GIF 原图，请使用发送草稿或手动上传原文件。'});
  Object.assign(messages['en-US'], {copyBody:'Copy body',gifClipboardUnavailable:'This browser cannot copy GIF files. Send the draft or upload the original file manually.'});
  function labelKey(label) { return Object.entries(messages[active?.bridge.language() || active?.language] || messages['zh-CN']).find(([,value]) => value === label)?.[0]; }
  function element(tag, label, attrs = {}) {
    const node = document.createElement(tag);
    if (label) { node.textContent = label; const key = labelKey(label); if (key) node.dataset.formattingLabel = key; }
    Object.entries(attrs).forEach(([key, value]) => node.setAttribute(key, value));
    if (attrs['aria-label']) { const key = labelKey(attrs['aria-label']); if (key) node.dataset.formattingAria = key; }
    return node;
  }
  function button(label, action) {
    const node = element('button', label, { type: 'button', title: label, 'aria-label': label });
    node.addEventListener('click', action);
    return node;
  }
  Object.assign(messages['zh-CN'], { save: '保存', saveChoiceTitle: '保存稿件微调', saveChoiceHelp: '覆盖原稿，或将本次微调另存为 Markdown 副本。', overwriteSource: '覆盖原稿', saveCopy: '另存副本', cancelSave: '取消', continueEditing: '继续编辑', discardChanges: '放弃修改', saveCopyDone: '副本已保存；下次进入仍读取原稿。', sourceConflict: '原稿已被外部修改。请另存副本以保留本次微调。', preferencesFailed: '稿件已保存，但排版设置保存失败；当前编辑仍保留：' });
  Object.assign(messages['en-US'], { save: 'Save', saveChoiceTitle: 'Save article edits', saveChoiceHelp: 'Update the original, or save these edits as a Markdown copy.', overwriteSource: 'Overwrite original', saveCopy: 'Save a copy', cancelSave: 'Cancel', continueEditing: 'Keep editing', discardChanges: 'Discard changes', saveCopyDone: 'Copy saved. Next time the original will be loaded.', sourceConflict: 'The original changed externally. Save a copy to keep these edits.', preferencesFailed: 'Article saved, but formatting preferences could not be saved. Edits are retained: ' });
  Object.assign(messages['zh-CN'], { weiboImageRejected: '微博图片上传未完成；稿件尚未完整发送。失败图片：' });
  Object.assign(messages['en-US'], { weiboImageRejected: 'Weibo image upload was rejected; the article is incomplete. Failed image: ' });
  Object.assign(messages['zh-CN'], { deliveryProcessingImages:'正在处理图片…', xOrderUnconfirmed:'媒体顺序核对未通过，请查看草稿；本地发布稿仍保留。', xIdentityUnavailable:'缺少此次发送的媒体凭据，无法自动确认顺序；请查看草稿人工核对。', xImageIncomplete: 'X 图片插入未完成。失败图片：', xResetIncomplete: '旧草稿正文未能清空并确认保存，已停止发送，避免叠加内容。', xSaveIncomplete: 'X 尚未确认全文和全部图片已保存；请检查草稿完整性。' });
  Object.assign(messages['en-US'], { deliveryProcessingImages:'Processing images…', xOrderUnconfirmed:'Media order could not be confirmed. Check the draft; your local publishing draft is retained.', xIdentityUnavailable:'The original media receipts are unavailable. Please check the existing draft manually.', xImageIncomplete: 'X image insertion did not complete. Failed image: ', xResetIncomplete: 'The previous draft body could not be cleared and confirmed saved. Sending stopped to avoid duplicate content.', xSaveIncomplete: 'X has not confirmed that the entire article and all images were saved. Check the draft for missing content.' });
  const icons = {summary:'M3 3h10M3 6h10M3 9h7M3 12h5', weibo: 'M11 3a3 3 0 0 1 3 3M11 1a5 5 0 0 1 5 5M12.5 8c1.3.7 1.5 1.5 1.1 2.5-.6 1.8-3.5 3.1-6.5 3.1S1.8 12.2 2 10.4c.1-1.4 1.9-3.7 3.6-4.6.8-.4 1.2-.1 1 .7l-.2.8c1.7-.7 3.5-1.1 4-.4.3.4 0 .9-.3 1.3M9.8 10.2c0 1.2-1.4 2.1-3.1 2.1s-2.9-.7-2.9-1.8 1.4-2 3.1-2 2.9.6 2.9 1.7ZM6 10.5h.01', plus: 'M8 3v10M3 8h10', wechat: 'M9.5 9.5a4 4 0 0 1-2 .5 5 5 0 0 1-1.8-.3L3.5 11l.4-2A3.6 3.6 0 0 1 2 6c0-2.2 2.1-4 4.8-4s4.7 1.6 4.7 3.7M14 10c0-1.8-1.8-3.2-4-3.2S6 8.2 6 10s1.8 3.2 4 3.2c.5 0 1-.1 1.4-.2l1.9 1-.3-1.6a3 3 0 0 0 1-2.4Z', x: 'M3 2.5h3l7 11h-3zM13 2.5 3 13.5', undo: 'M6 3 2.5 6.5 6 10M2.5 6.5H9a4 4 0 0 1 0 8', 'save': 'M3.5 2.5h6.8l3.2 3.2V13a.5.5 0 0 1-.5.5H3a.5.5 0 0 1-.5-.5V3a.5.5 0 0 1 .5-.5ZM5 2.5v3.5h5V2.5M5 13.5V10h6v3.5', 'copy': 'M6 6h7.5v7.5H6zM10 6V2.5H2.5V10H6', 'back': 'M7 3.5 2.5 8 7 12.5M2.5 8h11', 'image': 'M4 2.5h8A1.5 1.5 0 0 1 13.5 4v8a1.5 1.5 0 0 1-1.5 1.5H4A1.5 1.5 0 0 1 2.5 12V4A1.5 1.5 0 0 1 4 2.5ZM3 12l3.5-3.5 2.5 2.5 2-2 2.5 2.5M6 5.5a.75.75 0 1 0 0 1.5.75.75 0 0 0 0-1.5Z', 'theme': 'M8 2a6 6 0 1 0 0 12h.7a1.4 1.4 0 0 0 .7-2.6 1.4 1.4 0 0 1 .6-2.6h2a2 2 0 0 0 2-2A5.4 5.4 0 0 0 8 2ZM4.5 6.5h.01M6.5 4h.01M10 4h.01M12 6h.01', 'source': 'M5.5 4 2 8l3.5 4M10.5 4 14 8l-3.5 4M9 2.5l-2 11', 'draft': 'M11 2.5 13.5 5 6 12.5l-3.2.7.7-3.2ZM9.8 3.7l2.5 2.5', 'close': 'M4 4l8 8M4 12l8-8', 'retry': 'M13.5 3.5V7H10M13.5 7a5.5 5.5 0 1 0-1 4.5', 'phone': 'M5 2h6a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V3a1 1 0 0 1 1-1ZM7.5 11.5h1', 'help': 'M8 2.5a5.5 5.5 0 1 0 0 11 5.5 5.5 0 0 0 0-11ZM8 7v4M8 5h.01'};
  icons.send = 'M2 8 14 2l-4 12-3-5-5-1ZM7 9l7-7';
  function iconButton(key, label, action) {
    const node = button(label, action);
    node.className = 'formatting-icon';
    node.removeAttribute('title');
    node.textContent = '';
    const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
    svg.setAttribute('viewBox', '0 0 16 16'); svg.setAttribute('aria-hidden', 'true');
    const path = document.createElementNS(svg.namespaceURI, 'path'); path.setAttribute('d', icons[key]); svg.append(path);
    node.append(svg, element('span', label, { class: 'formatting-tooltip', role: 'tooltip' }));
    return node;
  }
  function uniqueId() { return crypto.randomUUID?.() || [...crypto.getRandomValues(new Uint8Array(16))].map(n => n.toString(16).padStart(2, '0')).join(''); }
  const themeRules = {
  "base": [
    [
      "img",
      "max-width:100%;height:auto;display:block;margin:32px auto"
    ],
    [
      "",
      "margin:0 auto;overflow-wrap:anywhere;font-size:17px;line-height:1.8;color:#1a1c1d;padding:24px;max-width:680px;font-family:Inter,\"PingFang SC\",sans-serif"
    ],
    [
      "h1",
      "font-size:32px;line-height:1.3;margin:8px 0 32px;font-weight:600;letter-spacing:-.02em"
    ],
    [
      "h2",
      "font-size:24px;line-height:1.4;margin:40px 0 16px;font-weight:600"
    ],
    [
      "p",
      "margin:0 0 24px"
    ],
    [
      "ul",
      "padding-left:24px;margin:24px 0"
    ],
    [
      "ol",
      "padding-left:24px;margin:24px 0"
    ],
    [
      "li",
      "margin:12px 0"
    ],
    [
      "blockquote",
      "margin:32px 0;padding:16px 24px;border-left:2px solid #7e7576;color:#4c4546"
    ],
    [
      "pre",
      "white-space:pre-wrap;padding:24px;background:#eeeef0;border-radius:8px;font:14px/1.7 Menlo,monospace"
    ],
    [
      "code",
      "font-family:Menlo,monospace"
    ],
    [
      "a",
      "color:inherit;text-decoration:underline"
    ],
    [
      "table",
      "width:100%;border-collapse:collapse"
    ],
    [
      "th",
      "padding:12px;text-align:left;border-bottom:1px solid #cfc4c5"
    ],
    [
      "td",
      "padding:12px;text-align:left;border-bottom:1px solid #cfc4c5"
    ]
  ],
  "simple": [
    [
      "",
      "background:#f5f5f7;color:#737379;max-width:640px"
    ],
    [
      "h1",
      "color:#1a1c1d"
    ],
    [
      "h2",
      "color:#1a1c1d"
    ],
    [
      "strong",
      "color:#1a1c1d"
    ],
    [
      "blockquote",
      "border:0;text-align:center;color:#1a1c1d;font-weight:500;padding:24px 16px"
    ],
    [
      "pre",
      "background:#eeeef0"
    ]
  ],
  "reading": [
    [
      "",
      "max-width:664px;color:#252525"
    ],
    [
      "h1",
      "font-weight:700"
    ],
    [
      "h2",
      "font-weight:700"
    ],
    [
      "blockquote",
      "background:#f3f3f5;border-left:3px solid #1a1c1d"
    ],
    [
      "th",
      "background:#f3f3f5"
    ]
  ],
  "tech": [
    [
      "",
      "max-width:616px;padding:32px 24px 56px"
    ],
    [
      "h1",
      "text-align:center;font-weight:400;letter-spacing:.1em;font-size:28px;margin:24px 0 48px"
    ],
    [
      "h2",
      "font-size:20px;font-weight:400;letter-spacing:.06em;margin:48px 0 24px"
    ],
    [
      "p",
      "margin-bottom:36px;color:#5e5e63;line-height:2.2"
    ],
    [
      "blockquote",
      "border:0;text-align:center;font-size:15px;letter-spacing:.05em;margin:40px 0"
    ],
    [
      "li",
      "margin:20px 0"
    ]
  ],
  "newspaper": [
    [
      "",
      "background:#faf9f5;font-family:Georgia,\"Songti SC\",serif;color:#292929"
    ],
    [
      "h1",
      "font-size:34px;font-weight:400;text-align:center;letter-spacing:0;margin:16px 0 32px"
    ],
    [
      "h2",
      "font-size:25px;font-weight:400;text-align:center;border-block:1px solid #4c4546;padding:12px 0;font-style:italic"
    ],
    [
      "p",
      "text-indent:2em;text-align:justify;line-height:1.9"
    ],
    [
      "blockquote",
      "border:0;border-block:1px solid #7e7576;text-align:center;font-style:italic;padding:24px 16px"
    ],
    [
      "pre",
      "border:1px solid #7e7576;border-radius:0;background:transparent"
    ]
  ],
  "fine": [
    [
      "",
      "max-width:600px;color:#4c4546"
    ],
    [
      "h1",
      "font-size:25px;font-weight:400;letter-spacing:.12em;border-bottom:1px solid #cfc4c5;padding-bottom:24px"
    ],
    [
      "h2",
      "font-size:19px;letter-spacing:.08em;font-weight:500;border-block:1px solid #cfc4c5;background:#f9f9fb;padding:12px 0"
    ],
    [
      "blockquote",
      "border:1px solid #cfc4c5;font-size:15px;padding:20px"
    ],
    [
      "pre",
      "background:#2f3132;color:#f0f0f2;border-radius:0"
    ],
    [
      "th",
      "border:1px solid #cfc4c5"
    ],
    [
      "td",
      "border:1px solid #cfc4c5"
    ]
  ],
  "minimal": [
    [
      "",
      "background:#f7f7f9;max-width:624px;color:#707075;font-weight:300"
    ],
    [
      "h1",
      "font-size:38px;font-weight:300;line-height:1.25;letter-spacing:-.03em;color:#1a1c1d;margin:24px 0 40px"
    ],
    [
      "h2",
      "font-size:27px;font-weight:300;color:#1a1c1d;margin-top:48px"
    ],
    [
      "p",
      "line-height:1.65;margin-bottom:28px"
    ],
    [
      "blockquote",
      "text-align:center;border:0;font-weight:300;font-size:19px;color:#1a1c1d;margin:40px 0"
    ],
    [
      "strong",
      "font-weight:500;color:#1a1c1d"
    ]
  ]
};
  const themeDefaults = {
    simple: { size:17, leading:1.7, radius:8 }, reading: { size:17, leading:1.8, radius:8 },
    tech: { size:16, leading:2.2, radius:8 }, newspaper: { size:17, leading:1.9, radius:0 },
    fine: { size:16, leading:1.85, radius:0 }, minimal: { size:17, leading:1.65, radius:8 }
  };
  function settings(s) {
    const theme = Object.hasOwn(themeDefaults, s.data.settings?.theme) ? s.data.settings.theme : 'simple';
    return { ...themeDefaults[theme], ...s.data.settings, theme };
  }
  function applyTheme(s, section, pref = settings(s)) {
    for (const [selector, declarations] of [...themeRules.base, ...themeRules[pref.theme]]) {
      const nodes = selector ? section.querySelectorAll(selector) : [section];
      for (const node of nodes) node.style.cssText += ';' + declarations;
    }
    section.style.fontSize = `${pref.size}px`;
    section.style.lineHeight = `${pref.size * pref.leading}px`;
    section.querySelectorAll('p,li').forEach(node => {
      node.style.fontSize = `${pref.size}px`;
      node.style.lineHeight = `${pref.size * pref.leading}px`;
    });
    // Explicit line heights survive platform cleaning without changing their scale.
    for (const node of section.querySelectorAll('*')) {
      if (/^\d+(?:\.\d+)?$/.test(node.style.lineHeight)) {
        const size = parseFloat(node.style.fontSize) || pref.size;
        node.style.lineHeight = `${Number((size * Number(node.style.lineHeight)).toFixed(2))}px`;
      }
    }
    section.querySelectorAll('pre code').forEach(node => { node.style.background = 'transparent'; node.style.color = 'inherit'; });
    section.querySelectorAll('img').forEach(node => { node.style.borderRadius = `${pref.radius}px`; });
    section.querySelectorAll('[align]').forEach(node => { node.style.textAlign = node.getAttribute('align'); });
    // Reference sections use compact type after theme sizing, including exports.
    for (const heading of section.querySelectorAll('h2,h3,h4,h5,h6')) {
      if (!/^(?:参考文献|参考链接|参考资料|references|bibliography)\s*[:：]?$/i.test(heading.textContent.trim())) continue;
      const compact = node => {
        for (const child of [node, ...node.querySelectorAll('*')]) {
          child.style.fontSize = '13px';
          child.style.lineHeight = '20.8px';
        }
      };
      compact(heading);
      const level = Number(heading.tagName.slice(1));
      for (let node = heading.nextElementSibling; node; node = node.nextElementSibling) {
        if (/^H[1-6]$/.test(node.tagName) && Number(node.tagName.slice(1)) <= level) break;
        compact(node);
      }
    }
  }
  function current(s) { return active === s && s.root.isConnected; }
  function flush(s) {
    if (s.importing) throw new Error(text('importBusy'));
    if (s.composing || s.summaryComposing) throw new Error(text('compose'));
    s.data.markdown = s.editor ? s.editor.getMarkdown() : s.fallback.value;
    return s.data.markdown;
  }
  function snapshotSerialized(markdown, pref, metadata) {
    return JSON.stringify({ markdown, settings: Object.fromEntries(Object.entries(pref).sort(([a],[b]) => a.localeCompare(b))), metadata: { wechat: metadata?.wechat || '', weibo: metadata?.weibo || '' } });
  }
  function serialized(s) { return snapshotSerialized(s.data.markdown, settings(s), s.data.metadata); }
  function updateState(s) { s.status.textContent = serialized(s) === s.baseline ? text('saved') : text('dirty'); }
  function dispose(s) {
    clearTimeout(s.timer);
    if (s.deliveryPanel?.open) s.deliveryPanel.close();
    for (const requestId of s.networkRequests) s.bridge.invoke('cancel_formatting_image', { requestId }).catch(() => {});
    s.generation++;
    s.editor?.destroy?.();
    s.root.remove();
    s.cancelSummary?.();
    if (active === s) active = null;
  }
  function inlineHtml(html) {
    const template = document.createElement('template');
    template.innerHTML = html;
    template.content.querySelectorAll('script,style,iframe,object,embed,form,input,button,link,meta').forEach(n => n.remove());
    // Flatten only validated alignment wrappers so headings remain direct children.
    template.content.querySelectorAll('div[align]').forEach(wrapper => {
      const align = wrapper.getAttribute('align');
      if (!['center', 'right'].includes(align)) return;
      for (const child of wrapper.children) child.setAttribute('align', align);
      wrapper.replaceWith(...wrapper.childNodes);
    });
    template.content.querySelectorAll('*').forEach(node => {
      [...node.attributes].forEach(attr => {
        if (!(attr.name === 'align' && ['center', 'right'].includes(attr.value) && /^(P|H[1-6])$/.test(node.tagName)) && !['src', 'href', 'alt', 'title', 'colspan', 'rowspan'].includes(attr.name)) node.removeAttribute(attr.name);
      });
      for (const attr of ['src', 'href']) {
        const value = node.getAttribute(attr);
        if (value && (attr === 'href' ? !/^(https?:|mailto:|#)/i.test(value.trim()) : /^(?:javascript|vbscript|file|blob):/i.test(value.trim()))) node.removeAttribute(attr);
      }
      const style = styleMap[node.tagName.toLowerCase()];
      if (style) node.setAttribute('style', style);
    });
    // Remove network/local sources while still in inert template content.
    template.content.querySelectorAll('img').forEach(img => {
      img.setAttribute('data-original-src', img.getAttribute('src') || '');
      img.removeAttribute('src');
    });
    const section = element('section', '', { style: 'font-family:-apple-system,BlinkMacSystemFont,sans-serif;font-size:16px;line-height:28.8px;color:#333;overflow-wrap:anywhere;' });
    section.append(template.content);
    return section;
  }
  async function imageData(s, src) {
    if (!current(s)) throw new Error('superseded');
    const cached = s.data.assets[src] || (/^data:/i.test(src) ? src : null);
    if (cached) {
      if (!s.validatedImages.has(cached)) {
        await s.bridge.invoke('validate_formatting_image_data', { data: cached });
        if (!current(s)) throw new Error('superseded');
        s.validatedImages.add(cached);
        s.editor?.refreshImageSources?.();
      }
      return cached;
    }
    if (s.imageFailures?.has(src)) throw new Error(s.imageFailures.get(src));
    if (s.imageRequests?.has(src)) return s.imageRequests.get(src);
    const remote = /^https?:\/\//i.test(src) || src.startsWith('//');
    if (!remote && /^[a-z][a-z\d+.-]*:/i.test(src)) throw new Error(text('imageError'));
    const request = (async () => {
    let data;
    const requestId = uniqueId();
    if (remote) { s.networkRequests.add(requestId); s.status.textContent = text('importBusy'); }
    try { data = await s.bridge.invoke(remote ? 'fetch_formatting_image' : 'read_formatting_image', remote ? { src: src.startsWith('//') ? `https:${src}` : src, requestId } : { itemId: s.id, src }); }
    catch (error) { s.imageFailures?.set(src, s.bridge.error(error)); throw error; }
    finally { s.networkRequests.delete(requestId); if (current(s) && !s.importing) updateState(s); }
    if (!current(s)) throw new Error('superseded');
    const total = Object.values(s.data.assets).reduce((sum, value) => sum + value.length, 0) + data.length;
    if (total > 32 * 1024 * 1024) throw new Error(text('tooLarge'));
    s.validatedImages.add(data);
    s.data.assets[src] = data;
    s.editor?.refreshImageSources?.();
    updateState(s);
    return data;
    })();
    s.imageRequests?.set(src, request);
    try { return await request; } finally { s.imageRequests?.delete(src); }
  }
  function retainLinkAddresses(section) {
    const urls = new Map();
    for (const anchor of section.querySelectorAll('a[href]')) {
      const href = anchor.getAttribute('href');
      if (!/^https?:\/\//i.test(href)) continue;
      let number = urls.get(href);
      if (!number) { number = urls.size + 1; urls.set(href, number); }
      anchor.after(element('span', `[${number}]`, { style: 'font-size:12px;line-height:28.8px;color:#666;' }));
    }
    if (!urls.size) return;
    section.append(element('h3', text('references'), { style: styleMap.h3 }));
    for (const [url, number] of urls) {
      // Literal text survives even if the platform removes the anchor element.
      section.append(element('p', `[${number}] ${url}`, { style: styleMap.p }));
    }
  }
  async function convert(s, markdown, pref = settings(s), platform = 'wechat') {
    const html = await s.bridge.invoke('render_formatting_markdown', { markdown });
    if (!current(s)) throw new Error('superseded');
    const section = inlineHtml(html);
    if (platform === 'wechat') retainLinkAddresses(section);
    const errors = [];
    // Serial conversion bounds peak memory and avoids duplicate resource reads.
    for (const img of section.querySelectorAll('img')) {
      if (!current(s)) throw new Error('superseded');
      const src = img.getAttribute('data-original-src') || '';
      img.removeAttribute('data-original-src');
      try { img.setAttribute('src', await imageData(s, src)); }
      catch (error) { img.removeAttribute('src'); img.alt = `${text('imageError')}${src}`; errors.push(`${src}: ${s.bridge.error(error)}`); }
    }
    if (platform === 'wechat') applyTheme(s, section, pref);
    else {
      const title = section.querySelector(':scope > h1');
      section.dataset.articleTitle = title?.textContent.trim() || '';
      title?.remove();
      section.removeAttribute('style');
      section.querySelectorAll('[style]').forEach(node => node.removeAttribute('style'));
      // Keep each list item's text beside its marker in paste importers.
      section.querySelectorAll('li > p').forEach(node => node.replaceWith(...node.childNodes));
    }
    return { section, errors };
  }
  async function preview(s) {
    const generation = ++s.generation;
    try {
      const markdown = flush(s);
      updateState(s);
      if (s.mode === 'x') { await xPreview(s,markdown,generation); return; }
      if (s.mode === 'weibo') { await weiboPreview(s,markdown,generation); return; }
      const result = await convert(s, markdown);
      if (!current(s) || s.generation !== generation || s.data.markdown !== markdown) return;
      const top = s.preview.scrollTop;
      const heading = result.section.querySelector(':scope > h1');
      const titleRow = element('div','',{class:'formatting-article-title'});
      titleRow.append(heading || element('h1',text('wechatNoTitle')),iconButton('copy',text('copyTitle'),()=>copyArticleTitle(s,'wechat')));
      result.section.prepend(titleRow,bodyCopyTools(s,'wechat'));
      s.preview.replaceChildren(result.section);
      s.preview.scrollTop = top;
      s.retryButton.hidden = !result.errors.length;
      s.errors.textContent = result.errors.length ? `${text('failedImages')}\n${result.errors.join('\n')}` : '';
    } catch (error) { if (current(s) && s.generation === generation) s.errors.textContent = String(error.message || error); }
  }
  function schedule(s) {
    clearTimeout(s.timer);
    s.timer = setTimeout(() => { if (current(s) && !s.composing) preview(s); }, 220);
  }
  async function chooseSave(s, leaving = false) {
    if (s.bridge.chooseSave) return s.bridge.chooseSave({ leaving });
    const dialog = element('dialog', '', { class: 'confirm-card formatting-save-dialog', 'aria-labelledby': 'formattingSaveTitle', 'aria-describedby': 'formattingSaveHelp' });
    dialog.append(
      element('h3', text('saveChoiceTitle'), { id: 'formattingSaveTitle', class: 'confirm-title' }),
      element('p', text('saveChoiceHelp'), { id: 'formattingSaveHelp', class: 'confirm-message' })
    );
    const actions = element('div', '', { class: 'confirm-actions markdown-close-confirm-actions' });
    const result = new Promise(resolve => {
      const done = choice => { dialog.close(); dialog.remove(); resolve(choice); };
      dialog.addEventListener('cancel', event => { event.preventDefault(); done('continue'); });
      for (const [choice, key] of [['continue', leaving ? 'continueEditing' : 'cancelSave'], ...(leaving ? [['discard', 'discardChanges']] : []), ['copy', 'saveCopy'], ['overwrite', 'overwriteSource']]) {
        const action = button(text(key), () => done(choice));
        action.className = choice === 'overwrite' ? 'button button-primary' : 'button button-secondary';
        action.removeAttribute('title');
        actions.append(action);
      }
    });
    dialog.append(actions); s.root.append(dialog); dialog.showModal();
    actions.querySelector('button').focus();
    return result;
  }
  async function save(choice) {
    const s = active;
    if (!s || s.saving) return false;
    s.saving = true;
    s.saveButton.disabled = true;
    let bodySaved = false, committingBody = false;
    try {
      const markdown = flush(s);
      if (markdown !== s.bodyBaseline) {
        if (!['overwrite', 'copy'].includes(choice)) choice = await chooseSave(s);
        if (!['overwrite', 'copy'].includes(choice) || !current(s)) return false;
      }
      const pref = settings(s);
      const metadata = structuredClone(s.data.metadata || {});
      // Freeze a complete content+resource snapshot. Edits during I/O remain dirty.
      await convert(s, markdown, pref);
      if (!current(s)) return false;
      const data = JSON.parse(JSON.stringify({ ...s.data, markdown, settings: pref, metadata }));
      s.persisting = true;
      if (markdown !== s.bodyBaseline) {
        committingBody = true;
        const committed = await s.bridge.invoke('commit_formatting_markdown', { itemId: s.id, markdown, expectedSource: s.sourceAtOpen, assets: data.assets, saveCopy: choice === 'copy' });
        if (!committed || !current(s)) return false;
        // A durable body save is acknowledged independently of preference storage.
        s.bodyBaseline = markdown;
        bodySaved = true; committingBody = false;
        if (committed.overwritten) {
          s.sourceAtOpen = committed.source;
          s.data.source = committed.source;
          data.source = committed.source;
          s.originalPromise = null;
          await s.bridge.sourceSaved?.(committed);
          if (s.originalVisible) await s.refreshOriginal?.();
        } else s.errors.textContent = text('saveCopyDone');
      }
      const revision = await s.bridge.invoke('save_formatting_draft', { itemId: s.id, expectedRevision: s.revision, draft: data });
      if (!current(s)) return false;
      s.revision = revision;
      s.baseline = snapshotSerialized(markdown, pref, metadata);
      flush(s);
      updateState(s);
      return true;
    } catch (error) {
      if (current(s)) {
        const message = s.bridge.error(error);
        s.errors.textContent = committingBody && /edit.?conflict/i.test(message) ? text('sourceConflict') : text(bodySaved ? 'preferencesFailed' : 'conflict') + message;
      }
      return false;
    } finally { s.saving = false; s.persisting = false; s.saveButton.disabled = false; }
  }
  async function leave(id) {
    openGeneration++;
    const s = active;
    if (!s || (id != null && s.id !== id)) return true;
    if (s.leaving) return s.leaving;
    s.leaving = (async () => {
      try {
        if (s.importing && !s.composing) s.data.markdown = s.editor ? s.editor.getMarkdown() : s.fallback.value; else flush(s);
        if (s.saving) return false;
        if (serialized(s) !== s.baseline || s.importing) {
          const bodyChanged = s.data.markdown !== s.bodyBaseline;
          const choice = bodyChanged ? await chooseSave(s, true) : await s.bridge.confirm(`${s.name} · ${text('draft')}`);
          if (choice === 'continue') return false;
          if (['save', 'overwrite', 'copy'].includes(choice)) {
            if (!(await save(choice))) return false;
            // Input can continue during I/O. Do not exit with a newer unsaved edit.
            flush(s);
            if (serialized(s) !== s.baseline) return false;
          }
        }
        dispose(s);
        s.bridge.restore();
        return true;
      } catch (error) { s.errors.textContent = error.message; return false; }
    })();
    const result = await s.leaving;
    s.leaving = null;
    return result;
  }
  function plainText(section) {
    const clone = section.cloneNode(true);
    clone.querySelectorAll('br').forEach(n => n.replaceWith('\n'));
    clone.querySelectorAll('td,th').forEach(n => n.append('\t'));
    clone.querySelectorAll('p,h1,h2,h3,h4,h5,h6,li,pre,blockquote,tr').forEach(n => n.append('\n\n'));
    clone.querySelectorAll('img').forEach(n => n.replaceWith(n.alt || ''));
    return clone.textContent.replace(/\n{3,}/g, '\n\n').trim();
  }
  // Convert an inert rendered document, independently of WeChat themes.
  function xArticle(html) {
    const section = inlineHtml(html);
    const heading = [...section.children].find(node => node.tagName === 'H1');
    const title = heading?.textContent.trim() || '';
    heading?.remove();
    const images = [];
    // Standalone paragraphs preserve insertion boundaries through rich paste.
    // Re-query because splitting a paragraph may clone later inline images.
    let image;
    while ((image = section.querySelector('img'))) {
      const index = images.length + 1;
      const alt = image.alt.trim() || text('xImage');
      images.push({ src:image.getAttribute('data-original-src') || '', alt, index });
      const marker = element('p', `[${text('imagePosition')} ${index}: ${alt}]`);
      images[images.length-1].marker = marker;
      const paragraph = image.closest('p');
      if (paragraph) {
        const before = document.createRange(); before.selectNodeContents(paragraph); before.setEndBefore(image);
        const after = document.createRange(); after.selectNodeContents(paragraph); after.setStartAfter(image);
        const beforeParagraph = document.createElement('p'); beforeParagraph.append(before.cloneContents());
        const afterParagraph = document.createElement('p'); afterParagraph.append(after.cloneContents());
        paragraph.replaceWith(...(beforeParagraph.textContent.trim() || beforeParagraph.querySelector('img') ? [beforeParagraph] : []),marker,...(afterParagraph.textContent.trim() || afterParagraph.querySelector('img') ? [afterParagraph] : []));
      } else image.replaceWith(marker);
    }
    section.querySelectorAll('h1,h4,h5,h6').forEach(node => {
      const replacement = document.createElement(node.tagName === 'H1' ? 'h2' : 'h3');
      replacement.append(...node.childNodes); node.replaceWith(replacement);
    });
    section.querySelectorAll('pre,table').forEach(node => {
      const quote = document.createElement('blockquote');
      const value = node.tagName === 'TABLE'
        ? [...node.querySelectorAll('tr')].map(row => [...row.querySelectorAll('th,td')].map(cell => cell.textContent.trim()).join(' | ')).join('\n')
        : node.textContent;
      const lines = value.split('\n');
      lines.forEach((line,index) => { if (index) quote.append(document.createElement('br')); quote.append(document.createTextNode(line || '\u00a0')); });
      node.replaceWith(quote);
    });
    section.querySelectorAll('hr').forEach(node => node.remove());
    const allowed = new Set(['H2','H3','P','STRONG','B','EM','I','DEL','S','A','UL','OL','LI','BLOCKQUOTE','BR']);
    // Work inside-out so unknown wrappers cannot discard their children.
    [...section.querySelectorAll('*')].reverse().forEach(node => {
      const href = node.tagName === 'A' ? node.getAttribute('href') : null;
      [...node.attributes].forEach(attr => node.removeAttribute(attr.name));
      if (href && /^https?:\/\//i.test(href.trim())) node.setAttribute('href',href);
      else if (node.tagName === 'A') { node.replaceWith(...node.childNodes); return; }
      if (!allowed.has(node.tagName)) node.replaceWith(...node.childNodes);
    });
    section.removeAttribute('style');
    return { section, title, images };
  }
  function xPlain(section) {
    const clone = section.cloneNode(true);
    clone.querySelectorAll('a[href]').forEach(link => { if (link.textContent !== link.getAttribute('href')) link.append(` (${link.getAttribute('href')})`); });
    clone.querySelectorAll('li').forEach(item => item.prepend(item.parentElement.tagName === 'OL' ? `${[...item.parentElement.children].indexOf(item)+1}. ` : '• '));
    return plainText(clone);
  }
  async function writeRich(s, prepared, plain = plainText) {
    if (s.bridge.nativeClipboard) {
      const node = await prepared;
      if (!current(s)) throw new Error('superseded');
      const result = await s.bridge.invoke('write_formatting_clipboard', { html:node.innerHTML, plain:plain(node) });
      if (!result?.verified) throw new Error(text('copyError'));
    } else {
      await navigator.clipboard.write([new ClipboardItem({
        'text/html':prepared.then(node => new Blob([node.innerHTML], {type:'text/html'})),
        'text/plain':prepared.then(node => new Blob([plain(node)], {type:'text/plain'}))
      })]);
    }
  }
  async function copyX(s) {
    if (s.copying) return;
    s.copying = true; s.bodyCopyButton && (s.bodyCopyButton.disabled = true);
    s.status.textContent = text('busy');
    try {
      const markdown = flush(s);
      let imageCount = 0;
      const prepared = s.bridge.invoke('render_formatting_markdown', {markdown}).then(html => {
        if (!current(s)) throw new Error('superseded');
        const result = xArticle(html); imageCount = result.images.length;
        return result.section;
      });
      await writeRich(s,prepared,xPlain);
      if (current(s)) s.status.textContent = text('copiedX') + (imageCount ? ` · ${(imageCount === 1 ? text('xPendingOne') : text('xPending').replace('{count}',imageCount))}` : '');
    } catch (error) { if (current(s)) s.errors.textContent = `${text('copyXError')} ${s.bridge.error(error)}`; }
    finally { s.copying = false; s.bodyCopyButton && (s.bodyCopyButton.disabled = false); }
  }
  async function copyWeibo(s) {
    if (s.copying || s.composing) return;
    s.copying = true;
    s.bodyCopyButton && (s.bodyCopyButton.disabled = true);
    s.status.textContent = text('busy');
    try {
      const prepared = convert(s, flush(s), settings(s), 'weibo').then(result => {
        if (result.errors.length) throw new Error(`${text('failedImages')}\n${result.errors.join('\n')}`);
        result.section.removeAttribute('data-article-title');
        return result.section;
      });
      await writeRich(s, prepared);
      if (current(s)) s.status.textContent = text('copiedWeibo');
    } catch (error) { if (current(s)) s.errors.textContent = `${text('copyError')} ${s.bridge.error(error)}`; }
    finally { s.copying = false; s.bodyCopyButton && (s.bodyCopyButton.disabled = false); }
  }
  function bodyCopyTools(s,platform){
    const tools=element('div','',{class:'formatting-body-tools'});
    const body=iconButton('copy',text('copyBody'),()=>platform==='x'?copyX(s):platform==='weibo'?copyWeibo(s):copy(s));
    body.dataset.copyPlatform=platform;body.disabled=!!s.copying;s.bodyCopyButton=body;
    tools.append(body);return tools;
  }
  async function copyArticleTitle(s, platform = 'x') {
    if (s.copying) return;
    s.copying = true;
    try {
      const markdown = flush(s);
      const html = await s.bridge.invoke('render_formatting_markdown', {markdown});
      if (!current(s)) return;
      const title = xArticle(html).title;
      if (!title) throw new Error(text(platform === 'weibo' ? 'weiboNoTitle' : platform === 'wechat' ? 'wechatNoTitle' : 'noTitle'));
      if (s.bridge.copyText) await s.bridge.copyText(title); else await navigator.clipboard.writeText(title);
      if (current(s)) s.status.textContent = text('copiedTitle');
    } catch (error) { if (current(s)) s.errors.textContent = s.bridge.error(error); }
    finally { s.copying = false; }
  }
  async function copyXImage(s, image, button) {
    if (s.copying) return;
    s.copying = true; button.disabled = true;
    try {
      const prepared = imageData(s,image.src).then(async data => {
        if (!current(s)) throw new Error('superseded');
        if (s.bridge.nativeClipboard) return data;
        const blob = await (await fetch(data)).blob();
        if(blob.type==='image/gif'){if(window.ClipboardItem?.supports?.('image/gif'))return blob;throw new Error(text('gifClipboardUnavailable'));}
        const bitmap = await createImageBitmap(blob);
        try {
          const canvas = document.createElement('canvas'); canvas.width = bitmap.width; canvas.height = bitmap.height;
          canvas.getContext('2d').drawImage(bitmap,0,0);
          return await new Promise((resolve,reject) => canvas.toBlob(value => value ? resolve(value) : reject(new Error(text('imageCopyError'))),'image/png'));
        } finally { bitmap.close(); }
      });
      if (s.bridge.nativeClipboard) {
        const data = await prepared;
        if (!current(s)) return;
        const result = await s.bridge.invoke('write_formatting_image_clipboard',{data});
        if (!result?.verified) throw new Error(text('imageCopyError'));
      } else {
        const source=s.data.assets[image.src]||image.src;
        const mime=/^data:image\/gif[;,]|\.gif(?:[?#]|$)/i.test(source)?'image/gif':'image/png';
        await navigator.clipboard.write([new ClipboardItem({[mime]:prepared})]);
      }
      if (current(s)) s.status.textContent = text('copiedImage');
    } catch (error) { if (current(s)) s.errors.textContent = `${text('imageCopyError')}: ${s.bridge.error(error)}`; }
    finally { s.copying = false; button.disabled = false; }
  }
  async function xPreview(s,markdown,generation) {
    const html = await s.bridge.invoke('render_formatting_markdown',{markdown});
    if (!current(s) || s.generation !== generation || s.data.markdown !== markdown || s.mode !== 'x') return;
    const result = xArticle(html);
    const wrapper = element('section','',{class:'formatting-x-article'});
    const titleRow = element('div','',{class:'formatting-x-title'});
    titleRow.append(element('h1',result.title || text('noTitle')),iconButton('copy',text('copyTitle'),()=>copyArticleTitle(s,'x')));
    wrapper.append(titleRow,bodyCopyTools(s,'x'),result.section);
    const top = s.preview.scrollTop; s.preview.replaceChildren(wrapper); s.preview.scrollTop = top;
    s.retryButton.hidden = true; s.errors.textContent = '';
    if (!result.images.length) return;
    for (const image of result.images) {
      const row = element('figure','',{class:'formatting-x-image'});
      const thumbnail = element('img','',{alt:image.alt});
      const copyButton = iconButton('copy',text('copyImage'),()=>copyXImage(s,image,copyButton));
      const caption = element('figcaption','');
      caption.append(element('span',`${image.index}. ${image.alt}`),copyButton);
      row.append(thumbnail,caption); image.marker.replaceWith(row);
      try {
        const data = await imageData(s,image.src);
        if (!current(s) || s.generation !== generation) return;
        thumbnail.src = data;
      } catch (error) {
        if (!current(s) || s.generation !== generation) return;
        thumbnail.hidden = true;
        row.append(element('small',`${text('imageError')}${s.bridge.error(error)}`));
        s.retryButton.hidden = false;
      }
    }
  }
  async function weiboPreview(s, markdown, generation) {
    const result = await convert(s, markdown, settings(s), 'weibo');
    if (!current(s) || s.generation !== generation || s.data.markdown !== markdown || s.mode !== 'weibo') return;
    const wrapper = element('section', '', {class:'formatting-x-article formatting-weibo-article'});
    const titleRow = element('div', '', {class:'formatting-x-title'});
    titleRow.append(element('h1', result.section.dataset.articleTitle || text('weiboNoTitle')), iconButton('copy',text('copyTitle'),()=>copyArticleTitle(s,'weibo')));
    result.section.removeAttribute('data-article-title');
    wrapper.append(titleRow,bodyCopyTools(s,'weibo'),result.section);
    const top = s.preview.scrollTop; s.preview.replaceChildren(wrapper); s.preview.scrollTop = top;
    s.retryButton.hidden = !result.errors.length;
    s.errors.textContent = result.errors.length ? `${text('failedImages')}\n${result.errors.join('\n')}` : '';
  }
  function updateThemeAvailability(s) {
    const unavailable = s.mode !== 'wechat';
    const key = s.mode === 'weibo' ? 'weiboThemeUnavailable' : unavailable ? 'themeUnavailable' : 'theme';
    s.themeButton.setAttribute('aria-disabled', String(unavailable));
    s.themeButton.dataset.formattingLabel = key;
    s.themeButton.dataset.formattingAria = key;
    s.themeButton.setAttribute('aria-label', text(key));
    const tooltip = s.themeButton.querySelector('.formatting-tooltip');
    tooltip.dataset.formattingLabel = key;
    tooltip.textContent = text(key);
  }
  function deliveryError(error, bridge) {
    const message=String(error?.message || error);
    const keys={IMAGE_ORDER_MISMATCH:'xOrderUnconfirmed',X_MEDIA_IDENTITY_UNAVAILABLE:'xIdentityUnavailable',X_DRAFT_RESET_FAILED:'xResetIncomplete',X_LOGIN_INCOMPLETE:'xLoginIncomplete',X_BROWSER_CLOSED:'xBrowserClosed',X_CHROME_REQUIRED:'xChromeRequired'};
    const dictionary=messages[bridge.language()] || messages['zh-CN'];
    if(message.startsWith('X_IMAGE_INSERT_TIMEOUT')) {
      const image=message.match(/image=(\d+\/\d+)/)?.[1] || '?';
      const observed=message.match(/observed=(\d+)/)?.[1] || '?';
      const loaded=message.match(/loaded=(\d+)/)?.[1] || '?';
      return dictionary.xImageIncomplete + image + (bridge.language()==='en-US' ? ` (inserted: ${observed}, ready: ${loaded})` : `（已插入 ${observed}，已就绪 ${loaded}）`);
    }
    if(message==='X_CONTENT_SAVE_TIMEOUT') return dictionary.xSaveIncomplete;
    if(message.startsWith('IMAGE_UPLOAD_REJECTED')) {
      const image=message.match(/image=(\d+\/\d+)/)?.[1] || '?';
      const code=message.match(/code=([A-Za-z0-9_-]+)/)?.[1];
      const ret=message.match(/ret=(-?\d+|unknown)/)?.[1];
      return dictionary.weiboImageRejected + image + (code ? ` (code=${code}, ret=${ret || 'unknown'})` : '');
    }
    const key=keys[message.split(':')[0]];
    return key ? dictionary[key] : bridge.error(error);
  }
  function deliveryPlatform(s) { return s.mode === 'x' ? 'x' : s.mode === 'weibo' ? 'weibo' : 'wechat'; }
  function updateDeliveryLabels(s) {
    const weibo = deliveryPlatform(s) === 'weibo', x = deliveryPlatform(s) === 'x';
    const label = text(x ? 'sendX' : weibo ? 'sendWeibo' : 'sendWechat');
    s.deliveryButton=s.platformSendButtons[deliveryPlatform(s)];
    for(const send of Object.values(s.platformSendButtons))send.setAttribute('aria-expanded',String(send===s.deliveryButton&&s.deliveryPanel.open));
    s.deliveryHeading.textContent = label;
    s.deliveryIntro.textContent = text(x ? 'deliveryXIntro' : weibo ? 'deliveryWeiboIntro' : 'deliveryIntro');
    s.deliveryRememberLabel.textContent = text(x ? 'rememberX' : weibo ? 'rememberWeibo' : 'rememberLogin');
    try{s.rememberLogin.checked=localStorage.getItem(`nutbook.${deliveryPlatform(s)}.rememberLogin`)==='true';}catch{}
  }
  function setPreviewMode(s,mode) {
    if (mode !== s.mode) {
      s.summaryRevision = (s.summaryRevision || 0) + 1;
      s.cancelSummary?.();
    }
    s.mode = mode;
    for (const [node, value] of [[s.wechatMode,'wechat'],[s.xMode,'x'],[s.weiboMode,'weibo']]) {
      node.setAttribute('aria-selected', String(mode === value)); node.tabIndex = mode === value ? 0 : -1;
    }
    s.themeName.hidden = mode !== 'wechat';
    updateThemeAvailability(s);
    if (mode !== 'wechat') { s.settingsPanel.hidden = true; s.themeButton.setAttribute('aria-expanded','false'); }
    updateSummaryPanel(s);
    updateDeliveryLabels(s);
    if(s.deliveryState?.platform && s.deliveryState.platform!==deliveryPlatform(s))deliveryStatus(s,{running:false,stage:'idle'});
    preview(s);
  }
  function refreshLanguage() {
    const s = active;
    if (!s || !current(s)) return;
    s.language = s.bridge.language();
    for (const node of s.root.querySelectorAll('[data-formatting-label]')) {
      const label = text(node.dataset.formattingLabel);
      if (!node.querySelector('svg')) {
        const content = [...node.childNodes].find(child => child.nodeType === Node.TEXT_NODE);
        if (content) content.textContent = label;
      }
      if (node.hasAttribute('aria-label')) node.setAttribute('aria-label', label);
      if (node.hasAttribute('title')) node.setAttribute('title', label);
    }
    for (const node of s.root.querySelectorAll('[data-formatting-aria]')) node.setAttribute('aria-label', text(node.dataset.formattingAria));
    updateThemeAvailability(s);
    updateSummaryPanel(s);
    s.themeName.textContent = text(settings(s).theme);
    s.hint.textContent = text('helpBrief');
    if (s.data.source !== s.sourceAtOpen) s.hint.textContent += ` ${text('changed')}`;
    updateState(s);
    s.editor?.setLanguage?.(s.language);
    if (s.deliveryState) deliveryStatus(s,s.deliveryState);
    updateDeliveryLabels(s);
    if (s.deliveryPanel?.open) checkDeliveryRuntime(s);
    schedule(s);
  }
  async function copy(s) {
    if (s.copying) return;
    clearTimeout(s.timer);
    s.copying = true;
    s.bodyCopyButton && (s.bodyCopyButton.disabled = true);
    s.status.textContent = text('busy');
    try {
      const markdown = flush(s);
      // Start clipboard write inside the user gesture; conversion resolves the
      // frozen HTML promise. No text-only success fallback is permitted.
      if (!s.bridge.nativeClipboard && (!window.ClipboardItem || !navigator.clipboard?.write)) throw new Error(text('copyError'));
      const prepared = convert(s, markdown).then(result => {
        if (result.errors.length) throw new Error(`${text('failedImages')}\n${result.errors.join('\n')}`);
        if (!current(s)) throw new Error('superseded');
        result.section.querySelector(':scope > h1')?.remove();
        return result.section;
      });
      if (s.bridge.nativeClipboard) {
        const node = await prepared;
        if (!current(s)) return;
        const result = await s.bridge.invoke('write_formatting_clipboard', {
          html: node.outerHTML, plain: plainText(node)
        });
        if (!result?.verified) throw new Error(text('copyError'));
      } else {
        await navigator.clipboard.write([new ClipboardItem({
          'text/html': prepared.then(node => new Blob([node.outerHTML], { type: 'text/html' })),
          'text/plain': prepared.then(node => new Blob([plainText(node)], { type: 'text/plain' }))
        })]);
      }
      if (current(s)) s.status.textContent = text('copied');
    } catch (error) { if (current(s)) s.errors.textContent = `${text('copyError')} ${s.bridge.error(error)}`; }
    finally { s.copying = false; s.bodyCopyButton && (s.bodyCopyButton.disabled = false); }
  }
  async function importImage(s, file) {
    if (file.src) {
      s.imageFailures.delete(file.src);
      const data = await imageData(s, file.src);
      if (!current(s)) return null;
      return { relativePath: file.src, fileName: file.fileName || 'image' };
    }
    if (!['image/png', 'image/jpeg', 'image/webp', 'image/gif'].includes(file.type)) throw new Error(`${text('imageError')}PNG / JPEG / WebP / GIF`);
    if (file.size > 10 * 1024 * 1024) throw new Error(text('tooLarge'));
    const data = await new Promise((ok, fail) => { const reader = new FileReader(); reader.onload = () => ok(reader.result); reader.onerror = () => fail(new Error(text('imageError'))); reader.readAsDataURL(file); });
    const image = new Image(); image.src = data; await image.decode();
    if (image.width > 8192 || image.height > 8192) throw new Error(text('tooLarge'));
    await s.bridge.invoke('validate_formatting_image_data', { data });
    if (!current(s)) return null;
    s.validatedImages.add(data);
    const src = `nutbook-image-${uniqueId()}.${file.type.split('/')[1]}`;
    if (Object.values(s.data.assets).reduce((sum, value) => sum + value.length, data.length) > 32 * 1024 * 1024) throw new Error(text('tooLarge'));
    s.data.assets[src] = data;
    return { relativePath: src, fileName: file.name || 'pasted-image' };
  }
  function chooseImage(s) {
    return new Promise((resolve, reject) => {
      const input = element('input', '', { type: 'file', accept: 'image/png,image/jpeg,image/webp,image/gif' });
      input.addEventListener('cancel', () => resolve(null), { once: true });
      input.addEventListener('change', async () => {
        const file = input.files?.[0];
        if (!file || !current(s)) return resolve(null);
        try { resolve(await importImage(s, file)); }
        catch (error) { reject(error); }
      }, { once: true }); input.click();
    });
  }
  function updateSummaryPanel(s) {
    if (!s.summaryPanel) return;
    const mode = s.mode === 'weibo' ? 'weibo' : 'wechat';
    const unavailable = s.mode === 'x';
    s.summaryButton.setAttribute('aria-disabled',String(unavailable));
    const key = unavailable ? 'summaryUnavailable' : 'summary';
    s.summaryButton.dataset.formattingLabel = key; s.summaryButton.dataset.formattingAria = key;
    s.summaryButton.setAttribute('aria-label',text(key));
    const tooltip = s.summaryButton.querySelector('.formatting-tooltip');
    tooltip.dataset.formattingLabel = key; tooltip.textContent = text(key);
    s.summaryPanel.hidden = s.mode === 'x' || !s.summaryOpen;
    s.summaryButton.setAttribute('aria-expanded', String(!s.summaryPanel.hidden));
    s.summaryLabel.textContent = text(mode === 'weibo' ? 'summaryWeibo' : 'summaryWechat');
    s.summaryInput.setAttribute('aria-label', s.summaryLabel.textContent);
    const candidate = s.summaryCandidates?.[mode] || '';
    s.summaryInput.value = candidate || s.data.metadata?.[mode] || '';
    s.summaryInput.readOnly = Boolean(candidate);
    s.paintSummaryAgent?.();
    s.summaryAdopt.hidden = !candidate;
    s.summaryCancel.hidden = !candidate;
    const count = Array.from(s.summaryInput.value).length;
    const limit = mode === 'weibo' ? 44 : 120;
    s.summaryCount.textContent = `${count}/${limit}`;
    s.summaryInput.setAttribute('aria-invalid', String(count > limit));

  }
  function summaryPanel(s) {
    const panel = element('aside', '', {class:'formatting-summary', hidden:''});
    s.summaryLabel = element('strong', '');
    s.summaryCount = element('span', '', {class:'formatting-summary-count'});
    s.summaryInput = element('textarea', '', {rows:'2'});
    s.summaryHistory = {};
    s.summaryInput.addEventListener('compositionstart', () => { s.summaryComposing = true; });
    s.summaryInput.addEventListener('compositionend', () => { s.summaryComposing = false; s.summaryInput.dispatchEvent(new Event('input')); });
    s.summaryUndo = redo => {
      const mode = s.mode === 'weibo' ? 'weibo' : 'wechat';
      const history = s.summaryHistory[mode];
      if (!history || s.summaryComposing || s.summaryInput.readOnly) return;
      const index = history.index + (redo ? 1 : -1);
      if (index < 0 || index >= history.values.length) return;
      history.index = index; s.summaryInput.value = history.values[index];
      s.summaryReplaying = true; s.summaryInput.dispatchEvent(new Event('input')); s.summaryReplaying = false;
    };
    s.summaryInput.addEventListener('keydown', event => {
      if ((event.metaKey || event.ctrlKey) && ['z','y'].includes(event.key.toLowerCase())) { event.preventDefault(); event.stopPropagation(); s.summaryUndo(event.shiftKey || event.key.toLowerCase() === 'y'); }
    });
    s.summaryInput.addEventListener('input', () => {
      if (s.summaryInput.readOnly) return;
      s.summaryRevision = (s.summaryRevision || 0) + 1;
      const mode = s.mode === 'weibo' ? 'weibo' : 'wechat';
      s.data.metadata ||= {};
      const history = s.summaryHistory[mode] ||= {values:[s.data.metadata[mode] || ''], index:0};
      if (!s.summaryReplaying && !s.summaryComposing && history.values[history.index] !== s.summaryInput.value) { history.values.splice(history.index + 1); history.values.push(s.summaryInput.value); history.index++; }
      s.data.metadata[mode] = s.summaryInput.value;
      const limit = mode === 'weibo' ? 44 : 120;
      s.summaryCount.textContent = `${Array.from(s.summaryInput.value).length}/${limit}`;
      s.summaryInput.setAttribute('aria-invalid',String(Array.from(s.summaryInput.value).length > limit));
      updateState(s);
    });
    const propose = value => {
      const mode = s.mode === 'weibo' ? 'weibo' : 'wechat';
      s.summaryCandidates ||= {}; s.summaryCandidates[mode] = value;
      updateSummaryPanel(s);
      s.errors.textContent = '';
      if (value) s.summaryInput.focus();
    };
    const selectionButton = iconButton('draft',text('useSelection'),() => {
      const selected = s.editor?.takeSelectedText?.() || '';
      if (selected) propose(selected); else s.errors.textContent = text('noSelection');
    });
    selectionButton.addEventListener('pointerdown', event => event.preventDefault());
    const copyButton = iconButton('copy',text('copySummary'),async () => {
      const limit = s.mode === 'weibo' ? 44 : 120;
      if (s.summaryInput.readOnly) return;
      const value = s.summaryInput.value;
      if (Array.from(value).length > limit) { s.errors.textContent = text('summaryTooLong'); return; }
      try { if (s.bridge.copyText) await s.bridge.copyText(value); else await navigator.clipboard.writeText(value); if (current(s)) s.status.textContent = text('summaryCopied'); }
      catch (error) { if (current(s)) s.errors.textContent = s.bridge.error(error); }
    });
    s.summaryAdopt = button(text('adopt'),() => {
      const value = s.summaryInput.value;
      propose('');
      s.summaryInput.value = value;
      s.summaryInput.dispatchEvent(new Event('input'));
      s.summaryInput.focus();
    });
    s.summaryCancel = button(text('cancelCandidate'),() => { propose(''); s.summaryInput.focus(); });
    const agent = window.nutbookNutsAgent;
    const local = (zh, en) => s.bridge.language() === 'en-US' ? en : zh;
    let selectedAgent = '';
    const providerId = () => selectedAgent || agent?.defaultProvider?.() || '';
    const switcher = button('', () => agent.selectProvider(switcher, value => {
      selectedAgent = value;
      s.paintSummaryAgent();
    }, true));
    switcher.setAttribute('aria-haspopup', 'menu');
    const generate = iconButton('summary', '', () => s.summaryRun ? s.cancelSummary() : generateSummary());
    const pair = element('div','',{class:'formatting-summary-agent'});
    pair.append(switcher, generate);
    const generateSummary = async () => {
      const provider = providerId();
      if (!provider || s.summaryRun) return;
      const key = 'summary-' + uniqueId();
      const mode = s.mode;
      const revision = s.summaryRevision;
      const markdown = flush(s);
      const fresh = () => current(s) && !s.deliveryPanel?.open && s.mode === mode && !s.summaryComposing && !s.summaryInput.readOnly &&
        revision === s.summaryRevision && flush(s) === markdown;
      if (s.summaryRun || !fresh()) return;
      s.summaryRun = key;
      s.paintSummaryAgent();
      s.errors.textContent = '';
      try {
        const html = await s.bridge.invoke('render_formatting_markdown',{markdown});
        if (s.summaryRun !== key || !current(s)) return;
        const section = inlineHtml(html);
        const title = section.querySelector('h1')?.textContent || s.name;
        section.querySelectorAll('script,style').forEach(node => node.remove());
        for (const block of section.querySelectorAll('h1,h2,h3,h4,h5,h6,p,li,br,tr')) block.after('\n');
        const value = await s.bridge.invoke('nuts_generate_summary', { key, provider, platform: mode, title, article: section.textContent });
        if (s.summaryRun !== key || !current(s)) return;
        if (!fresh()) {
          s.status.textContent = local('内容已修改，已保留你的输入。','Content changed. Your edits were kept.');
          return;
        }
        s.summaryInput.value = value;
        s.summaryInput.dispatchEvent(new Event('input'));
        s.status.textContent = local('已自动填入，可撤销。','Filled in. You can undo this change.');
      } catch (error) {
        if (current(s) && s.summaryRun === key) s.errors.textContent =
          /AGENT_NOT_CONNECTED/.test(String(error)) ? local('Agent 未连接，请更换或重新连接。','Reconnect or choose another Agent.') :
          /INVALID_SUMMARY|INVALID_LAYOUT/.test(String(error)) ? local('生成内容为空、格式不符或超出字数，请重试。','Invalid or too long. Try again.') : s.bridge.error(error);
      } finally {
        if (s.summaryRun === key) { s.summaryRun = null; s.paintSummaryAgent(); }
      }
    };
    s.cancelSummary = () => {
      if (!s.summaryRun) return;
      const issueId = s.summaryRun;
      s.summaryRun = null;
      s.paintSummaryAgent();
      void s.bridge.invoke('nuts_agent_cancel', { issueId }).catch(() => {});
    };
    s.paintSummaryAgent = () => {
      const label = s.summaryRun ? local('生成中 · 取消','Generating · Cancel') : local('生成','Generate');
      const name = agent?.providers?.find(entry => entry.value === providerId())?.label;
      generate.disabled = !s.summaryRun && (s.summaryInput.readOnly || !name);
      switcher.textContent = (name || local('选择 Agent','Choose Agent')) + ' ▾';
      switcher.disabled = Boolean(s.summaryRun || s.summaryInput.readOnly);
      generate.querySelector('path').setAttribute('d', icons[s.summaryRun ? 'close' : 'summary']);
      generate.querySelector('.formatting-tooltip').textContent = label;
      generate.setAttribute('aria-label', label);
      switcher.title = local('选择 Agent','Choose Agent') + (name ? ' · ' + name : '');
      switcher.setAttribute('aria-label',switcher.title);
    };
    const head = element('div','',{class:'formatting-summary-head'});
    head.append(s.summaryLabel,s.summaryCount,selectionButton,copyButton);
    const actions = element('div','',{class:'formatting-summary-actions'});
    actions.append(s.summaryCancel,s.summaryAdopt);
    if (agent?.selectProvider) head.insertBefore(pair, selectionButton);
    panel.append(head,s.summaryInput,actions);
    return panel;
  }
  function themePanel(s) {
    const panel = element('aside', '', { class: 'formatting-settings', hidden: '', 'aria-label': text('theme') });
    const heading = element('div', '', { class: 'formatting-settings-head' });
    heading.append(element('strong', text('theme')), iconButton('close', text('close'), () => { panel.hidden = true; s.themeButton.setAttribute('aria-expanded', 'false'); s.themeButton.focus(); }));
    panel.append(heading);
    const themes = element('div', '', { class: 'formatting-themes' });
    const refresh = () => { themes.querySelectorAll('button[data-theme]').forEach(b => b.setAttribute('aria-pressed', b.dataset.theme === settings(s).theme)); s.themeName.textContent = text(settings(s).theme); s.themeName.dataset.formattingLabel = settings(s).theme; updateState(s); schedule(s); };
    for (const key of Object.keys(themeDefaults)) {
      const b = button(text(key), () => { s.data.settings = { theme:key, ...themeDefaults[key] }; controls.forEach(([name,input,output]) => { input.value = settings(s)[name]; output.value = input.value; }); refresh(); });
      b.dataset.theme = key; b.className = `formatting-theme formatting-theme-${key}`; b.setAttribute('aria-pressed', settings(s).theme === key); themes.append(b);
    }
    const upcoming = iconButton('plus', text('moreThemes'), () => {});
    upcoming.classList.add('formatting-theme-coming'); upcoming.setAttribute('aria-disabled', 'true'); themes.append(upcoming);
    const content = element('div', '', { class:'formatting-settings-content' });
    content.append(themes);
    const controls = [];
    const adjustmentRow = element('div', '', { class:'formatting-adjustments' });
    for (const [key, min, max, step] of [['size',14,20,1],['leading',1.6,2.6,0.05],['radius',0,16,2]]) {
      const label = element('label', '', { class: 'formatting-setting' });
      const output = element('output', String(settings(s)[key]));
      const input = element('input', '', { type: 'range', min, max, step, value: settings(s)[key], 'aria-label': text(key) });
      input.addEventListener('input', () => { s.data.settings = { ...settings(s), [key]: Number(input.value) }; output.value = input.value; refresh(); });
      label.append(element('span', text(key)), input, output); adjustmentRow.append(label); controls.push([key, input, output]);
    }
    const reset = iconButton('retry', text('reset'), () => { s.data.settings = { theme: settings(s).theme, ...themeDefaults[settings(s).theme] }; controls.forEach(([key,input,output]) => { input.value = settings(s)[key]; output.value = input.value; }); refresh(); });
    reset.classList.add('formatting-reset'); heading.insertBefore(reset, heading.lastElementChild);
    content.append(adjustmentRow);
    panel.append(content);
    return panel;
  }
  async function open(bridge, tab) {
    if (active) return;
    const opening = ++openGeneration;
    const loaded = await bridge.invoke('load_formatting_draft', { itemId: tab.id });
    if (bridge.activeId() !== tab.id || opening !== openGeneration || active) return;
    if (loaded.draft && (loaded.draft.version !== 1 || typeof loaded.draft.markdown !== 'string' || typeof loaded.draft.source !== 'string' || !loaded.draft.assets || typeof loaded.draft.assets !== 'object')) throw new Error(messages[bridge.language()]?.invalid || messages['zh-CN'].invalid);
    const raw = loaded.source ?? tab.preview.raw ?? '';
    await bridge.sourceLoaded?.(raw);
    if (bridge.activeId() !== tab.id || opening !== openGeneration || active) return;
    // Previous publishing text is never authoritative; retain only preferences/metadata.
    const data = { ...(loaded.draft || {}), version: 1, source: raw, markdown: raw, assets: Object.fromEntries(Object.entries(loaded.draft?.source === raw ? loaded.draft.assets : {}).filter(([src]) => /^https?:\/\//i.test(src))) };
    const root = element('div', '', { class: 'formatting-workspace', 'data-i18n-skip':'' });
    const s = { id: tab.id, name: tab.item.fileName, language: bridge.language(), sourceAtOpen:raw, bridge, data, root, revision: loaded.revision, generation: 0, mode:'wechat', composing: false, editor: null, fallback: null, imageFailures: new Map(), imageRequests: new Map(), networkRequests: new Set(), validatedImages: new Set() };
    active = s;
    bridge.suspend();
    const header = element('header', '', { class: 'formatting-header' });
    const heading = element('strong', text('workspaceTitle')); heading.append(element('small', s.name, { class:'formatting-document-name' })); header.append(heading);
    s.status = element('span', '', { role: 'status', 'aria-live': 'polite' });
    s.saveButton = iconButton('save', text('save'), save);
    s.deliveryPanel = deliveryPanel(s);
    s.platformSendButtons = {};
    for(const [platform,icon,key] of [['wechat','wechat','sendWechat'],['x','x','sendX'],['weibo','weibo','sendWeibo']]){
      const send=iconButton(icon,text(key),()=>{
        if(s.composing){s.status.textContent=text('compose');return;}
        if (s.summaryRun) {
          s.summaryOpen = true;
          updateSummaryPanel(s);
          s.status.textContent = bridge.language() === 'en-US' ? 'Wait for generation or cancel it first.' : '请等待生成完成，或先取消生成。';
          return;
        }
        setPreviewMode(s,platform);setDeliveryDialog(s,true);pollDelivery(s);
      });
      send.hidden=!bridge.wechatDelivery;send.setAttribute('aria-haspopup','dialog');send.setAttribute('aria-expanded','false');
      s.platformSendButtons[platform]=send;
    }
    s.deliveryButton=s.platformSendButtons.wechat;
    s.themeButton = iconButton('theme', text('theme'), () => { if (s.mode !== 'wechat') return; s.settingsPanel.hidden = !s.settingsPanel.hidden; s.themeButton.setAttribute('aria-expanded', String(!s.settingsPanel.hidden)); });
    s.themeButton.setAttribute('aria-expanded', 'false');
    s.undoButton = iconButton('undo', text('undo'), () => { if (s.summaryUndoHandled) { s.summaryUndoHandled = false; return; } if (!s.composing && !s.importing && !s.originalVisible) s.editor?.undo?.(); });
    s.undoButton.addEventListener('pointerdown', event => { if (document.activeElement === s.summaryInput) { event.preventDefault(); s.summaryUndo?.(false); s.summaryUndoHandled = true; } });
    header.append(s.status, s.undoButton, iconButton('image', text('image'), async () => { if (!(await s.editor?.insertImageAsset?.()) && !s.errors.textContent) s.errors.textContent = text('insertHelp'); }), s.themeButton, s.saveButton, ...Object.values(s.platformSendButtons), iconButton('back', text('back'), () => leave(s.id)));
    const body = element('div', '', { class: 'formatting-columns' });
    const left = element('section', '', { class: 'formatting-left' });
    const tabs = element('div', '', { class: 'formatting-tools' });
    const mount = element('div', '', { class: 'formatting-editor milkdown-editor-root', 'aria-label': text('editor') });
    s.editorMount = mount;
    const editorOverlay = element('div', '', { class:'formatting-editor-overlay', 'data-markdown-shell-overlay':'' });
    const original = element('article', '', { 'aria-label': text('sourceReadonly'), class: 'formatting-original', hidden: '' });
    const tabList = element('div', '', { class:'formatting-tab-list', role:'tablist', 'aria-label':text('title') });
    const readonlyBadge = element('span', text('sourceReadonly'), { class:'formatting-readonly-badge', hidden:'' });
    const selectTab = async isOriginal => {
      s.originalVisible = isOriginal;
      original.hidden = !isOriginal; mount.hidden = isOriginal; editorOverlay.hidden = isOriginal; readonlyBadge.hidden = !isOriginal;
      s.undoButton.disabled = isOriginal || !s.editor;
      draftTab.setAttribute('aria-selected', String(!isOriginal)); sourceTab.setAttribute('aria-selected', String(isOriginal));
      draftTab.tabIndex = isOriginal ? -1 : 0; sourceTab.tabIndex = isOriginal ? 0 : -1;
      if (!isOriginal) { s.editor?.focus?.(); return; }
      if (s.originalPromise) return;
      original.textContent = text('loading');
      const originalSource = data.source;
      s.originalPromise = (async () => {
        try {
          const html = await s.bridge.invoke('render_formatting_markdown', { markdown:originalSource });
          if (!current(s) || data.source !== originalSource) return;
          const section = inlineHtml(html);
          original.replaceChildren(section);
          for (const image of section.querySelectorAll('img')) {
            const src = image.getAttribute('data-original-src');
            try { const loaded = await imageData(s, src); if (!current(s)) return; image.src = loaded; }
            catch { if (current(s)) image.replaceWith(element('span', image.alt || text('imageError'))); }
          }
        } catch (error) { if (current(s)) { original.textContent = s.bridge.error(error); s.originalPromise = null; } }
      })();
      await s.originalPromise;
    };
    const draftTab = button(text('draft'), () => selectTab(false));
    const sourceTab = button(text('source'), () => selectTab(true));
    s.refreshOriginal = () => selectTab(true);
    for (const [node,selected] of [[draftTab,true],[sourceTab,false]]) {
      node.className = 'formatting-tab'; node.setAttribute('role','tab'); node.setAttribute('aria-selected',String(selected)); node.tabIndex = selected ? 0 : -1;
      node.addEventListener('keydown', event => { if (['ArrowLeft','ArrowRight','Home','End'].includes(event.key)) { event.preventDefault(); const next = event.key === 'Home' ? false : event.key === 'End' ? true : node === draftTab; selectTab(next); (next ? sourceTab : draftTab).focus(); } });
    }
    tabList.append(draftTab, sourceTab); tabs.append(tabList, readonlyBadge);
    left.append(tabs, mount, original, editorOverlay);
    const right = element('section', '', { class: 'formatting-right' });
    const previewHeader = element('div', '', { class: 'formatting-tools' });
    s.themeName = element('span', text(settings(s).theme), { class: 'formatting-theme-name' });
    const previewTabs = element('div','',{class:'formatting-tab-list',role:'tablist','aria-label':text('preview')});
    s.wechatMode = button(text('wechatTab'),()=>setPreviewMode(s,'wechat'));
    s.xMode = button(text('xTab'),()=>setPreviewMode(s,'x'));
    s.weiboMode = button(text('weiboTab'),()=>setPreviewMode(s,'weibo'));
    const platformTabs = [[s.wechatMode,'wechat'],[s.xMode,'x'],[s.weiboMode,'weibo']];
    for (const [node,mode] of platformTabs) {
      node.className = 'formatting-tab'; node.setAttribute('role','tab');
      node.setAttribute('aria-selected',String(mode === 'wechat')); node.tabIndex = mode === 'wechat' ? 0 : -1;
      node.addEventListener('keydown',event => {
        if (['ArrowLeft','ArrowRight','Home','End'].includes(event.key)) {
          event.preventDefault();
          const index = event.key === 'Home' ? 0 : event.key === 'End' ? 2 : (platformTabs.findIndex(([,value]) => value === mode) + (event.key === 'ArrowRight' ? 1 : 2)) % 3;
          setPreviewMode(s,platformTabs[index][1]); platformTabs[index][0].focus();
        }
      });
    }
    previewTabs.append(s.wechatMode,s.xMode,s.weiboMode);
    const previewActions = element('div','',{class:'formatting-preview-actions'});
    previewActions.append(s.themeName,iconButton('phone',text('phone'),()=>s.preview.classList.toggle('formatting-phone')));
    previewHeader.append(previewTabs,previewActions);
    right.append(previewHeader);
    s.preview = element('article', '', { class: 'formatting-preview' });
    right.append(s.preview);
    body.append(left, right);
    s.errors = element('div', '', { class: 'formatting-errors', role: 'alert' });
    const hint = element('p', text('helpBrief'), { class: 'formatting-hint', hidden: '' });
    header.append(iconButton('help', text('help'), () => { hint.hidden = !hint.hidden; }));
    s.retryButton = iconButton('retry', text('retry'), () => { s.imageFailures.clear(); preview(s); });
    s.retryButton.hidden = true; header.append(s.retryButton);
    s.settingsPanel = themePanel(s);
    s.summaryButton = iconButton('summary',text('summary'),() => { if (s.mode === 'x') return; s.summaryOpen = !s.summaryOpen; updateSummaryPanel(s); });
    s.summaryPanel = summaryPanel(s);
    header.insertBefore(s.summaryButton,s.saveButton);
    updateSummaryPanel(s);
    s.hint = hint;
    root.append(header, s.settingsPanel, s.summaryPanel, body, s.errors, hint);
    bridge.container.replaceChildren(root);
    root.addEventListener('keydown', event => { if (event.key === 'Escape' && !s.settingsPanel.hidden) { event.preventDefault(); event.stopPropagation(); s.settingsPanel.hidden = true; s.themeButton.setAttribute('aria-expanded', 'false'); s.themeButton.focus(); } });
    mount.addEventListener('compositionstart', () => { s.composing = true; });
    mount.addEventListener('compositionend', () => { s.composing = false; schedule(s); });
    try {
      const api = await bridge.editor();
      if (!current(s)) return;
      const editor = await api.create({ root: mount, markdown: data.markdown, fileName: s.name, language: s.language,
        isolateImages: true,
        resolveImageSrc: src => {
          const cached = s.data.assets[src] || (/^data:/i.test(src) ? src : null);
          if (cached) return s.validatedImages.has(cached) ? cached : 'data:image/png;base64,';
          return /^(https?:)?\/\//i.test(src) ? 'data:image/png;base64,' : bridge.resolveImage(src, tab);
        },
        onInsertImageAsset: () => chooseImage(s),
        onPasteImageAsset: file => importImage(s, file),
        onImagePasteStatus: (kind, message) => { if (!current(s)) return; s.importing = kind === 'busy'; if (kind === 'error') { s.errors.textContent = message; updateState(s); } else if (kind === 'busy') s.status.textContent = text('importBusy'); else { updateState(s); schedule(s); } },
        onChange: value => { if (current(s)) { s.data.markdown = value; updateState(s); schedule(s); } }
      });
      if (!current(s)) { editor.destroy?.(); return; }
      s.editor = editor;
      const parsedTitle = api.parseDocumentTitle?.(editor.getMarkdown(), s.name.replace(/\.(md|markdown)$/i,''));
      if (parsedTitle?.isFileNameFallback && editor.setDocumentTitle) {
        s.titleBaselineMarkdown = editor.getMarkdown();
        editor.setDocumentTitle(parsedTitle.displayText);
      }
      editor.rebindInsertMenuHost?.(editorOverlay);
      s.undoButton.disabled = Boolean(s.originalVisible);
      s.data.markdown = editor.getMarkdown();
    } catch (error) {
      if (!current(s)) return;
      s.errors.textContent = text('fallback');
      s.undoButton.disabled = true;
      s.fallback = element('textarea', '', { class: 'formatting-source', 'aria-label': text('editor') });
      s.fallback.value = data.markdown;
      mount.replaceChildren(s.fallback);
      s.fallback.addEventListener('input', () => { s.data.markdown = s.fallback.value; updateState(s); schedule(s); });
    }
    s.bodyBaseline = s.titleBaselineMarkdown ?? s.data.markdown;
    s.baseline = s.titleBaselineMarkdown == null ? serialized(s) : snapshotSerialized(s.titleBaselineMarkdown,settings(s),s.data.metadata);
    if (data.source !== raw) hint.textContent += ` ${text('changed')}`;
    s.root.append(s.deliveryPanel);
    if (s.bridge.wechatDelivery) pollDelivery(s);
    await preview(s);
  }
  let deliveryMonitor = null;
  const runtimeResults = new WeakMap();
  function setDeliveryDialog(s, open) {
    if (!current(s)) return;
    if (open) {
      const platform = deliveryPlatform(s);
      if (s.deliveryState?.platform && s.deliveryState.platform !== platform) deliveryStatus(s,{running:false,stage:'idle'});
      updateDeliveryLabels(s);
      if (!s.deliveryPanel.isConnected) s.root.append(s.deliveryPanel);
      if (!s.deliveryPanel.open) s.deliveryPanel.showModal();
      checkDeliveryRuntime(s,true);
    } else if (s.deliveryPanel.open) { s.runtimeCheckToken = (s.runtimeCheckToken || 0) + 1; s.deliveryPanel.close(); }
    s.deliveryButton?.setAttribute('aria-expanded',String(open));
  }
  function incompleteWechatDraft(status) {
    return status.platform === 'wechat' && ['DRAFT_CONTENT_MISMATCH','DRAFT_INCOMPLETE','COVER_NOT_SAVED','DRAFT_IMAGES_NOT_LOADED','DRAFT_SAVE_UNCONFIRMED'].includes(status.error);
  }
  function previousIncompleteDraft(status) {
    return incompleteWechatDraft(status) && status.history?.some(step => step.stage === 'reusing') && !status.history?.some(step => step.stage === 'recovering');
  }
  function deliveryStatus(s, status) {
    if (!current(s)) return;
    for(const [platform,send] of Object.entries(s.platformSendButtons))send.setAttribute('data-running',String(!!status.running&&!!status.jobId?.startsWith(`${platform}-${s.id}-`)));
    if(status.jobId && !status.jobId.startsWith(`${deliveryPlatform(s)}-${s.id}-`))return;
    s.deliveryState = status;
    s.deliveryRunning = !!status.running;
    const platform=deliveryPlatform(s);
    const event=status.history?.at(-1);
    const imageStep=platform==='x'&&(status.stage==='uploading_images'||status.stage==='saving'&&event?.stage==='saving'&&event.total>0);
    const keys = {connecting:'deliveryConnecting',connected:'deliveryConnecting',waiting_for_scan:'deliveryScan',waiting_for_x_login:'deliveryXLogin',preparing:'deliveryWriting',uploading_images:'deliveryUploading',writing:'deliveryWriting',cover:'deliveryCover',saving:'deliverySaving',recovering:'deliveryWriting',verifying:'deliveryVerifying',reusing:'deliveryReuse',verified:'deliveryDone',cancelled:'deliveryCancelled',failed:'deliveryFailed',interrupted:'deliveryFailed'};
    s.deliveryMessage.textContent = imageStep ? text('deliveryProcessingImages') : keys[status.stage] ? text(keys[status.stage]) : '';
    if(deliveryPlatform(s)==='weibo') s.deliveryMessage.textContent = s.deliveryMessage.textContent.replace(/公众号/g,'微博').replace(/WeChat/g,'Weibo');
    if(deliveryPlatform(s)==='x') s.deliveryMessage.textContent=s.deliveryMessage.textContent.replace(/公众号/g,'X').replace(/WeChat/g,'X');
    s.deliveryLogin.disabled=false;
    s.deliveryLogin.hidden = status.stage !== 'waiting_for_x_login' || !status.running;
    if (status.error) runtimeResults.delete(s.bridge);
    if (status.error === 'DRAFT_CHANGED') s.deliveryMessage.textContent += document.documentElement.lang.startsWith('zh') ? ' 原草稿有变化，已保留，请先查看确认。' : ' The original draft changed. Review it before retrying.';
    else if (status.error) s.deliveryMessage.textContent += ` ${String(status.error).includes('WECHAT_RUNTIME') ? text('deliveryNoRuntime') : incompleteWechatDraft(status) ? text(status.canRecreate === false ? 'deliveryUnconfirmed' : 'deliveryIncomplete') : String(status.error).includes('DRAFT_UNAVAILABLE') ? text('deliveryUnavailable') : String(status.error).includes('JOB_LOCKED') ? text('deliveryLocked') : deliveryError(status.error,s.bridge)}`;
    // Image upload, per-image save and reopen form one phase in X. Compute
    // progress from the run history so polling or reopening the dialog cannot
    // make it regress. A new run gets its own baseline.
    function progressFor(step){
      if(step.stage==='uploading_images'||platform==='x'&&step.stage==='saving'&&step.total>0){
        const start=1,span=platform==='x'?3:platform==='weibo'?2:1;
        const fraction=Number.isFinite(step.current)&&step.total>0 ? Math.min(1,Math.max(0,(step.current-1+(step.stage==='saving'?0.5:0))/step.total)) : 0;
        return start+span*fraction;
      }
      return ({preparing:1,writing:platform==='wechat'?2:1,cover:platform==='x'?4:3,saving:platform==='x'?4.5:4,verifying:5,verified:6})[step.stage]||0;
    }
    const run=[platform,status.runId||status.jobId||''].join(':');
    const previous=s.deliveryProgressRun===run?s.deliveryProgressValue||0:0;
    s.deliveryProgressRun=run;
    s.deliveryProgressValue=status.stage==='idle'?0:Math.max(previous,progressFor(event?.stage===status.stage?event:{stage:status.stage}),...(status.history||[]).map(progressFor));
    s.deliveryProgress.hidden = !status.running && status.stage !== 'verified';
    s.deliveryProgress.value = s.deliveryProgressValue;
    if ((status.stage === 'uploading_images'||imageStep) && event?.stage === status.stage && event.total) s.deliveryMessage.textContent += ` (${event.current}/${event.total})`;
    s.deliveryProgress.setAttribute('aria-label',s.deliveryMessage.textContent || text('sendWechat'));
    s.deliveryRecreate = status.canRecreate !== false && (status.error === 'DRAFT_UNAVAILABLE' || incompleteWechatDraft(status));
    const sendLabel = text(platform === 'wechat' && ['failed','interrupted','cancelled'].includes(status.stage) ? 'retryDelivery' : s.deliveryRecreate ? 'recreateDraft' : 'sendNow');
    s.deliverySend.textContent = sendLabel;
    s.deliverySend.setAttribute('aria-label',sendLabel);
    s.deliverySend.setAttribute('title',sendLabel);
    s.deliverySend.disabled = s.deliveryRunning || !!s.deliveryStarting || !!s.runtimeChecking || s.runtimeReady === false;
    s.deliveryCancel.hidden = !s.deliveryRunning;
    s.deliveryView.hidden = !status.jobId || s.deliveryRunning;
    if(previousIncompleteDraft(status)) s.deliveryMessage.textContent = text('deliveryPreviousIncomplete');
    syncRuntimeDeliveryControls(s);
  }
  function syncRuntimeDeliveryControls(s) {
    const setupOnly = s.runtimeReady === false && !s.deliveryRunning;
    s.deliveryRememberContainer.hidden = setupOnly;
    s.deliveryActions.hidden = setupOnly;
    s.deliveryBackground.hidden = setupOnly;
  }
  function monitorDelivery(bridge) {
    if (!deliveryMonitor) deliveryMonitor = {bridge,timer:null,pending:null,watched:new Set(),notified:new Set()};
    deliveryMonitor.bridge = bridge;
    return deliveryMonitor;
  }
  async function pollDeliveryBridge(bridge) {
    if (!bridge.wechatDelivery) return;
    const monitor = monitorDelivery(bridge);
    clearTimeout(monitor.timer);
    if (monitor.pending) return monitor.pending;
    monitor.pending = (async () => {
      try {
        const status = await bridge.invoke('wechat_delivery_status');
        const run = status.runId || status.jobId;
        if (status.running && run) monitor.watched.add(run);
        if (active?.bridge === bridge) deliveryStatus(active,status);
        const terminal = ['verified','failed','interrupted','cancelled'].includes(status.stage);
        const notificationId = `${run}:${status.stage}`;
        if (terminal && monitor.watched.has(run) && !monitor.notified.has(notificationId)) {
          monitor.notified.add(notificationId); monitor.watched.delete(run);
          const dictionary = messages[bridge.language()] || messages['zh-CN'];
          let notification = dictionary[status.stage === 'verified' ? 'deliveryDone' : status.stage === 'cancelled' ? 'deliveryCancelled' : 'deliveryFailed'] + (status.error ? ` ${incompleteWechatDraft(status) ? dictionary[status.canRecreate === false ? 'deliveryUnconfirmed' : 'deliveryIncomplete'] : String(status.error).includes('DRAFT_UNAVAILABLE') ? dictionary.deliveryUnavailable : String(status.error).includes('JOB_LOCKED') ? dictionary.deliveryLocked : deliveryError(status.error,bridge)}` : '');
          if(status.platform==='weibo')notification=notification.replace(/公众号/g,'微博').replace(/WeChat/g,'Weibo');
          if(status.platform==='x')notification=notification.replace(/公众号/g,'X').replace(/WeChat/g,'X');
          if(previousIncompleteDraft(status)) notification = dictionary.deliveryPreviousIncomplete;
          bridge.notify?.(notification);
        }
        if (status.running) monitor.timer = setTimeout(() => pollDeliveryBridge(monitor.bridge),700);
      } catch (error) {
        if (active?.bridge === bridge) active.deliveryMessage.textContent = `${text('deliveryFailed')} ${bridge.error(error)}`;
      } finally { monitor.pending = null; }
    })();
    return monitor.pending;
  }
  async function pollDelivery(s) { return pollDeliveryBridge(s.bridge); }
  function runtimeSummary(status) {
    const states={ready:'runtimeReadyState',missing:'runtimeMissingState',incompatible:'runtimeIncompatibleState',unchecked:'runtimeUncheckedState',available:'runtimeAvailableState'};
    return [['runtimeNode',status.node],['runtimeBrowser',status.browser]].map(([label,component])=>`${text(label)}：${text(states[component?.state]||'runtimeUncheckedState')}${component?.version?' '+component.version:component?.versions?.length?' '+component.versions.join(', '):''}${component?.name?' ('+component.name+')':''}`).join('；');
  }
  function runtimeAdvice(status,platform) {
    if(status.driver?.state==='invalid')return text('runtimeDriverInvalid');
    if(status.node?.state==='incompatible')return text('runtimeNodeSize');
    if(status.browser?.state==='incompatible')return text('runtimeRepair');
    if(status.node?.state==='missing')return text('runtimeNodeSize');
    if(status.browser?.state==='missing')return text(platform==='x'?'runtimeXMissing':'runtimeBrowserSize');
    return text('runtimeFootnote');
  }
  function sharedRuntimeStatus(s) {
    const known=runtimeResults.get(s.bridge);
    if(!known || known.node?.state!=='ready')return null;
    const platform=deliveryPlatform(s);
    const browser=known.browsers?.find(item=>platform!=='x'||item.name==='Google Chrome') || (platform!=='x'||known.browser?.name==='Google Chrome'?known.browser:null);
    if(!browser || !['ready','available'].includes(browser.state))return null;
    return {...known,ready:true,browser,installCommand:known.installCommand?.replace(/ --platform (wechat|weibo|x)$/,' --platform '+platform)};
  }
  async function checkDeliveryRuntime(s, initial=false, force=false) {
    if (!current(s)) return false;
    const token = s.runtimeCheckToken = (s.runtimeCheckToken || 0) + 1;
    const cached = initial && !force ? sharedRuntimeStatus(s) : null;
    const keepSetup = !initial && !s.runtimeSetup.hidden;
    s.runtimeChecking = true; s.runtimeReady = false; s.runtimeSetup.hidden = !keepSetup;
    s.runtimePending.textContent = text('runtimeChecking');
    s.runtimePending.hidden = keepSetup || !!s.deliveryRunning;
    syncRuntimeDeliveryControls(s); s.deliverySend.disabled = true;
    s.runtimeInstallCommand = '';s.runtimeCopy.disabled = s.runtimeAgent.disabled = true;
    if (!keepSetup) s.runtimeComponents.textContent = '';
    s.runtimeStatus.textContent = keepSetup ? text('runtimeChecking') : '';
    try {
      const status = cached || await s.bridge.invoke('publishing_runtime_status',{platform:deliveryPlatform(s),force});
      if (!current(s) || token !== s.runtimeCheckToken || !s.deliveryPanel.open) return false;
      s.runtimeReady = status.ready === true;
      s.runtimeDiagnostics = status;
      runtimeResults.set(s.bridge,status);
      syncRuntimeDeliveryControls(s);
      s.runtimeSetup.hidden = s.runtimeReady;
      s.runtimeCommand.textContent = status.installCommand || '';
      s.runtimeInstallCommand = status.installCommand || '';
      s.runtimeCopy.disabled = s.runtimeAgent.disabled = !s.runtimeInstallCommand;
      s.runtimeStatus.textContent = '';
      s.runtimeComponents.textContent = runtimeSummary(status);
      s.runtimeFootnote.textContent = runtimeAdvice(status,deliveryPlatform(s));
      return s.runtimeReady;
    } catch {
      if (current(s) && token === s.runtimeCheckToken && s.deliveryPanel.open) {
        s.runtimeReady = false; s.runtimeSetup.hidden = false;
        syncRuntimeDeliveryControls(s);
        s.runtimeStatus.textContent = text('runtimeCheckFailed');
      }
      return false;
    } finally {
      if (current(s) && token === s.runtimeCheckToken) {
        s.runtimeChecking = false; s.runtimePending.hidden = true;
        s.deliverySend.disabled = !!s.deliveryRunning || !!s.deliveryStarting || !s.runtimeReady;
      }
    }
  }
  async function copyRuntimeSetup(s, agent) {
    if (!current(s) || !s.runtimeInstallCommand) return;
    try {
      const value = agent ? `${text('runtimeAgentPreview')}\n\n${text('runtimeAgentPrompt')}\n\n${runtimeSummary(s.runtimeDiagnostics||{})}\n${runtimeAdvice(s.runtimeDiagnostics||{},deliveryPlatform(s))}\n\n${s.runtimeInstallCommand}` : s.runtimeInstallCommand;
      if (s.bridge.copyText) await s.bridge.copyText(value); else await navigator.clipboard.writeText(value);
      if (current(s)) s.runtimeStatus.textContent = text(agent ? 'runtimeAgentCopied' : 'runtimeCopied');
    } catch {
      if (current(s)) s.runtimeStatus.textContent = text('runtimeCopyFailed');
    }
  }
  async function sendWechat(s) {
    if (!current(s) || s.deliveryRunning || s.deliveryStarting) return;
    if (!(await checkDeliveryRuntime(s)) || !current(s)) return;
    const platform = deliveryPlatform(s);
    s.deliveryStarting = true; s.deliveryRunning = true; s.deliverySend.disabled = true;
    try {
      s.deliveryMessage.textContent = text('deliverySave');
      if (!(await save())) throw new Error(text('saveError'));
      if (!current(s)) return;
      const id = `${platform}-${s.id}-${s.revision.slice(0, 24)}`;
      const job = await prepareWechatDelivery({id,platform});
      const status = await s.bridge.invoke('start_wechat_delivery', {job, platform, rememberLogin:s.rememberLogin.checked, recreate:platform !== 'wechat' && !!s.deliveryRecreate && s.deliveryState?.jobId === id});
      const monitor = monitorDelivery(s.bridge);
      monitor.watched.add(status.runId || status.jobId || id);
      s.deliveryStarting = false;
      if (current(s)) deliveryStatus(s,status);
      await pollDeliveryBridge(s.bridge);
    } catch (error) {
      s.deliveryStarting = false;
      if (current(s)) { s.deliveryRunning = false; s.deliverySend.disabled = false; s.deliveryMessage.textContent = `${text('deliveryFailed')} ${String(error).includes('WECHAT_RUNTIME') ? text('deliveryNoRuntime') : String(error).includes('DELIVERY_ALREADY_RUNNING') ? text('deliveryBusy') : deliveryError(error,s.bridge)}`; }
    }
  }
  function deliveryPanel(s) {
    const titleId = `formatting-delivery-title-${s.id}`;
    const panel = element('dialog','',{class:'formatting-delivery','aria-labelledby':titleId});
    const header = element('div','',{class:'formatting-delivery-heading'});
    s.deliveryHeading = element('h2',text('sendWechat'),{id:titleId,tabindex:'-1',autofocus:''});
    header.append(s.deliveryHeading,iconButton('close',text('deliveryClose'),()=>setDeliveryDialog(s,false)));
    s.deliveryIntro=element('p',text('deliveryIntro'));
    s.runtimePending=element('p',text('runtimeChecking'),{role:'status',hidden:''});
    panel.append(header,s.deliveryIntro,s.runtimePending);
    s.runtimeSetup = element('section','',{class:'formatting-runtime-setup',hidden:''});
    s.runtimeSetup.append(element('h3',text('runtimeTitle')));
    s.runtimeComponents=element('p','',{class:'formatting-runtime-components','aria-live':'polite'});s.runtimeSetup.append(s.runtimeComponents);
    const methodTabs = element('div','',{class:'formatting-runtime-tabs',role:'tablist','aria-label':text('runtimeMethod')});
    const methodContent = element('div','',{class:'formatting-runtime-method-content'});
    const agentPane = element('div','',{role:'tabpanel',id:`runtime-agent-${s.id}`});
    const manual = element('div','',{class:'formatting-runtime-manual',role:'tabpanel',id:`runtime-manual-${s.id}`,hidden:''});
    const methods = [];
    const selectMethod = (index,focus=false) => {
      if(s.runtimeAgent)s.runtimeAgent.hidden=index!==0;
      if(s.runtimeCopy)s.runtimeCopy.hidden=index!==1;
      methods.forEach((method,i)=>{
        method.tab.setAttribute('aria-selected',String(i===index));method.tab.tabIndex=i===index?0:-1;method.pane.hidden=i!==index;
        if(focus&&i===index)method.tab.focus();
      });
    };
    for (const [key,pane] of [['runtimeAgentTab',agentPane],['runtimeManual',manual]]) {
      const index = methods.length;
      const tab = button(text(key),()=>selectMethod(index));
      tab.setAttribute('role','tab');tab.id=`runtime-method-${s.id}-${index}`;tab.setAttribute('aria-controls',pane.id);pane.setAttribute('aria-labelledby',tab.id);
      tab.addEventListener('keydown',event=>{if(['ArrowLeft','ArrowRight','Home','End'].includes(event.key)){event.preventDefault();selectMethod(event.key==='Home'?0:event.key==='End'?1:1-index,true);}});
      methods.push({tab,pane});methodTabs.append(tab);
    }
    selectMethod(0);
    agentPane.append(element('p',text('runtimeHelp')),element('p',text('runtimeAgentPreview'),{class:'formatting-runtime-agent-preview'}));
    s.runtimeStatus = element('p','',{'aria-live':'polite'});s.runtimeSetup.append(s.runtimeStatus);
    const setupActions = element('div','',{class:'formatting-runtime-actions'});
    s.runtimeCopy = button(text('runtimeCopy'),()=>copyRuntimeSetup(s,false));
    s.runtimeAgent = button(text('runtimeAgent'),()=>copyRuntimeSetup(s,true));
    s.runtimeAgent.className = 'formatting-runtime-primary';
    s.runtimeCopy.disabled = s.runtimeAgent.disabled = true;
    manual.append(element('p',text('runtimeManualHelp')));
    s.runtimeCommand = element('pre','',{'data-i18n-skip':'true',tabindex:'0'});
    manual.append(s.runtimeCommand);
    methodContent.append(agentPane,manual);
    setupActions.append(s.runtimeAgent,s.runtimeCopy,button(text('runtimeCheck'),()=>checkDeliveryRuntime(s,false,true)));
    selectMethod(0);
    s.runtimeFootnote=element('small',text('runtimeFootnote'));
    s.runtimeSetup.append(methodTabs,methodContent,setupActions,s.runtimeFootnote,element('small',text('runtimeCopyHelp'),{class:'formatting-runtime-copy-note'}));panel.append(s.runtimeSetup);
    const label = element('label',''); s.rememberLogin = element('input','',{type:'checkbox'});
    s.deliveryRememberContainer = label;
    try { s.rememberLogin.checked = localStorage.getItem('nutbook.wechat.rememberLogin') === 'true'; } catch { s.rememberLogin.checked = false; }
    s.rememberLogin.addEventListener('change', () => { try { localStorage.setItem(`nutbook.${deliveryPlatform(s)}.rememberLogin`,String(s.rememberLogin.checked)); } catch {} });
    s.deliveryRememberLabel=element('span',text('rememberLogin'));label.append(s.rememberLogin,s.deliveryRememberLabel); panel.append(label);
    s.deliveryMessage = element('p','',{role:'status','aria-live':'polite'}); panel.append(s.deliveryMessage);
    s.deliveryProgress = element('progress','',{max:'6',value:'0','aria-label':text('sendWechat')});s.deliveryProgress.hidden=true;panel.append(s.deliveryProgress);
    const actions = element('div','',{class:'formatting-delivery-actions'});
    s.deliveryActions = actions;
    s.deliverySend = button(text('sendNow'), () => sendWechat(s));
    s.deliveryCancel = button(text('cancelDelivery'), async () => { try { await s.bridge.invoke('control_wechat_delivery',{action:'cancel'}); await pollDelivery(s); } catch (error) { if (current(s)) s.deliveryMessage.textContent=s.bridge.error(error); } }); s.deliveryCancel.hidden = true;
    s.deliveryView = button(text('viewDraft'), async () => { try { await s.bridge.invoke('control_wechat_delivery',{action:'view'}); } catch (error) { if (current(s)) s.deliveryMessage.textContent=s.bridge.error(error); } }); s.deliveryView.hidden = true;
    s.deliveryLogin=button(text('deliveryXContinue'),async()=>{try{await s.bridge.invoke('control_wechat_delivery',{action:'login'});s.deliveryLogin.disabled=true;}catch(error){s.deliveryMessage.textContent=s.bridge.error(error);}});s.deliveryLogin.hidden=true;
    actions.append(s.deliverySend,s.deliveryLogin,s.deliveryCancel,s.deliveryView);
    s.deliveryBackground = element('small',text('deliveryBackground'));
    panel.append(actions,s.deliveryBackground);
    panel.addEventListener('close',()=>{s.runtimeCheckToken=(s.runtimeCheckToken||0)+1;Object.values(s.platformSendButtons||{}).forEach(send=>send.setAttribute('aria-expanded','false'));});
    panel.addEventListener('click',event=>{
      if(event.target!==panel)return;
      const rect=panel.getBoundingClientRect();
      if(event.clientX<rect.left||event.clientX>rect.right||event.clientY<rect.top||event.clientY>rect.bottom)setDeliveryDialog(s,false);
    });
    return panel;
  }
  // Freeze the saved platform draft using the same conversion as WeChat clipboard export.
  // This API prepares content only; it never opens a browser or sends a draft.
  async function prepareWechatDelivery({ id, coverIndex = 0, platform = 'wechat' } = {}) {
    const s = active;
    if (!s || !current(s)) throw new Error('NO_FORMATTING_DRAFT');
    if (!/^[a-zA-Z0-9_-]{1,80}$/.test(id || '')) throw new Error('INVALID_DELIVERY_ID');
    const markdown = flush(s);
    if (!s.revision || serialized(s) !== s.baseline || s.saving) throw new Error('SAVE_DRAFT_BEFORE_DELIVERY');
    const pref = structuredClone(settings(s));
    if (!['wechat','weibo','x'].includes(platform)) throw new Error('INVALID_PLATFORM');
    const summary = platform==='x' ? '' : s.data.metadata?.[platform] || '';
    const result = await convert(s, markdown, pref, platform);
    if (!current(s)) throw new Error('superseded');
    if (result.errors.length) throw new Error(`${text('failedImages')}\n${result.errors.join('\n')}`);
    const heading = result.section.querySelector(':scope > h1');
    const title = heading?.textContent.trim() || result.section.dataset.articleTitle || '';
    if (platform === 'weibo' && ([...title].length > 32 || [...summary].length > 44)) throw new Error(text('weiboDeliveryLimit'));
    if (!title) throw new Error(text('wechatNoTitle'));
    heading?.remove();
    delete result.section.dataset.articleTitle;
    const images = [];
    for (const img of result.section.querySelectorAll('img')) {
      const match = /^data:(image\/(?:png|jpeg|webp|gif));base64,([A-Za-z0-9+/]+=*)$/.exec(img.getAttribute('src') || '');
      if (!match) throw new Error('INVALID_DELIVERY_IMAGE');
      const imageId = `image-${images.length + 1}`;
      images.push({ id:imageId, mime:match[1], base64:match[2] });
      img.removeAttribute('src');
      img.setAttribute('data-nutbook-image', imageId);
    }
    if (images.length && (!Number.isInteger(coverIndex) || coverIndex < 0 || coverIndex >= images.length)) throw new Error('INVALID_DELIVERY_COVER');
    return { version:1, id, title, summary, html:result.section.outerHTML, images, ...(images.length ? {coverId:images[coverIndex].id} : {}) };
  }
  window.NutbookFormatting = { open, leave, save, prepareWechatDelivery, refreshLanguage, activeId: () => active?.id ?? null, label: language => messages[language]?.title || messages['zh-CN'].title };
})();
