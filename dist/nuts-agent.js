window.createNutsAgent = function ({ invoke, listen, copy, refreshIssues, report, setIcon }) {
  const running = new Set();
  const cancelling = new Set();
  const stages = new Map();
  const bindings = new Map();
  let connecting = false;
  let subscribed;
  const feedback = document.getElementById("nutsAgentConnectionStatus");
  const connect = document.getElementById("nutsAgentConnect");
  const title = document.getElementById("nutsAgentConnectionTitle");
  const description = document.getElementById("nutsAgentConnectionDescription");
  const stageText = stage => ({
    starting: copy("正在启动 WorkBuddy…", "Starting WorkBuddy…"),
    login: copy("请在浏览器完成 WorkBuddy 登录", "Complete WorkBuddy login in your browser"),
    claimed: copy("已交给 WorkBuddy", "Assigned to WorkBuddy"),
    working: copy("WorkBuddy 正在处理…", "WorkBuddy is working…"),
    draft_written: copy("稿件已写入，正在核对…", "Draft written. Verifying…"),
    cancelling: copy("正在取消…", "Cancelling…"),
    permission_denied: copy("所需操作超出本轮素材权限", "An operation exceeded this task’s file permissions"),
  })[stage] || "";
  function connectIcon() {
    const label = connecting ? copy("取消连接", "Cancel connection") : copy("连接 WorkBuddy", "Connect WorkBuddy");
    connect.setAttribute("aria-label", label); connect.dataset.tooltip = label;
    connect.innerHTML = `<svg viewBox="0 0 20 20" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">${connecting ? '<path d="m5 5 10 10M15 5 5 15"/>' : '<path d="m8 6 2-2a4 4 0 0 1 6 6l-2 2M6 8l-2 2a4 4 0 0 0 6 6l2-2M7 13l6-6"/>'}</svg>`;
  }
  function paint(id) {
    const binding = bindings.get(id);
    if (!binding) return;
    const { button, status, issue } = binding;
    button.hidden = Boolean(issue.archived_at) || (issue.status !== "open" && !running.has(id));
    button.disabled = cancelling.has(id);
    if (running.has(id)) binding.reopen.hidden = true;
    setIcon(button, running.has(id) ? "close" : "send", running.has(id)
      ? copy("取消 WorkBuddy 任务", "Cancel WorkBuddy task") : copy("交给 WorkBuddy", "Assign to WorkBuddy"));
    if (running.has(id)) status.textContent = stageText(stages.get(id)) || stageText("working");
  }
  async function subscribe() {
    if (!subscribed) subscribed = listen("nuts-agent-progress", ({ payload }) => {
      const id = payload.issue_id;
      if (id === "connect" ? !connecting : !running.has(id)) return;
      if (payload.event.type !== "stage") return;
      stages.set(id, payload.event.stage);
      if (id === "connect") feedback.textContent = stageText(payload.event.stage);
      else paint(id);
    }).catch(error => { subscribed = null; throw error; });
    await subscribed;
  }
  async function refresh() {
    title.textContent = copy("议题执行 · WorkBuddy", "Issue execution · WorkBuddy");
    description.textContent = copy("复用已安装的 WorkBuddy，首次连接需在官方网页登录。根据议题素材生成 Markdown，暂不联网检索。", "Use your installed WorkBuddy and sign in on its official website once. Draft Markdown from issue materials; web research is not yet available.");
    connectIcon();
    if (connecting) return;
    try {
      const status = await invoke("nuts_agent_status");
      feedback.textContent = !status.available ? copy("未检测到可用的 WorkBuddy 执行组件（当前支持 macOS）", "WorkBuddy execution components not found (currently macOS)")
        : status.connected ? copy("已连接；议题开放后可交给 WorkBuddy", "Connected. Open an issue to assign it to WorkBuddy")
          : copy("尚未连接", "Not connected");
      connect.disabled = !status.available;
    } catch (error) { feedback.textContent = String(error); }
  }
  connect.onclick = async () => {
    if (connecting) {
      try { await invoke("nuts_agent_cancel", { issueId: "connect" }); }
      catch (error) { feedback.textContent = String(error); }
      return;
    }
    connecting = true; connectIcon();
    feedback.textContent = stageText("starting");
    try { await subscribe(); await invoke("nuts_agent_connect"); connecting = false; await refresh(); }
    catch (error) { feedback.textContent = String(error); }
    finally { connecting = false; connectIcon(); }
  };
  return {
    refresh,
    isRunning: id => running.has(id),
    bind(issue, button, status, reopen) {
      bindings.set(issue.id, { issue, button, status, reopen }); paint(issue.id);
      button.onclick = async () => {
        if (running.has(issue.id)) {
          cancelling.add(issue.id); stages.set(issue.id, "cancelling"); paint(issue.id);
          try { await invoke("nuts_agent_cancel", { issueId: issue.id }); }
          catch (error) { cancelling.delete(issue.id); report(issue.id, String(error)); paint(issue.id); }
          return;
        }
        running.add(issue.id); stages.set(issue.id, "starting"); paint(issue.id);
        report(issue.id, "");
        try {
          await subscribe();
          const version = await invoke("nuts_agent_dispatch", { issueId: issue.id });
          report(issue.id, copy(`WorkBuddy 已交回第 ${version} 版，请审阅。`, `WorkBuddy returned version ${version}. Review the draft.`));
        } catch (error) {
          const detail = String(error).replace(/^Error:\s*/, "");
          const message = cancelling.has(issue.id) ? copy("已取消，可重新派发。", "Cancelled. You can assign it again.")
            : detail.includes("WORKBUDDY_LOGIN_REQUIRED") ? copy("请先到设置 → 产物接入连接 WorkBuddy，再重试。", "Connect WorkBuddy in Settings → Artifact Access, then retry.")
              : detail.includes("WORKBUDDY_SESSION_WORKSPACE_MISSING") ? copy("会话目录不可用，已有稿件已保留。", "The session folder is unavailable. Existing drafts are preserved.")
                : detail.includes("ENOENT") ? copy("本轮文件路径不可用，请重新派发。", "A task file is unavailable. Assign the task again.")
                  : detail.includes("stopped or the task was cancelled") ? copy("任务已中断，可重新派发。", "Task interrupted. You can assign it again.")
                    : detail.includes("did not complete the draft") ? copy("本轮未完成，请重新派发。", "This run did not finish. Assign it again.") : detail;
          report(issue.id, message, detail);
        } finally {
          running.delete(issue.id); cancelling.delete(issue.id); stages.delete(issue.id); paint(issue.id);
          await refreshIssues();
        }
      };
    },
  };
};
