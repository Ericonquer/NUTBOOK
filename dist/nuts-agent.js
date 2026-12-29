window.createNutsAgent = function ({ invoke, listen, copy, refreshIssues, report, setIcon, confirm, configure }) {
  const providers = ['codex', 'workbuddy'];
  const names = { codex: 'Codex', workbuddy: 'WorkBuddy' };
  const defaultButton = document.getElementById('nutsAgentDefault');
  const defaultKey = 'nutbook.defaultAgent';
  function defaultProvider() {
    const value = localStorage.getItem(defaultKey);
    return providers.includes(value) ? value : '';
  }
  if (defaultButton) defaultButton.onclick = () => {
    if (defaultProvider() === selectedAgent) localStorage.removeItem(defaultKey);
    else localStorage.setItem(defaultKey, selectedAgent);
    paintConnection();
    for (const id of bindings.keys()) paint(id);
  };
  const scheduled = new Map();
  const currentProvider = id => scheduled.get(id) || running.get(id);
  const running = new Map(), cancelling = new Set(), stages = new Map(), bindings = new Map(), checking = new Set();
  const statuses = new Map(), messages = new Map(), requests = new Map(), revisions = new Map(), statusErrors = new Set();
  let selectedAgent = 'codex', connecting = null, connectionCancelled = false, subscribed, closePicker = () => {}, pickerButton = null;
  const feedback = document.getElementById('nutsAgentConnectionStatus');
  const connect = document.getElementById('nutsAgentConnect');
  const reconnect = document.getElementById('nutsAgentReconnect');
  const modelSettings = document.getElementById('nutsAgentModelSettings');
  const modelPicker = document.getElementById('nutsAgentModelPicker');
  const modelValue = modelPicker.querySelector('span');
  const modelStatus = document.getElementById('nutsAgentModelStatus');
  const reasoningRow = document.getElementById('nutsCodexReasoningRow');
  const reasoningPicker = document.getElementById('nutsCodexReasoningPicker');
  const reasoningValue = reasoningPicker.querySelector('span');
  const reasoningLabel = (effort, model) => {
    const names = {
      none: copy('无', 'None'), minimal: copy('最低', 'Minimal'), low: copy('低', 'Low'),
      medium: copy('中', 'Medium'), high: copy('高', 'High'), xhigh: copy('特高', 'Extra high'),
      max: copy('最高', 'Maximum'), ultra: copy('Ultra', 'Ultra'),
    };
    if (effort) return names[effort] || effort;
    const defaultLevel = names[model?.default_reasoning_level];
    return defaultLevel ? copy(`模型默认（${defaultLevel}）`, `Model default (${defaultLevel})`) : copy('模型默认', 'Model default');
  };
  const modelPrefs = new Map(providers.map(provider => [provider, {
    saved: null, effort: null, loading: false, saving: false, message: '', catalog: null, catalogRequest: null, expires: 0, prefetchAfter: 0,
  }]));
  function modelLabel(provider, id) {
    if (!id) return provider === 'workbuddy' ? copy('Auto（自动选择）', 'Auto') : copy('使用 Codex 默认模型', 'Use Codex default');
    const catalog = modelPrefs.get(provider)?.catalog || [];
    const option = catalog.find(model => model.id === id);
    if (!option) return id;
    return catalog.some(model => model.id !== id && model.name === option.name)
      ? `${option.name} (${id})`
      : option.name;
  }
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
    if (detail.includes('WORKBUDDY_MODEL_UNAVAILABLE')) return copy('所选 WorkBuddy 模型已不可用。请到 Agent 接入重新选择模型。', 'The selected WorkBuddy model is unavailable. Choose another in Agent settings.');
    if (detail.includes('CODEX_LOGIN_REQUIRED')) return copy('请先在 Codex 桌面应用登录，再到设置连接。', 'Sign in to the Codex desktop app, then connect in Settings.');
    return detail;
  };
  function paintConnection() {
    const supported = providers.includes(selectedAgent), status = statuses.get(selectedAgent), name = names[selectedAgent];
    const ownConnect = connecting === selectedAgent, connected = Boolean(status?.connected);
    if (defaultButton) {
      const preferred = defaultProvider();
      const chosen = preferred === selectedAgent;
      for (const row of document.querySelectorAll('#settingsNbskillAgentStrip [data-nbskill-agent-id]')) {
        const marked = row.dataset.nbskillAgentId === preferred;
        const star = row.querySelector('.default-agent-star');
        if (marked && !star) {
          const icon = defaultButton.querySelector('svg').cloneNode(true);
          icon.classList.add('default-agent-star');
          row.append(icon);
        } else if (!marked) star?.remove();
        row.dataset.baseLabel ||= row.getAttribute('aria-label');
        row.dataset.tooltip = row.dataset.baseLabel + (marked ? copy('，默认 Agent', ', Default Agent') : '');
        row.setAttribute('aria-label', row.dataset.tooltip);
      }
      defaultButton.hidden = !supported;
      defaultButton.disabled = !chosen && !(connected && status?.available);
      defaultButton.setAttribute('aria-pressed', String(chosen));
      defaultButton.dataset.tooltip = chosen ? copy('取消默认 Agent', 'Clear default Agent') : copy('设为默认 Agent', 'Set as default Agent');
      defaultButton.setAttribute('aria-label', defaultButton.dataset.tooltip);
    }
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
    const preference = modelPrefs.get(selectedAgent);
    modelSettings.hidden = !preference;
    if (!preference) return;
    document.getElementById('nutsAgentModelLabel').textContent = copy('任务模型', 'Task model');
    modelValue.textContent = modelLabel(selectedAgent, preference.saved);
    const pickerLabel = copy(`选择 ${name} 模型（${modelValue.textContent}）`, `Choose ${name} model (${modelValue.textContent})`);
    modelPicker.setAttribute('aria-label', pickerLabel);
    modelPicker.dataset.tooltip = pickerLabel;
    modelStatus.textContent = preference.message;
    modelPicker.disabled = preference.loading || preference.saved === null;
    modelPicker.setAttribute('aria-disabled', String(preference.saving || modelPicker.disabled));
    reasoningRow.hidden = selectedAgent !== 'codex';
    if (!reasoningRow.hidden) {
      document.getElementById('nutsCodexReasoningLabel').textContent = copy('思考档位', 'Reasoning effort');
      const model = preference.catalog?.find(item => item.id === preference.saved);
      reasoningValue.textContent = reasoningLabel(preference.effort, model);
      const label = preference.saved
        ? copy(`选择思考档位（${reasoningValue.textContent}）`, `Choose reasoning effort (${reasoningValue.textContent})`)
        : copy('选择任务模型后可指定思考档位', 'Choose a task model to set its reasoning effort');
      reasoningPicker.setAttribute('aria-label', label);
      reasoningPicker.dataset.tooltip = label;
      reasoningPicker.disabled = !preference.saved || preference.loading || preference.saving;
    }
  }
  async function loadModelPreference(provider) {
    const preference = modelPrefs.get(provider);
    if (!preference || preference.saved !== null || preference.loading) return;
    preference.loading = true;
    preference.message = copy('正在读取模型设置…', 'Reading model setting…');
    paintConnection();
    try {
      preference.saved = await invoke('nuts_agent_model', { provider });
      if (provider === 'codex') await loadReasoning(preference);
      preference.message = '';
    } catch (error) {
      preference.message = copy('读取模型设置失败，请重新打开 Agent 设置。', 'Could not read the model setting. Reopen Agent settings to retry.');
    } finally {
      preference.loading = false;
      paintConnection();
    }
  }
  function fetchCatalog(provider) {
    const preference = modelPrefs.get(provider);
    if (preference.catalogRequest) return preference.catalogRequest;
    const request = invoke('nuts_agent_models', { provider }).then(models => {
      if (preference.catalogRequest === request) {
        preference.catalog = models;
        preference.expires = Date.now() + 5 * 60_000;
        paintConnection();
      }
      return models;
    }).finally(() => {
      if (preference.catalogRequest === request) preference.catalogRequest = null;
    });
    preference.catalogRequest = request;
    return request;
  }
  function prefetchCatalog(provider) {
    const status = statuses.get(provider), preference = modelPrefs.get(provider);
    if (provider !== selectedAgent || !modelSettings.getClientRects().length
      || !status?.connected || status.active_issue || connecting || running.size || scheduled.size
      || !preference || Math.max(preference.expires, preference.prefetchAfter) > Date.now()) return;
    preference.prefetchAfter = Date.now() + 30_000;
    void fetchCatalog(provider).catch(() => {});
  }
  async function saveModel(provider, model) {
    const preference = modelPrefs.get(provider);
    if (preference.saving || model === preference.saved) return;
    preference.saving = true;
    preference.message = copy('正在保存…', 'Saving…');
    paintConnection();
    try {
      preference.saved = await invoke('nuts_save_agent_model', { provider, model });
      preference.message = '';
      if (provider === 'codex') await loadReasoning(preference);
    } catch (error) {
      preference.message = copy('模型未保存，请重新选择。', 'Model was not saved. Choose again to retry.');
    } finally {
      preference.saving = false;
      paintConnection();
    }
  }
  async function loadReasoning(preference) {
    preference.effort = null;
    try {
      preference.effort = preference.saved ? await invoke('nuts_codex_reasoning', { model: preference.saved }) : '';
    } catch {
      preference.message = copy('读取思考档位失败，可重新选择。', 'Could not read reasoning effort. Choose it again to retry.');
    }
  }
  async function saveReasoning(model, effort) {
    const preference = modelPrefs.get('codex');
    if (preference.saving || preference.saved !== model || preference.effort === effort) return;
    preference.saving = true;
    preference.message = copy('正在保存…', 'Saving…');
    paintConnection();
    try {
      preference.effort = await invoke('nuts_codex_reasoning', { model, effort });
      preference.message = '';
    } catch {
      preference.message = copy('思考档位未保存，请重新选择。', 'Reasoning effort was not saved. Choose again to retry.');
    } finally {
      preference.saving = false;
      paintConnection();
    }
  }
  reasoningPicker.onclick = () => {
    const preference = modelPrefs.get('codex'), id = preference.saved;
    return showPicker(reasoningPicker, copy('思考档位', 'Reasoning effort'), () => selectedAgent === 'codex' && preference.saved === id, async (menu, close, isClosed, position) => {
      menu.classList.add('nuts-model-picker');
      const status = document.createElement('p');
      status.setAttribute('role', 'status');
      status.textContent = copy('正在读取可用档位…', 'Reading available levels…');
      menu.append(status);
      let model;
      try {
        const catalog = preference.expires > Date.now() ? preference.catalog : await fetchCatalog('codex');
        model = catalog?.find(item => item.id === id);
        status.textContent = model?.reasoning_levels?.length ? '' : copy('此模型未提供可选档位。', 'This model did not report available levels.');
      } catch {
        status.textContent = copy('读取档位失败。请重新打开选框重试。', 'Could not read the levels. Reopen this menu to retry.');
      }
      if (isClosed()) return;
      for (const effort of ['', ...new Set(model?.reasoning_levels || [])]) {
        const option = document.createElement('button');
        option.type = 'button';
        option.setAttribute('role', 'menuitemradio');
        option.setAttribute('aria-checked', String(effort === preference.effort));
        option.textContent = reasoningLabel(effort, model);
        option.setAttribute('aria-label', option.textContent);
        option.dataset.tooltip = option.textContent;
        option.onclick = () => { close(true); void saveReasoning(id, effort); };
        menu.append(option);
      }
      if (!status.textContent) status.remove();
      position();
      if (document.activeElement === reasoningPicker) (menu.querySelector('[aria-checked="true"]') || menu.querySelector('button'))?.focus({ preventScroll: true });
    }, true);
  };
  modelPicker.onclick = () => {
    const provider = selectedAgent, name = names[provider], preference = modelPrefs.get(provider);
    if (preference.saving) return;
    return showPicker(modelPicker, copy(`可用的 ${name} 模型`, `Available ${name} models`), () => selectedAgent === provider, (menu, close, isClosed, position) => {
      menu.classList.add('nuts-model-picker');
      let options = [], state = document.createElement('p');
      const note = document.createElement('p');
      state.setAttribute('role', 'status');
      note.className = 'model-menu-note';
      note.textContent = copy('WorkBuddy 后台执行模型', 'WorkBuddy background execution models');
      const render = (status = '', retry = false) => {
        const focused = document.activeElement?.dataset.model;
        const restoreFocus = menu.contains(document.activeElement);
        options = ['', ...new Set((preference.catalog || []).map(model => model.id)
          .filter(id => id && (id !== 'auto' || provider !== 'workbuddy')))]
          .map(model => {
            const option = document.createElement('button');
            option.type = 'button';
            option.setAttribute('role', 'menuitemradio');
            option.setAttribute('aria-checked', String(model === preference.saved));
            option.dataset.model = model;
            option.textContent = modelLabel(provider, model);
            option.setAttribute('aria-label', option.textContent);
            option.dataset.tooltip = option.textContent;
            option.onclick = () => { close(true); void saveModel(provider, model); };
            return option;
          });
        menu.replaceChildren(...options);
        if (status) {
          state.textContent = status;
          menu.append(state);
        }
        if (retry) {
          const button = document.createElement('button');
          button.type = 'button';
          button.setAttribute('role', 'menuitem');
          button.textContent = copy('重试', 'Retry');
          button.dataset.tooltip = button.textContent;
          button.onclick = load;
          menu.append(button);
        }
        if (provider === 'workbuddy') menu.append(note);
        position();
        if (restoreFocus) (options.find(option => option.dataset.model === focused) || options[0]).focus({ preventScroll: true });
      };
      const load = async () => {
        render(copy('正在读取模型…', 'Reading models…'));
        try {
          await fetchCatalog(provider);
          if (!isClosed()) render(preference.catalog?.length ? '' : copy('当前没有返回可选模型。', 'No selectable models were returned.'), !preference.catalog?.length);
        } catch (error) {
          if (isClosed()) return;
          const detail = String(error);
          const message = detail.includes('WORKBUDDY_LOGIN_REQUIRED')
            ? copy('请先连接 WorkBuddy。', 'Connect WorkBuddy first.')
            : detail.includes('Agent is busy')
              ? copy('任务正在运行，空闲后可重试。', 'An Agent is busy. Retry when it is idle.')
              : copy('读取模型列表失败。', 'Could not read the model list.');
          render(message, true);
        }
      };
      if (preference.expires > Date.now()) render();
      else void load();
    }, true);
  };
  function paint(id) {
    const binding = bindings.get(id); if (!binding) return;
    const { button, status, issue, reassign } = binding, provider = currentProvider(id);
    const previous = providers.includes(issue.agent_provider) ? issue.agent_provider : defaultProvider();
    button.hidden = Boolean(issue.archived_at) || (issue.status !== 'open' && !provider);
    button.disabled = cancelling.has(id) || checking.has(id);
    if (provider || previous) { button.removeAttribute('aria-haspopup'); button.removeAttribute('aria-expanded'); }
    else { button.setAttribute('aria-haspopup', 'menu'); if (!button.hasAttribute('aria-expanded')) button.setAttribute('aria-expanded', 'false'); }
    if (provider) binding.reopen.hidden = true;
    setIcon(button, provider ? 'close' : 'send', provider ? copy(`取消 ${names[provider]} 任务`, `Cancel ${names[provider]} task`) : previous ? (issue.agent_provider ? copy(`继续交给 ${names[previous]}`, `Continue with ${names[previous]}`) : copy(`交给 ${names[previous]}`, `Assign to ${names[previous]}`)) : copy('派发任务', 'Assign task'));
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
  function invalidate(provider) {
    revisions.set(provider, (revisions.get(provider) || 0) + 1);
    requests.delete(provider);
    const preference = modelPrefs.get(provider);
    if (preference) {
      preference.catalog = null;
      preference.catalogRequest = null;
      preference.expires = 0;
      preference.prefetchAfter = 0;
    }
  }
  async function refresh(provider = selectedAgent) {
    paintConnection();
    if (provider === selectedAgent) void loadModelPreference(provider);
    if (!providers.includes(provider) || connecting === provider) return;
    if (requests.has(provider)) return requests.get(provider);
    const revision = revisions.get(provider) || 0;
    const request = Promise.resolve().then(async () => {
      try {
        const status = await invoke('nuts_agent_status', { provider });
        if ((revisions.get(provider) || 0) === revision) { statuses.set(provider, status); if (statusErrors.delete(provider)) messages.delete(provider); return status; }
      } catch (error) { if ((revisions.get(provider) || 0) === revision) { statusErrors.add(provider); messages.set(provider, errorText(error)); } }
      finally { if (requests.get(provider) === request) requests.delete(provider); paintConnection(); prefetchCatalog(provider); }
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
  async function dispatch(issue, provider, feedback) {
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
      feedback?.(attachment || message);
    } finally {
      running.delete(issue.id); cancelling.delete(issue.id); stages.delete(issue.id); paint(issue.id);
      await refreshIssues(); await refresh(provider);
    }
  }
  async function continueTask(issue) {
    const provider = providers.includes(issue.agent_provider) ? issue.agent_provider : defaultProvider();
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

  async function showPicker(button, label, available, populate, immediate = false) {
    if (pickerButton === button) { closePicker(true); return; }
    closePicker(); pickerButton = button;
    const menu = document.createElement('div'); menu.className = 'nuts-agent-picker'; menu.setAttribute('role', 'menu'); menu.addEventListener('contextmenu', event => event.preventDefault());
    menu.setAttribute('aria-label', label);
    button.setAttribute('aria-expanded', 'true');
    let closed = false;
    const close = (focus = false) => {
      if (closed) return; closed = true; if (pickerButton === button) pickerButton = null; menu.remove(); button.setAttribute('aria-expanded', 'false');
      document.removeEventListener('pointerdown', outside, true); document.removeEventListener('keydown', keydown, true);
      window.removeEventListener('resize', hide); window.removeEventListener('scroll', hide, true); window.removeEventListener('blur', hide);
      if (focus && button.isConnected) button.focus();
    };
    const hide = event => { if (event.target !== menu) close(); };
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
    const position = () => {
      if (!menu.isConnected) return;
      const rect = button.getBoundingClientRect(), size = menu.getBoundingClientRect();
      menu.style.left = `${Math.max(8, Math.min(innerWidth-size.width-8, rect.right-size.width))}px`;
      menu.style.top = `${rect.bottom+size.height+8<innerHeight ? rect.bottom+6 : Math.max(8, rect.top-size.height-6)}px`;
    };
    const mount = () => {
      if (closed || !button.isConnected || !button.getClientRects().length || button.hidden || !available()) return close();
      if (immediate) menu.style.minWidth = `${button.getBoundingClientRect().width}px`;
      document.body.append(menu);
      position();
      (menu.querySelector('[aria-checked="true"]') || menu.querySelector('button'))?.focus({ preventScroll: true });
    };
    const populated = populate(menu, close, () => closed, position);
    if (immediate) mount();
    await populated;
    if (!immediate) mount();
  }

  function chooseProvider(button, { available, select, automatic = false, disable }) {
    const label = automatic ? copy('选择自动派发 Agent', 'Choose an Agent for automatic dispatch') : copy('选择执行 Agent', 'Choose an execution Agent');
    return showPicker(button, label, available, async (menu, close, isClosed) => {
      await Promise.all(providers.map(provider => refresh(provider)));
      if (isClosed()) return;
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
    });
  }
  return {
    defaultProvider,
    showPicker,
    dispatch,
    async selectProvider(button, select, force = false, preferred = defaultProvider()) {
      const available = () => button.isConnected && !button.disabled;
      if (!force && providers.includes(preferred)) {
        const status = await refresh(preferred);
        if (!available()) return;
        if (status?.available && status.connected) return select(preferred);
      }
      return chooseProvider(button, { available, select });
    },
    providers: providers.map(value => ({ value, label: names[value] })),
    refresh,
    async connectedProviders() {
      const entries = await Promise.all(providers.map(async value => {
        try {
          const status = await invoke('nuts_agent_status', { provider: value });
          if (status?.available && status.connected) return { value, label: names[value], icon: `assets/agent-icons/${value}.png` };
        } catch { /* Other providers can still be used. */ }
      }));
      return entries.filter(Boolean);
    },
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
    selectAgent(id) { if (selectedAgent !== id) { if (pickerButton === modelPicker || pickerButton === reasoningPicker) closePicker(); selectedAgent = id; refresh(); } paintConnection(); },
    isRunning: id => Boolean(currentProvider(id)),
    bind(issue, button, status, reopen, reassign) {
      bindings.set(issue.id, { issue, button, status, reopen, reassign }); paint(issue.id);
      button.onclick = async () => {
        if (currentProvider(issue.id)) {
          cancelling.add(issue.id); stages.set(issue.id, 'cancelling'); paint(issue.id);
          try { await invoke('nuts_agent_cancel', { issueId: issue.id }); }
          catch (error) { cancelling.delete(issue.id); report(issue.id, errorText(error)); paint(issue.id); }
        } else if (providers.includes(issue.agent_provider) || defaultProvider()) await continueTask(issue);
        else await choose(issue, button);
      };
      if (reassign) reassign.onclick = () => choose(issue, reassign);
    },
  };
};
