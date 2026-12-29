window.openNutbookNutsReview = async function ({ invoke, copy, markdownToHtml, openExternalMarkdownLink, wireExport, issueId, version, markdown, canEdit, pointerOpened, onQueued, openVersion, issueState, documentView }) {
  const dialog = document.getElementById("nutsReviewDialog");
  if (!documentView && dialog.open) return;
  if (!documentView) dialog.nutsReviewCleanup?.();
  const [header, layout, templateFooter] = dialog.children;
  const [title, close] = header.children;
  const article = documentView?.article ?? layout.children[0];
  const sidebar = documentView ? layout.children[1].cloneNode(true) : layout.children[1];
  const footer = documentView ? templateFooter.cloneNode(true) : templateFooter;
  const [tools, notice, commentsPane] = sidebar.children;
  const [select, whole, exportButton] = tools.children;
  const [list, form, hint] = commentsPane.children;
  const [selectionLabel, input, add, cancel] = form.children;
  const [feedback, submit] = footer.children;
  const [status, exportFeedback] = feedback.children;
  notice.replaceChildren();
  notice.hidden = true;
  exportFeedback.textContent = "";
  if (documentView) {
    exportButton.hidden = true;
    sidebar.className = "document-revision-pane nuts-document-review-pane";
    sidebar.setAttribute("data-i18n-skip", "");
    sidebar.setAttribute("aria-label", copy("审阅意见", "Review comments"));
    const paneHeader = document.createElement("header");
    paneHeader.className = "review-toolbar";
    tools.classList.add("review-sidebar-tools");
    paneHeader.append(tools);
    sidebar.prepend(paneHeader);
    sidebar.append(footer);
    documentView.parent.append(sidebar);
  } else wireExport(exportButton, exportFeedback, issueId, version, false);
  const data = { issueId, version };
  const key = `nuts-review:${issueId}:${version}`;
  const composerKey = key + ":composer";
  let comments = [];
  let localDraft = false;
  let saved = [];
  let anchor;
  let editingIndex = null;
  let loading = true;
  let active = true;
  let sending = false;
  let issue = issueState && { ...issueState };
  let timer;
  const editable = () => issue ? issue.status === "review" && issue.latest_version === version && !issue.archived_at : canEdit;
  const colors = window.NutbookReviewColors;
  const floatingToolbar = documentView ? document.createElement("div") : null;
  let selecting = false;
  if (floatingToolbar) {
    floatingToolbar.className = "markdown-format-toolbar nuts-review-selection-toolbar";
    floatingToolbar.hidden = true;
    floatingToolbar.setAttribute("data-i18n-skip", "");
    const star = colors.iconControl(document.createElement("button"), "star", copy("AI 标注修订", "AI revision annotations"));
    star.type = "button";
    star.setAttribute("data-revision-annotation", "");
    star.dataset.reviewTooltipPlacement = "above";
    star.onpointerdown = event => event.preventDefault();
    star.onclick = () => {
      const selected = currentAnchor();
      if (selected) edit(selected);
    };
    floatingToolbar.append(star);
    document.body.append(floatingToolbar);
  }
  let colorIndex = null;
  let defaultColor = "yellow";
  tools.querySelector(".review-color-picker")?.remove();
  const palette = colors.picker(copy, () => {
    const note = [...saved, ...comments][colorIndex];
    return { color: note?.color ?? defaultColor, disabled: !editable() || sending || (colorIndex !== null && colorIndex < saved.length),
      label: note ? copy(`更改第 ${colorIndex + 1} 条颜色`, `Change color of comment ${colorIndex + 1}`) : undefined };
  }, color => {
    const note = comments[colorIndex - saved.length];
    if (colorIndex !== null && note) { note.color = color; persist(); }
    else defaultColor = color;
    colorIndex = null;
    render();
  });
  palette.element.querySelector(".review-palette-trigger").addEventListener("click", () => {
    colorIndex = null;
    palette.sync();
  }, true);
  tools.append(palette.element);


  function renderNotice() {
    notice.replaceChildren();
    notice.hidden = true;
    if (issue?.latest_version > version) {
      notice.hidden = false;
      notice.append(document.createTextNode(copy("新版已返回", "The new version is ready")));
      if (openVersion) {
        const next = document.createElement("button");
        next.type = "button";
        set(next, "打开新版", "Open new version");
        next.onclick = () => openVersion(issue.latest_version);
        notice.append(next);
      }
    } else if (issue?.latest_version === version && ["open", "claimed"].includes(issue.status) && !issue.archived_at) {
      notice.hidden = false;
      notice.textContent = issue.status === "open"
        ? copy("本轮意见已提交，等待 Agent 领取。新版返回后，可以继续添加意见。", "Comments submitted. Waiting for an Agent to claim the revision. You can add comments after the new version returns.")
        : copy("Agent 正在根据本轮意见修订。新版返回后，可以继续添加意见。", "The Agent is working on this round. You can add comments after the new version returns.");
    }
  }

  async function refreshIssue() {
    try {
      const latest = (await invoke("nuts_list")).find(entry => entry.id === issueId);
      if (!active || !latest || sending) return;
      if (latest.status === issue?.status && latest.latest_version === issue?.latest_version && latest.result_version === issue?.result_version && latest.archived_at === issue?.archived_at) return;
      issue = { ...latest };
      if (!editable()) form.hidden = true;
      await loadComments();
      if (!active) return;
      render();
      syncSelection();
    } catch (error) {
      if (active) status.textContent = String(error);
    }
  }
  const selection = () => document.getSelection();
  const set = (element, zh, en) => {
    element.textContent = copy(zh, en);
    if (element.tagName === "BUTTON") element.title = element.textContent;
  };

  function iconButton(button, icon, zh, en) {
    colors.iconControl(button, icon, copy(zh, en));
  }

  function focusComment(index) {
    const row = list.children[index];
    if (!row) return;
    list.querySelector("[aria-current]")?.removeAttribute("aria-current");
    row.setAttribute("aria-current", "true");
    row.scrollIntoView({ block: "nearest" });
    row.focus({ preventScroll: true });
  }

  function positionMarkers() {
    article.querySelectorAll(".nuts-review-marker").forEach(marker => marker.remove());
    const bounds = article.getBoundingClientRect();
    const positions = [...saved, ...comments].flatMap((comment, index) => {
      const rect = findRange(comment)?.getClientRects()[0];
      return rect ? [{ index, top: rect.top - bounds.top + article.scrollTop }] : [];
    }).sort((a, b) => a.top - b.top || a.index - b.index);
    let nextTop = 0;
    for (const { index, top } of positions) {
      const marker = document.createElement("button");
      marker.type = "button";
      marker.className = "nuts-review-marker";
      marker.dataset.number = String(index + 1);
      marker.style.setProperty("--review-fill", colors.fill([...saved, ...comments][index].color));
      colors.labelControl(marker, copy(`定位批注 ${index + 1}`, `Go to comment ${index + 1}`));
      const markerTop = Math.max(top, nextTop);
      marker.style.top = `${markerTop}px`;
      nextTop = markerTop + 23;
      marker.onclick = () => focusComment(index);
      article.append(marker);
    }
  }

  function persist() {
    localDraft = true;
    try { localStorage.setItem(key, JSON.stringify(comments)); } catch {}
  }

  async function loadComments() {
    const history = await invoke("nuts_review_history", data);
    if (!active) return;
    if (editable() && history.length) {
      // A withdrawn round can be revised and queued again against the same draft.
      if (!localDraft) {
        comments = history;
        persist();
      }
      saved = [];
    } else {
      saved = history;
    }
  }

  function currentAnchor() {
    const selected = selection();
    if (!selected?.rangeCount || selected.isCollapsed) return;
    const range = selected.getRangeAt(0);
    if (!article.contains(range.startContainer) || !article.contains(range.endContainer)) return;
    const prefix = document.createRange();
    prefix.selectNodeContents(article);
    prefix.setEnd(range.startContainer, range.startOffset);
    const start = prefix.toString().length;
    const quote = range.toString();
    if (!quote.trim() || [...quote].length > 2000) return;
    return { start, end: start + quote.length, quote };
  }

  function findRange(comment) {
    if (!comment.quote || article.textContent.slice(comment.start, comment.end) !== comment.quote) return;
    const walker = document.createTreeWalker(article, NodeFilter.SHOW_TEXT);
    const range = document.createRange();
    let offset = 0;
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      const end = offset + node.length;
      if (comment.start >= offset && comment.start < end) range.setStart(node, comment.start - offset);
      if (comment.end > offset && comment.end <= end) {
        range.setEnd(node, comment.end - offset);
        return range;
      }
      offset = end;
    }
  }

  function locate(comment) {
    const range = findRange(comment);
    if (!range) return;
    range.startContainer.parentElement.scrollIntoView({ block: "center" });
    selection()?.removeAllRanges();
  }

  function render() {
    colors.hideTooltip();
    if (documentView) list.after(form);
    list.replaceChildren();
    const ranges = Object.fromEntries(Object.keys(colors.palette).map(color => [color, []]));
    for (const [index, comment] of [...saved, ...comments].entries()) {
      const row = document.createElement("div");
      row.className = "nuts-review-comment review-comment-card";
      row.tabIndex = -1;
      const quote = document.createElement(comment.quote ? "button" : "div");
      if (comment.quote) {
        quote.type = "button";
        quote.className = "button";
        quote.onclick = () => { focusComment(index); locate(comment); };
        const range = findRange(comment);
        if (range) ranges[colors.key(comment.color)].push(range);
      }
      colors.cardHeading(quote, index + 1, comment.color, comment.quote || copy("整篇意见", "Whole document"));
      row.append(quote);
      const draftIndex = index - saved.length;
      if (documentView && !form.hidden && draftIndex >= 0 && draftIndex === editingIndex) {
        row.append(form);
      } else {
        const body = document.createElement("p");
        body.textContent = comment.text;
        row.append(body);
      }
      if (editable() && form.hidden && draftIndex >= 0) {
        row.append(colors.noteActions(copy, {
          edit: () => edit(comment, draftIndex, comment.text),
          color() {
            colorIndex = index;
            palette.open();
          },
          remove() {
            comments.splice(draftIndex, 1);
            persist();
            render();
          }
        }));
      }
      list.append(row);
    }
    if (!form.hidden && documentView) {
      colors.cardHeading(selectionLabel, saved.length + (editingIndex ?? comments.length) + 1, defaultColor,
        anchor?.quote || copy("整篇意见", "Whole document"));
    }
    if (!form.hidden && anchor?.quote) {
      const pending = findRange(anchor);
      if (pending) ranges[colors.key(defaultColor)].push(pending);
    }
    if (globalThis.Highlight && CSS.highlights) for (const [color, anchors] of Object.entries(ranges)) CSS.highlights.set("nuts-review-" + color, new Highlight(...anchors));
    positionMarkers();
    select.hidden = !editable();
    whole.hidden = submit.hidden = !editable();
    hint.hidden = !editable() || (Boolean(documentView) && (Boolean(list.childElementCount) || !form.hidden));
    syncSelection();
    add.disabled = !editable() || sending || !input.value.trim();
    whole.disabled = loading || sending || !editable() || !form.hidden;
    submit.disabled = loading || sending || !editable() || !comments.length || !form.hidden;
    palette.sync();
    renderNotice();
    if (documentView && issue) window.renderNutsReviewActions?.({
      issue, version, footer, list, status, submit, pending: comments.length,
      busy: loading || sending || !form.hidden, refresh: refreshIssue
    });
  }

  function edit(value, index = null, draft = "") {
    if (!editable() || loading || sending) return;
    anchor = value;
    editingIndex = index;
    input.value = draft;
    palette.sync();
    whole.disabled = true;
    select.disabled = true;
    selectionLabel.textContent = anchor?.quote || copy("整篇意见", "Whole draft");
    form.hidden = false;
    render();
    input.focus();
  }

  function syncSelection() {
    const selected = currentAnchor();
    select.disabled = !editable() || !selected || loading || sending || !form.hidden;
    if (!floatingToolbar) return;
    const visible = !select.disabled && !selecting;
    floatingToolbar.hidden = !visible;
    if (!visible) return;
    const range = selection().getRangeAt(0);
    const end = range.cloneRange();
    end.collapse(false);
    const caret = end.getBoundingClientRect();
    const rect = caret.height ? caret : [...range.getClientRects()].findLast(fragment => fragment.height);
    if (!rect) { floatingToolbar.hidden = true; return; }
    const viewport = article.closest(".viewer-body")?.getBoundingClientRect() ?? article.getBoundingClientRect();
    if (rect.bottom <= viewport.top || rect.top >= viewport.bottom) {
      floatingToolbar.hidden = true;
      return;
    }
    const width = floatingToolbar.offsetWidth;
    const height = floatingToolbar.offsetHeight;
    const minLeft = Math.max(8, viewport.left + 8);
    const maxLeft = Math.min(window.innerWidth, viewport.right) - width - 8;
    const endElement = range.endContainer.parentElement ?? article;
    const rtl = getComputedStyle(endElement).direction === "rtl";
    const endX = rtl ? rect.left : rect.right;
    floatingToolbar.style.left = Math.max(minLeft, Math.min(endX - width / 2, maxLeft)) + "px";
    floatingToolbar.style.top = (rect.top - height - 8 >= viewport.top
      ? rect.top - height - 8 : Math.min(rect.bottom + 8, viewport.bottom - height - 8)) + "px";
  }

  try {
    const raw = localStorage.getItem(key);
    if (raw !== null) {
      comments = JSON.parse(raw);
      localDraft = true;
    }
  } catch {}
  title.textContent = copy(`审阅 · 第 ${version} 版`, `Review · Version ${version}`);
  const images = renderReviewMarkdown();
  for (const paragraph of article.querySelectorAll("p")) {
    if (/^<!-- \/?nuts-review-references -->$/.test(paragraph.textContent.trim())) paragraph.hidden = true;
  }
  article.scrollTop = commentsPane.scrollTop = 0;
  list.replaceChildren();
  form.hidden = true;
  input.value = "";
  input.placeholder = copy("写下修订意见", "Describe the revision");
  iconButton(close, "close", "返回议题", "Back to issue");
  iconButton(select, "selection", "批注选中文本", "Comment on selection");
  iconButton(whole, "whole", "整篇意见", "Whole-draft comment");
  set(add, "保存标注", "Save annotation");
  set(cancel, "取消", "Cancel");
  if (documentView) {
    form.classList.add("review-comment-card");
    add.classList.add("button", "button-primary");
    submit.classList.add("button", "button-primary");
    cancel.classList.add("button");
    const actions = document.createElement("div");
    actions.className = "revision-row-actions";
    actions.append(cancel, add);
    form.append(actions);
  }
  input.setAttribute("aria-label", copy("修改意见", "Review comment"));
  set(submit, "提交并开放修订", "Submit and open revision");
  if (documentView) set(hint, "划选正文，再点批注图标。", "Select text, then click the comment icon.");
  else set(hint, "如果正在与 Agent 对话，也可以直接说明怎么改，请它把新版提交回此议题。", "You can also ask the agent in chat to revise and submit a new draft to this issue.");
  set(status, "正在读取批注…", "Loading comments…");
  select.hidden = !canEdit;
  whole.hidden = submit.hidden = hint.hidden = !canEdit;
  select.disabled = whole.disabled = submit.disabled = true;
  if (!documentView) {
    close.onclick = () => { if (!sending && !exportButton.disabled) dialog.close(); };
    dialog.oncancel = event => { if (sending || exportButton.disabled) event.preventDefault(); };
  }
  const beginSelection = event => {
    if (event.button !== 0 || event.target.closest("button,a")) return;
    selecting = true;
    syncSelection();
  };
  const endSelection = () => {
    if (!selecting) return;
    selecting = false;
    syncSelection();
  };
  const cleanup = () => {
    if (!active) return;
    active = false;
    colors.hideTooltip();
    clearInterval(timer);
    document.removeEventListener("selectionchange", syncSelection);
    if (floatingToolbar) {
      article.removeEventListener("pointerdown", beginSelection);
      document.removeEventListener("pointerup", endSelection);
      document.removeEventListener("pointercancel", endSelection);
      window.removeEventListener("scroll", syncSelection, true);
      window.removeEventListener("resize", syncSelection);
      floatingToolbar.remove();
    }
    for (const color of Object.keys(colors.palette)) CSS.highlights?.delete("nuts-review-" + color);
    palette.element.remove();
    if (documentView) sidebar.remove();
    resizeObserver.disconnect();
    if (pointerOpened && document.activeElement?.closest(".nuts-draft, .nuts-review-action")) {
      document.activeElement.blur();
    }
  };
  if (documentView) documentView.cleanup(cleanup);
  else {
    dialog.nutsReviewCleanup = cleanup;
    dialog.onclose = () => { if (!dialog.open) dialog.nutsReviewCleanup(); };
  }
  document.addEventListener("selectionchange", syncSelection);
  if (floatingToolbar) {
    article.addEventListener("pointerdown", beginSelection);
    document.addEventListener("pointerup", endSelection);
    document.addEventListener("pointercancel", endSelection);
    window.addEventListener("scroll", syncSelection, true);
    window.addEventListener("resize", syncSelection);
  }
  article.onclick = event => {
    if (!selection()?.isCollapsed || event.target.closest("a, button")) return;
    const caret = document.caretRangeFromPoint?.(event.clientX, event.clientY);
    if (!caret || !article.contains(caret.startContainer)) return;
    const prefix = document.createRange();
    prefix.selectNodeContents(article);
    prefix.setEnd(caret.startContainer, caret.startOffset);
    const offset = prefix.toString().length;
    const index = [...saved, ...comments].findIndex(comment =>
      comment.quote && offset >= comment.start && offset < comment.end && findRange(comment));
    if (index < 0) return;
    focusComment(index);
  };
  select.onpointerdown = event => event.preventDefault();
  select.onclick = () => {
    const selected = currentAnchor();
    if (selected) edit(selected);
  };
  whole.onclick = () => edit(undefined);
  input.oninput = () => {
    add.disabled = !input.value.trim();
    if (input.value.trim()) localStorage.setItem(composerKey, JSON.stringify({ anchor, editingIndex, text: input.value }));
    else localStorage.removeItem(composerKey);
  };
  cancel.onclick = () => {
    localStorage.removeItem(composerKey);
    form.hidden = true;
    input.value = "";
    editingIndex = null;
    whole.disabled = false;
    render();
    syncSelection();
    whole.focus();
  };
  form.onsubmit = event => {
    event.preventDefault();
    const text = input.value.trim();
    if (!editable() || sending || !text || (editingIndex === null && comments.length >= 100)) return;
    localStorage.removeItem(composerKey);
    if (editingIndex !== null && comments[editingIndex]) comments[editingIndex].text = text;
    else comments.push({ start: null, end: null, quote: null, ...anchor, text, color: defaultColor });
    editingIndex = null;
    persist();
    input.value = "";
    form.hidden = true;
    whole.disabled = false;
    render();
    syncSelection();
  };
  submit.onclick = async () => {
    if (!editable() || sending || !comments.length) return;
    sending = true;
    close.disabled = whole.disabled = select.disabled = submit.disabled = true;
    try {
      await invoke("nuts_queue_review", { ...data, comments });
      saved = [...saved, ...comments];
      comments = [];
      localDraft = false;
      localStorage.removeItem(key);
      if (issue) issue = { ...issue, status: "open" };
      else if (!documentView) dialog.close();
      render();
      await onQueued();
    } catch (error) {
      status.textContent = String(error);
    } finally {
      sending = false;
      close.disabled = whole.disabled = false;
      if (active) { render(); syncSelection(); }
    }
  };

  function renderReviewMarkdown() {
    const images = [];
    const nodes = [];
    const parse = window.NutbookDocumentTitle?.fromMarkdown;
    if (parse && markdown.includes("](")) {
      // Parse once before the simple block renderer escapes angle brackets.
      // Only replace actual inline nodes, never examples inside code blocks.
      const collect = node => {
        if (node.type === "image" || node.type === "link") {
          const { start, end } = node.position;
          if (start.line !== end.line) return;
          if (node.type === "image") {
            if (!/^(?:\.\/)?assets?\/[^/\\:\x00-\x1f]+\.(?:png|jpe?g|gif|webp)$/i.test(node.url)) return;
          } else if (!/^https?:\/\//i.test(node.url) || node.children.length !== 1 || node.children[0].type !== "text") return;
          nodes.push(node);
        } else node.children?.forEach(collect);
      };
      collect(parse(markdown));
    }
    article.innerHTML = markdownToHtml(markdown, nodes);
    for (const slot of article.querySelectorAll("[data-review-inline]")) {
      const node = nodes[Number(slot.dataset.reviewInline)];
      const raw = markdown.slice(node.position.start.offset, node.position.end.offset);
      slot.textContent = raw;
      if (node.type === "image") {
        images.push({ slot, url: node.url, alt: node.alt || "" });
        continue;
      }
      // Keep the exact original textContent for stored Range offsets.
      const label = node.children[0].value;
      if (!raw.startsWith("[" + label + "](")) continue;
      const before = document.createElement("span");
      const after = document.createElement("span");
      before.hidden = after.hidden = true;
      before.textContent = "[";
      after.textContent = raw.slice(label.length + 1);
      const link = document.createElement("a");
      link.href = node.url;
      link.textContent = label;
      link.addEventListener("click", event => {
        event.preventDefault();
        openExternalMarkdownLink(node.url).catch(error => { if (active) status.textContent = String(error); });
      });
      slot.replaceChildren(before, link, after);
    }
    return images;
  }

  async function renderImages() {
    for (const {slot, alt, url} of images) {
      let source;
      try {
        source = await invoke("nuts_draft_image", { ...data, url });
      } catch {}
      if (!active) return;
      if (!source) continue;
      const image = document.createElement("img");
      image.alt = alt;
      image.addEventListener("load", positionMarkers, { once: true });
      image.src = source;
      slot.hidden = true;
      slot.after(image);
    }
  }

  const resizeObserver = new ResizeObserver(positionMarkers);
  if (!documentView) dialog.showModal();
  renderNotice();
  if (issue) { timer = setInterval(refreshIssue, 3500); void refreshIssue(); }
  resizeObserver.observe(article);
  void renderImages();
  try {
    await loadComments();
    if (active) status.textContent = "";
  } catch (error) {
    if (active) status.textContent = String(error);
  } finally {
    loading = false;
    if (active && (documentView || dialog.open)) {
      render();
      syncSelection();
      const raw = localStorage.getItem(composerKey);
      if (raw && editable()) {
        try {
          const draft = JSON.parse(raw);
          if (draft.text?.trim()) { edit(draft.anchor, draft.editingIndex ?? null, draft.text); }
        } catch {}
      }
    }
  }
};
