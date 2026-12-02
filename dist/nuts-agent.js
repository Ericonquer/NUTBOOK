window.createNutsAgent = function ({ invoke, listen, copy, refreshIssues, report, setIcon, confirm, configure }) {
  const providers = ['codex', 'workbuddy'];
  const names = { codex: 'Codex', workbuddy: 'WorkBuddy' };
  const scheduled = new Map();
  const currentProvider = id => scheduled.get(id) || running.get(id);
  const running = new Map(), cancelling = new Set(), stages = new Map(), bindings = new Map(), checking = new Set();
  const statuses = new Map(), messages = new Map(), requests = new Map(), revisions = new Map(), statusErrors = new Set();
  let selectedAgent = 'codex', connecting = null, connectionCancelled = false, subscribed, closePicker = () => {}, pickerButton = null;
  const feedback = document.getElementById('nutsAgentConnectionStatus');
  const connect = document.getElementById('nutsAgentConnect');
  const reconnect = document.getElementById('nutsAgentReconnect');
  const linkIcon = '<path d="m8 6 2-2a4 4 0 0 1 6 6l-2 2M6 8l-2 2a4 4 0 0 0 6 6l2-2M7 13l6-6"/>';
  const stageText = (stage, provider) => ({
    starting: copy(`正在启动 ${names[provider]}…`, `Starting ${names[provider]}…`),
    login: copy('请在浏览器完成 WorkBuddy 登录', 'Complete WorkBuddy login in your browser'),
    preparing_attachments: copy('正在核对附件…', 'Checking attachments…'),
    claimed: copy(`已交给 ${names[provider]}`, `Assigned to ${names[provider]}`),
    working: copy(`${names[provider]} 正在处理…`, `${names[provider]} is working…`),
    reconnecting: copy('正在重新连接模型服务…', 'Reconnecting to the model service…'),
    session_migrating: copy('正在续接原 Codex 会话…', 'Continuing the original Codex session…'),
    preparing_images: copy('正在收拢配图…', 'Preparing generated images…'),
    draft_written: copy('结果已返回，正在核对…', 'Result returned. Verifying…'),
    cancelling: copy('正在取消…', 'Cancelling…'),
    permission_denied: copy('所需操作超出本轮素材权限', 'An operation exceeded this task’s file permissions'),
  })[stage] || '';
  const errorText = error => {
    const detail = String(error).replace(/^Error:\s*/, '');
    if (detail.includes('already been returned')) return copy('结果已返回，请审阅。', 'The result has already returned. Review it now.');
    if (detail.includes('Agent is busy')) return copy('当前有任务在运行，请先完成或取消。', 'An Agent is busy. Finish or cancel the current task first.');
    if (detail.includes('CODEX_NOT_INSTALLED')) return copy('请先安装 Codex 桌面应用。', 'Install the Codex desktop app first.');
    if (detail.includes('CODEX_LOGIN_REQUIRED')) return copy('请先在 Codex 桌面应用登录，再到设置连接。', 'Sign in to the Codex desktop app, then connect in Settings.');
    return detail;
  };
  function paintConnection() {
    const supported = providers.includes(selectedAgent), status = statuses.get(selectedAgent), name = names[selectedAgent];
    const ownConnect = connecting === selectedAgent, connected = Boolean(status?.connected);
    const busy = Boolean(status?.active_issue) || running.size > 0 || scheduled.size > 0 || Boolean(connecting && !ownConnect);
    const label = ownConnect ? copy('取消连接', 'Cancel connection') : connected ? copy(`断开 ${name}`, `Disconnect ${name}`) : copy(`连接 ${name}`, `Connect ${name}`);
    connect.setAttribute('aria-label', supported ? label : copy('尚未接入任务执行', 'Task execution is not supported yet'));
    connect.dataset.tooltip = connect.getAttribute('aria-label');
    connect.innerHTML = `<svg viewBox="0 0 20 20" aria-hidden="true">${ownConnect ? '<path d="m5 5 10 10M15 5 5 15"/>' : linkIcon}</svg>`;
    connect.disabled = !supported || (!ownConnect && (!status?.available || busy));
    const reconnectLabel = supported ? copy(`重新连接 ${name}`, `Reconnect ${name}`) : copy('尚未接入任务执行', 'Task execution is not supported yet');
    reconnect.setAttribute('aria-label', reconnectLabel); reconnect.dataset.tooltip = reconnectLabel;
    reconnect.disabled = !supported || !connected || !status?.available || busy || Boolean(connecting);
    feedback.textContent = !supported ? copy('尚未接入', 'Not supported yet') : messages.get(selectedAgent) || (!status ? copy('正在检测…', 'Detecting…') : !status.available ? copy('未检测到可用组件', 'Execution components not found') : connected ? copy('已连接', 'Connected') : copy('未连接', 'Not connected'));
  }
  function paint(id) {
    const binding = bindings.get(id); if (!binding) return;
    const { button, status, issue, reassign } = binding, provider = currentProvider(id);
    const previous = providers.includes(issue.agent_provider) ? issue.agent_provider : null;
    button.hidden = Boolean(issue.archived_at) || (issue.status !== 'open' && !provider);
    button.disabled = cancelling.has(id) || checking.has(id);
    if (provider || previous) { button.removeAttribute('aria-haspopup'); button.removeAttribute('aria-expanded'); }
    else { button.setAttribute('aria-haspopup', 'menu'); if (!button.hasAttribute('aria-expanded')) button.setAttribute('aria-expanded', 'false'); }
    if (provider) binding.reopen.hidden = true;
    setIcon(button, provider ? 'close' : 'send', provider ? copy(`取消 ${names[provider]} 任务`, `Cancel ${names[provider]} task`) : previous ? copy(`继续交给 ${names[previous]}`, `Continue with ${names[previous]}`) : copy('派发任务', 'Assign task'));
    if (reassign) {
      reassign.hidden = button.hidden || Boolean(provider) || !previous; reassign.disabled = checking.has(id);
      reassign.setAttribute('aria-haspopup', 'menu');
      setIcon(reassign, 'reassign', copy('重新指派', 'Reassign task'));
    }
    if (provider) status.textContent = stageText(stages.get(id), provider) || stageText('working', provider);
  }
  async function subscribe() {
    if (!subscribed) subscribed = listen('nuts-agent-progress', ({ payload }) => {
      const id = payload.issue_id;
      if (id === 'connect' ? !connecting || (payload.provider && payload.provider !== connecting) : !running.has(id)) return;
      if (payload.event.type !== 'stage') return;
      stages.set(id, payload.event.stage);
      if (id === 'connect') { messages.set(connecting, stageText(payload.event.stage, connecting)); paintConnection(); }
      else paint(id);
    }).catch(error => { subscribed = null; throw error; });
    await subscribed;
  }
  function invalidate(provider) { revisions.set(provider, (revisions.get(provider) || 0) + 1); requests.delete(provider); }
  async function refresh(provider = selectedAgent) {
    paintConnection();
    if (!providers.includes(provider) || connecting === provider) return;
    if (requests.has(provider)) return requests.get(provider);
    const revision = revisions.get(provider) || 0;
    const request = Promise.resolve().then(async () => {
      try {
        const status = await invoke('nuts_agent_status', { provider });
        if ((revisions.get(provider) || 0) === revision) { statuses.set(provider, status); if (statusErrors.delete(provider)) messages.delete(provider); return status; }
      } catch (error) { if ((revisions.get(provider) || 0) === revision) { statusErrors.add(provider); messages.set(provider, errorText(error)); } }
      finally { if (requests.get(provider) === request) requests.delete(provider); paintConnection(); }
    });
    requests.set(provider, request); return request;
  }
  async function connectAgent(provider = selectedAgent) {
    if (!providers.includes(provider) || connecting) return;
    connecting = provider; connectionCancelled = false; invalidate(provider);
    messages.set(provider, stageText('starting', provider)); paintConnection();
    try { await subscribe(); await invoke('nuts_agent_connect', { provider }); messages.delete(provider); }
    catch (error) { messages.set(provider, connectionCancelled ? copy('已取消连接操作', 'Connection attempt cancelled') : errorText(error)); }
    finally { connecting = null; await refresh(provider); }
  }
  connect.onclick = async () => {
    const provider = selectedAgent; if (!providers.includes(provider)) return;
    if (connecting === provider) {
      connectionCancelled = true;
      try { await invoke('nuts_agent_cancel', { issueId: 'connect' }); }
      catch (error) { messages.set(provider, errorText(error)); paintConnection(); }
      return;
    }
    if (statuses.get(provider)?.connected) {
      if (!await confirm({ title: copy(`断开 ${names[provider]}`, `Disconnect ${names[provider]}`), message: copy('停止派发新任务，保留登录资料和已有稿件。之后可重新连接。', 'Stop assigning new tasks while keeping login details and existing drafts. You can reconnect later.'), confirmText: copy('断开', 'Disconnect') })) return;
      try { await invoke('nuts_agent_disconnect', { provider }); invalidate(provider); messages.delete(provider); await refresh(provider); }
      catch (error) { messages.set(provider, errorText(error)); paintConnection(); }
      return;
    }
    await connectAgent(provider);
  };
  reconnect.onclick = () => connectAgent();
  function attachmentError(detail) {
    const match = /^NUTS_ATTACHMENT:(format|missing|limit|empty|unreadable):([\s\S]+)$/.exec(detail);
    if (!match) return '';
    const [, reason, name] = match;
    switch (reason) {
      case 'format': return copy(`“${name}” 的格式无法提取正文。请换成 PDF、DOCX、PPTX 或 XLSX，或移除后再派发。`, `Unable to extract text from “${name}” in this format. Replace it with PDF, DOCX, PPTX or XLSX, or remove it and assign again.`);
      case 'missing': return copy(`找不到附件“${name}”。请重新添加后再派发。`, `Attachment “${name}” is missing. Add it again before assigning.`);
      case 'limit': return copy(`“${name}” 导致本轮附件超过文件、页数或文本上限。请缩减附件后再派发。`, `Attachment “${name}” exceeds a file, page or text limit for this run. Reduce the attachments and assign again.`);
      case 'empty': return copy(`“${name}” 没有可提取的文本。请换成含可选取文本的版本，或移除后再派发。`, `No extractable text in “${name}”. Replace it with a version containing selectable text, or remove it and assign again.`);
      default: return copy(`无法读取“${name}” 的正文。请更换可打开且未加密的副本，或移除后再派发。`, `Unable to read text from “${name}”. Replace it with a valid, unencrypted copy, or remove it and assign again.`);
    }
  }
  async function dispatch(issue, provider) {
    if (currentProvider(issue.id)) return;
    running.set(issue.id, provider); stages.set(issue.id, 'starting'); paint(issue.id); paintConnection(); report(issue.id, '');
    try {
      await subscribe();
      const version = await invoke('nuts_agent_dispatch', { issueId: issue.id, provider });
      issue.agent_provider = provider;
      report(issue.id, copy(`${names[provider]} 已交回第 ${version} 版，请审阅。`, `${names[provider]} returned version ${version}. Review the result.`));
    } catch (error) {
      const detail = String(error).replace(/^Error:\s*/, '');
      const message = cancelling.has(issue.id) ? copy('已取消，可重新派发。', 'Cancelled. You can assign it again.')
        : detail.includes('WORKBUDDY_LOGIN_REQUIRED') ? copy('请先到设置 → Agent 接入连接 WorkBuddy，再重试。', 'Connect WorkBuddy in Settings → Agent, then retry.')
          : detail.includes('SESSION_WORKSPACE_MISSING') ? copy('会话目录不可用，已有结果已保留。', 'The session folder is unavailable. Existing results are preserved.')
            : detail.includes('ENOENT') ? copy('本轮文件路径不可用，请重新派发。', 'A task file is unavailable. Assign the task again.')
              : detail.includes('stopped or the task was cancelled') ? copy('任务已中断，可重新派发。', 'Task interrupted. You can assign it again.')
                : detail.includes('did not complete the draft') ? copy('本轮未完成，请重新派发。', 'This run did not finish. Assign it again.') : errorText(error);
      const attachment = cancelling.has(issue.id) ? '' : attachmentError(detail);
      report(issue.id, attachment || message, attachment || detail);
    } finally {
      running.delete(issue.id); cancelling.delete(issue.id); stages.delete(issue.id); paint(issue.id);
      await refreshIssues(); await refresh(provider);
    }
  }
  async function continueTask(issue) {
    const provider = issue.agent_provider;
    if (!providers.includes(provider) || checking.has(issue.id) || currentProvider(issue.id)) return;
    checking.add(issue.id); paint(issue.id);
    report(issue.id, copy(`正在检查 ${names[provider]}…`, `Checking ${names[provider]}…`));
    let status;
    try { status = await refresh(provider); }
    finally { checking.delete(issue.id); paint(issue.id); }
    if (bindings.get(issue.id)?.issue.status !== 'open') return;
    if (!status?.available || !status.connected) {
      report(issue.id, copy(`${names[provider]} 不可用，请到设置重新连接，或点击“重新指派”。`, `${names[provider]} is unavailable. Reconnect in Settings or choose Reassign task.`));
      return;
    }
    if (status.active_issue || connecting || running.size || scheduled.size) {
      report(issue.id, copy('当前有任务在运行，请先完成或取消。', 'An Agent is busy. Finish or cancel the current task first.'));
      return;
    }
    await dispatch(issue, provider);
  }
  function choose(issue, button) {
    return chooseProvider(button, {
      available: () => issue.status === 'open',
      select: provider => dispatch(issue, provider),
    });
  }

  async function chooseProvider(button, { available, select, automatic = false, disable }) {
    if (pickerButton === button) { closePicker(true); return; }
    closePicker(); pickerButton = button;
    const menu = document.createElement('div'); menu.className = 'nuts-agent-picker'; menu.setAttribute('role', 'menu'); menu.addEventListener('contextmenu', event => event.preventDefault());
    menu.setAttribute('aria-label', automatic ? copy('选择自动派发 Agent', 'Choose an Agent for automatic dispatch') : copy('选择执行 Agent', 'Choose an execution Agent'));
    button.setAttribute('aria-expanded', 'true');
    let closed = false;
    const close = (focus = false) => {
      if (closed) return; closed = true; if (pickerButton === button) pickerButton = null; menu.remove(); button.setAttribute('aria-expanded', 'false');
      document.removeEventListener('pointerdown', outside, true); document.removeEventListener('keydown', keydown, true);
      window.removeEventListener('resize', hide); window.removeEventListener('scroll', hide, true); window.removeEventListener('blur', hide);
      if (focus && button.isConnected) button.focus();
    };
    const hide = () => close();
    const outside = event => { if (!menu.contains(event.target) && !button.contains(event.target)) close(); };
    const keydown = event => {
      if (event.key === 'Escape') { event.preventDefault(); event.stopImmediatePropagation(); close(true); }
      if (['ArrowDown','ArrowUp','Home','End'].includes(event.key)) {
        event.preventDefault(); event.stopImmediatePropagation();
        const buttons = [...menu.querySelectorAll('button')], index = buttons.indexOf(document.activeElement);
        buttons[event.key === 'Home' ? 0 : event.key === 'End' ? buttons.length-1 : (index+(event.key==='ArrowDown'?1:-1)+buttons.length)%buttons.length]?.focus();
      }
      if (event.key === 'Tab' || event.ctrlKey || event.metaKey) close();
    };
    closePicker = close;
    document.addEventListener('pointerdown', outside, true); document.addEventListener('keydown', keydown, true);
    window.addEventListener('resize', hide); window.addEventListener('scroll', hide, true); window.addEventListener('blur', hide);
    await Promise.all(providers.map(provider => refresh(provider)));
    if (closed || !button.isConnected || !button.getClientRects().length || button.hidden || !available()) return close();
    for (const provider of providers) {
      const ready = statuses.get(provider)?.available && statuses.get(provider)?.connected;
      const busy = !automatic && (Boolean(statuses.get(provider)?.active_issue) || running.size > 0 || scheduled.size > 0 || Boolean(connecting));
      const option = document.createElement('button'); option.type = 'button'; option.setAttribute('role', 'menuitem');
      option.dataset.agentProvider = provider; option.disabled = busy;
      const label = busy ? copy('当前有任务在运行', 'An Agent is busy') : ready ? (automatic ? copy(`自动派给 ${names[provider]}`, `Auto-assign to ${names[provider]}`) : copy(`交给 ${names[provider]}`, `Assign to ${names[provider]}`)) : copy(`连接 ${names[provider]}`, `Connect ${names[provider]}`);
      option.setAttribute('aria-label', label); option.dataset.tooltip = label;
      const icon = document.createElement('img'); icon.src = `assets/agent-icons/${provider}.png`; icon.alt = '';
      const text = document.createElement('span'); text.textContent = names[provider];
      const state = document.createElement('small'); state.textContent = busy ? copy('忙碌中', 'Busy') : ready ? '' : !statuses.get(provider)?.available ? copy('未检测到', 'Not detected') : copy('未连接', 'Not connected');
      option.append(icon, text, state); menu.append(option);
      option.onclick = () => { close(true); if (ready) select(provider); else configure?.(provider); };
    }
    if (disable) {
      const option = document.createElement('button'); option.type = 'button'; option.setAttribute('role', 'menuitem');
      option.textContent = copy('关闭自动派发', 'Turn off automatic dispatch');
      option.dataset.tooltip = option.textContent;
      option.onclick = () => { close(true); disable(); };
      menu.append(option);
    }
    document.body.append(menu);
    const rect = button.getBoundingClientRect(), size = menu.getBoundingClientRect();
    menu.style.left = `${Math.max(8, Math.min(innerWidth-size.width-8, rect.right-size.width))}px`;
    menu.style.top = `${rect.bottom+size.height+8<innerHeight ? rect.bottom+6 : Math.max(8, rect.top-size.height-6)}px`;
    document.addEventListener('pointerdown', outside, true); document.addEventListener('keydown', keydown, true);
    window.addEventListener('resize', hide); window.addEventListener('scroll', hide, true); window.addEventListener('blur', hide);
    menu.querySelector('button')?.focus();
  }
  return {
    refresh,
    chooseForSchedule(button, available, select, disable) { return chooseProvider(button, { available, select, disable, automatic: true }); },
    updateScheduled(payload) {
      const { issue_id: id, provider, event } = payload;
      if (payload.type === 'progress') {
        const first = !scheduled.has(id);
        scheduled.set(id, provider);
        if (event.type === 'stage' && !cancelling.has(id)) stages.set(id, event.stage);
        paint(id);
        if (first) { paintConnection(); return true; }
        return false;
      }
      if (!scheduled.delete(id)) return true;
      const cancelled = cancelling.delete(id);
      stages.delete(id); paint(id); paintConnection();
      const message = payload.error
        ? cancelled ? copy('已取消，自动派发已暂停。', 'Cancelled. Automatic dispatch is paused.')
          : attachmentError(payload.error) || copy('自动派发失败，已暂停。', 'Automatic dispatch paused after a failure.')
        : copy(`${names[provider]} 已交回第 ${payload.version} 版，请审阅。`, `${names[provider]} returned version ${payload.version}. Review the result.`);
      report(id, message, message);
      return true;
    },
    attachmentError,
    selectAgent(id) { if (selectedAgent !== id) { selectedAgent = id; refresh(); } paintConnection(); },
    isRunning: id => Boolean(currentProvider(id)),
    bind(issue, button, status, reopen, reassign) {
      bindings.set(issue.id, { issue, button, status, reopen, reassign }); paint(issue.id);
      button.onclick = async () => {
        if (currentProvider(issue.id)) {
          cancelling.add(issue.id); stages.set(issue.id, 'cancelling'); paint(issue.id);
          try { await invoke('nuts_agent_cancel', { issueId: issue.id }); }
          catch (error) { cancelling.delete(issue.id); report(issue.id, errorText(error)); paint(issue.id); }
        } else if (providers.includes(issue.agent_provider)) await continueTask(issue);
        else await choose(issue, button);
      };
      if (reassign) reassign.onclick = () => choose(issue, reassign);
    },
  };
};
