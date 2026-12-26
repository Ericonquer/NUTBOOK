// Board and issue links share user edits. Layout is a local display preference.
window.NutbookNutsLinks = function ({
  invoke, copy, writeClipboardText, labelIcon, notify, report, readPreference, writePreference,
  current, cards, visible, onNoteSaved, reflow,
}) {
  const toggle = document.getElementById("nutsLinkLayout");
  const dialog = document.getElementById("nutsLinkDialog");
  const modes = ["small", "large", "text"];
  const names = () => [copy("小图", "Small"), copy("大图", "Large"), copy("纯文字", "Text")];
  const boardKey = () => "nutbook.nuts.linkLayout:" + current();
  const cardKey = id => "nutbook.nuts.linkOverride:" + id;
  function mode(key) {
    const value = readPreference(key);
    return modes.includes(value) ? value : "";
  }
  const boardMode = () => mode(boardKey()) || "small";
  // The thumbnails occupy the same side of the icon as on the actual card.
  const icons = {
    board: '<rect x="3" y="3.5" width="14" height="10" rx="1.5"/><path d="M10 13.5V17M6.5 17h7M6 7h3v3H6zM12 7h2M12 10h2"/>',
    small: '<path d="M3 6H7M3 10H7M3 14H5.5"/><rect x="9.5" y="5" width="7.5" height="10" rx="1.2"/><path d="m9.5 13 3-3.5 2 2 1-1 1.5 1.5"/>',
    large: '<rect x="3" y="3" width="14" height="10" rx="1.3"/><circle cx="13.5" cy="6" r="1.1" fill="currentColor" stroke="none"/><path d="m3.5 11.5 4.5-5 4 4 2-2 3 3M3 17H14"/>',
    text: '<path d="M3 5H17M3 10H17M3 15H13"/>',
  };
  const toast = document.getElementById("nutsLinkToast");
  let hideToast;
  function feedback(message) {
    if (!visible()) return notify(message);
    clearTimeout(hideToast);
    toast.textContent = message;
    toast.classList.add("open");
    hideToast = setTimeout(() => toast.classList.remove("open"), 1200);
  }
  const layoutIcon = value => `<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round" stroke-linecap="round" aria-hidden="true">${icons[value || "board"]}</svg>`;
  function toolbar() {
    const index = modes.indexOf(boardMode());
    const now = names()[index], next = names()[(index + 1) % 3];
    toggle.innerHTML = layoutIcon(modes[index]);
    labelIcon(toggle, copy(`链接布局：${now}，点击切换为${next}`, `Link layout: ${now}. Switch to ${next}`));
  }
  toggle.onclick = () => {
    const key = boardKey(), previous = boardMode();
    writePreference(key, modes[(modes.indexOf(previous) + 1) % 3]);
    toolbar();
    reflow();
    feedback(copy("链接布局：", "Link layout: ") + names()[modes.indexOf(boardMode())]);
  };

  const pending = new Map();
  const attempted = new Set();
  const queue = new Map();
  const host = card => {
    try { return new URL(card.url || card.body).hostname; } catch { return card.title; }
  };
  function refresh(card, manual = false) {
    if (pending.has(card.id)) return pending.get(card.id);
    const queued = queue.get(card.id);
    queue.delete(card.id);
    attempted.add(card.id);
    if (manual) feedback(copy("正在刷新链接预览…", "Refreshing link preview…"));
    const task = invoke("nuts_refresh_link_preview", { cardId: card.id })
      .catch(() => null)
      .then(result => {
        pending.delete(card.id);
        const live = cards.get(card.id);
        if (result) {
          for (const target of new Set([card, live].filter(Boolean))) {
            Object.assign(target, result, { preview_ready: true });
            target.title = target.custom_title || result.page_title || target.title;
          }
        }
        if (live && visible()) reflow(live);
        if (manual) feedback(result ? copy("预览已更新", "Preview refreshed")
          : copy("无法获取预览，已保留原内容", "Preview unavailable. Existing content kept."));
        return result;
      }).finally(pump);
    pending.set(card.id, task);
    queued?.resolve(task);
    return task;
  }
  function pump() {
    while (pending.size < 2 && queue.size) {
      const { card } = queue.values().next().value;
      refresh(card).catch(report);
    }
  }
  function enqueue(card) {
    if (pending.has(card.id)) return pending.get(card.id);
    if (card.preview_ready || attempted.has(card.id)) return null;
    if (queue.has(card.id)) return queue.get(card.id).promise;
    let resolve;
    const promise = new Promise(done => { resolve = done; });
    queue.set(card.id, { card, promise, resolve });
    pump();
    return promise;
  }
  function scan() {
    toolbar();
    for (const card of cards.values()) if (card.kind === "link") enqueue(card);
  }
  function cover(card) {
    const image = new Image();
    image.alt = "";
    image.draggable = false;
    image.className = "nuts-link-cover";
    image.src = card.preview_image;
    return image;
  }
  function localizeCard(card) {
    const node = card.node;
    for (const button of node.querySelectorAll(".nuts-link-actions button")) {
      const label = button.dataset.action === "retry"
        ? copy("重新获取链接预览", "Reload link preview")
        : copy("编辑链接信息", "Edit link");
      labelIcon(button, label);
    }
    const loading = node.querySelector(".nuts-card-copy.is-loading");
    if (loading) loading.textContent = copy("正在获取预览…", "Loading preview…");
    node.setAttribute("aria-label", [card.title, card.issue_title, host(card), card.link_note || card.description,
      copy("按回车编辑链接信息", "Press Enter to edit link")].filter(Boolean).join(" · "));
  }

  function paint(card) {
    const node = card.node;
    const layout = mode(cardKey(card.id)) || boardMode();
    const caption = node.querySelector(".nuts-card-caption");
    const title = node.querySelector(".nuts-card-title");
    const body = node.querySelector(".nuts-card-copy");
    const focused = caption.contains(document.activeElement) ? document.activeElement.dataset.action : null;
    caption.querySelector(".nuts-link-actions")?.remove();
    caption.lastElementChild.textContent = host(card);
    caption.lastElementChild.classList.add("nuts-link-host");
    title.textContent = card.title;
    body.classList.toggle("has-note", Boolean(card.link_note));
    const waiting = !card.preview_ready && (!attempted.has(card.id) || pending.has(card.id));
    body.classList.toggle("is-loading", waiting && !card.link_note && !card.description);
    body.textContent = card.link_note || card.description || "";
    node.querySelector("img.nuts-link-cover")?.remove();
    node.dataset.layout = card.preview_image ? layout : "text";
    if (card.preview_image && layout !== "text") node.prepend(cover(card));
    node.title = [card.title, card.link_note || card.description, card.url].filter(Boolean).join("\n");
    node.classList.toggle("is-grouped", Boolean(card.issue_id));
    const actions = document.createElement("span");
    actions.className = "nuts-link-actions";
    actions.title = ""; // Stop the card URL tooltip from reaching the icon buttons.
    caption.append(actions);
    const action = (name, path, run) => {
      const button = document.createElement("button");
      button.type = "button";
      button.className = "nuts-tool-icon nuts-link-" + name;
      button.dataset.action = name;
      button.innerHTML = `<svg viewBox="0 0 18 18" width="15" height="15" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round" stroke-linecap="round" aria-hidden="true"><path d="${path}"/></svg>`;
      button.onpointerdown = button.ondblclick = event => event.stopPropagation();
      button.onclick = event => { event.stopPropagation(); run(); };
      actions.append(button);
    };
    if (!waiting && !card.description && !card.link_note) {
      action("retry", "M15 7a6 6 0 1 0 0 5M15 2v5h-5",
        () => refresh(card, true));
    }
    action("more", "M3 9h.6M8.7 9h.6M14.4 9h.6",
      () => edit(card, current(), card.issue_id));
    localizeCard(card);
    if (focused) (actions.querySelector(`[data-action="${focused}"]`) || actions.lastElementChild).focus({ preventScroll: true });
    node.onkeydown = event => {
      if (event.target !== node) return;
      if (event.key === " ") {
        event.preventDefault();
        if (!event.repeat) node.click();
      }
      if (event.key === "Enter") {
        event.preventDefault();
        edit(card, current(), card.issue_id);
      }
    };
    card.height = node.offsetHeight;
  }

  function edit(card, boardId, issueId, layoutOnly = false, afterSave) {
    if (dialog.open) return;
    const find = selector => dialog.querySelector(selector);
    const fields = find(".nuts-link-fields");
    const options = find(".nuts-link-options");
    const title = find("input"), note = find("textarea"), status = find('[role="status"]');
    const cancel = find(".button-secondary"), save = find(".button-primary");
    const heading = copy("卡片布局", "Card layout");
    find("h2").textContent = layoutOnly ? heading : copy("编辑链接信息", "Edit link");
    fields.hidden = layoutOnly;
    fields.querySelector("small").textContent = card.url || card.body;
    fields.querySelector("label span").textContent = copy("标题", "Title");
    fields.querySelector("label + label span").textContent = copy("我的说明 · 下次领取时提供给 Agent", "My note · Included in the next agent claim");
    fields.lastElementChild.textContent = card.description ? copy("网页摘要：", "Page summary: ") + card.description : "";
    title.value = card.custom_title || "";
    title.placeholder = card.page_title || host(card);
    title.title = copy("清空自定义标题后恢复网页标题", "Clear to use the webpage title");
    note.value = card.link_note || "";
    note.placeholder = copy("为什么保存这条链接？", "Why save this link?");
    const expected_title = title.value, expected_note = note.value;
    status.textContent = "";
    options.replaceChildren();
    options.setAttribute("aria-label", heading);
    let choice = mode(cardKey(card.id)) || "";
    const original = choice;
    const select = value => {
      choice = value;
      for (const b of options.children) b.setAttribute("aria-pressed", String(b.value === choice));
    };
    for (const [index, label] of [copy("跟随白板", "Use board"), ...names()].entries()) {
      const b = document.createElement("button");
      b.type = "button";
      b.value = modes[index - 1] || "";
      b.className = "nuts-tool-icon";
      b.innerHTML = layoutIcon(b.value);
      labelIcon(b, label);
      b.onclick = () => select(b.value);
      options.append(b);
    }
    select(choice);
    cancel.textContent = cancel.title = copy("取消", "Cancel");
    save.textContent = save.title = copy("保存", "Save");
    cancel.onclick = () => dialog.close();
    dialog.oncancel = event => { if (save.disabled) event.preventDefault(); };
    const busy = value => {
      for (const el of dialog.querySelectorAll("button,input,textarea")) el.disabled = value;
    };
    find("form").onsubmit = async event => {
      event.preventDefault();
      if (save.disabled) return;
      const changed = !layoutOnly && (title.value !== expected_title || note.value !== expected_note);
      const edit = { title: title.value.trim(), note: note.value.trim(), expected_title, expected_note };
      busy(true);
      try {
        if (changed) await invoke("nuts_edit_link", { cardId: card.id, boardId, issueId, edit });
      } catch (error) {
        status.textContent = String(error).includes("NUT_LINK_CHANGED")
          ? copy("链接已变更，请复制说明后重新打开。", "Link changed. Copy your note and reopen.") : String(error);
        return;
      } finally { busy(false); }
      if (choice !== original) writePreference(cardKey(card.id), choice);
      if (changed) {
        for (const target of new Set([card, cards.get(card.id)].filter(Boolean))) {
          target.custom_title = edit.title;
          target.link_note = edit.note;
          target.title = edit.title || target.page_title || host(target);
        }
      }
      dialog.close();
      if (visible() && boardId === current() && cards.has(card.id)) reflow(cards.get(card.id));
      afterSave?.();
      if (changed && issueId) onNoteSaved().catch(report);
    };
    dialog.showModal();
    (layoutOnly ? options.querySelector('[aria-pressed="true"]') : note).focus();
  }

  function issueButton(card, boardId, issueId, file, setIcon) {
    const button = document.createElement("button");
    button.type = "button";
    setIcon(button, "revise", copy("编辑链接信息", "Edit link"));
    const icon = file.firstElementChild;
    const draw = () => {
      file.title = card.body;
      file.querySelector("strong").textContent = card.title;
      file.querySelector("small").textContent = card.link_note || card.description || host(card);
      const layout = mode(cardKey(card.id)) || mode("nutbook.nuts.linkLayout:" + boardId);
      file.firstElementChild.replaceWith(card.preview_image && layout !== "text" ? cover(card) : icon);
    };
    draw();
    button.dataset.nutsLinkEdit = "";
    button.onclick = () => edit(card, boardId, issueId, false, draw);
    button.runLinkAction = async name => {
      if (name === "nuts-edit-link") return button.click();
      if (name === "nuts-refresh-link") { await refresh(card, true); draw(); return; }
      return action(name, card);
    };
    if (!card.preview_ready) {
      const apply = result => {
        if (!result || !file.isConnected) return;
        Object.assign(card, result, { title: card.custom_title || result.page_title || card.title });
        draw();
      };
      enqueue(card)?.then(apply).catch(report);
    }
    return button;
  }
  async function action(name, card) {
    if (card?.kind !== "link") return;
    if (name === "nuts-open-link") return invoke("open_external_url_command", { payload: { url: card.url || card.body } });
    if (name === "nuts-copy-link") {
      await writeClipboardText(card.url || card.body);
      feedback(copy("已复制链接", "Link copied"));
    }
    if (name === "nuts-refresh-link") return refresh(card, true);
    if (name === "nuts-edit-link" || name === "nuts-link-layout") edit(card, current(), card.issue_id, name === "nuts-link-layout");
  }
  return { paint, scan, toolbar, localizeCard, action, issueButton };
};
