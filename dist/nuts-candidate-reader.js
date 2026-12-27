window.createNutsCandidateReader = function ({ invoke, copy, isActive, back, locate, renderMarkdown, renderMaterials, setIcon, createIssue, openIssue, copyClaim, decideSuggestion, showCreated }) {
  const page = document.getElementById("nutsCandidatePage");
  let generation = 0;
  let readSequence = 0;
  let signature = "";
  let busy = false;
  let currentId = null;
  let feedbackDialog = null;
  const scroll = new Map();

  function close() {
    if (currentId) scroll.set(currentId, page.scrollTop);
    generation += 1;
    busy = false;
    currentId = null;
    signature = "";
    feedbackDialog?.close();
    page.replaceChildren();
  }

  function editFeedback(title, save) {
    return new Promise(resolve => {
      const dialog = document.createElement("dialog");
      dialog.id = "nutsCandidateFeedback";
      dialog.setAttribute("aria-labelledby", "nutsCandidateFeedbackLabel");
      const form = document.createElement("form");
      const heading = document.createElement("span");
      heading.id = "nutsCandidateFeedbackLabel";
      heading.className = "nuts-capture-heading";
      heading.textContent = copy("退回补充", "Request changes");
      const topic = document.createElement("p");
      topic.className = "nuts-issue-muted";
      topic.textContent = title;
      const field = document.createElement("textarea");
      field.rows = 4;
      field.maxLength = 4000;
      field.required = true;
      field.autofocus = true;
      field.setAttribute("aria-label", copy("需要补充什么？", "What should the agent change?"));
      field.placeholder = field.getAttribute("aria-label");

      const status = document.createElement("p");
      status.setAttribute("role", "status");
      const actions = document.createElement("div");
      actions.className = "nuts-capture-actions";
      const cancel = document.createElement("button");
      cancel.type = "button";
      cancel.textContent = copy("取消", "Cancel");
      cancel.title = cancel.textContent;
      cancel.onclick = () => dialog.close();
      const submit = document.createElement("button");
      submit.type = "submit";
      submit.textContent = copy("发送反馈", "Send feedback");
      submit.title = submit.textContent;
      actions.append(cancel, submit);
      form.append(heading, topic, field, status, actions);
      dialog.append(form);
      dialog.addEventListener("cancel", event => {
        if (submit.disabled) event.preventDefault();
        event.stopPropagation();
      });
      dialog.addEventListener("close", () => {
        feedbackDialog = null;
        dialog.remove();
        resolve();
      }, { once: true });
      form.onsubmit = async event => {
        event.preventDefault();
        if (submit.disabled) return;
        const feedback = field.value.trim();
        if (!feedback) {
          status.textContent = copy("请填写具体反馈。", "Enter specific feedback.");
          field.focus();
          return;
        }
        submit.disabled = cancel.disabled = field.readOnly = true;
        status.textContent = "";
        try {
          await save(feedback);
          dialog.close();
        } catch (error) {
          status.textContent = String(error);
          field.focus();
        } finally {
          submit.disabled = cancel.disabled = field.readOnly = false;
        }
      };
      page.append(dialog);
      feedbackDialog = dialog;
      dialog.showModal();
    });
  }

  function appendDraft(container, item, title) {
    if (title) {
      const name = document.createElement("h3");
      name.textContent = title;
      container.append(name);
    }
    const body = document.createElement("div");
    body.className = "nuts-candidate-body";
    body.innerHTML = renderMarkdown(item.markdown);
    container.append(body);
    if (item.url) {
      const source = document.createElement("a");
      source.href = item.url;
      source.textContent = item.url;
      source.title = copy("打开来源", "Open source");
      container.append(source);
    }
  }

  function reviewLabel(text) {
    const label = document.createElement("h3");
    label.className = "nuts-candidate-review-label";
    label.textContent = text;
    return label;
  }

  function feedbackNote(round, current) {
    const note = document.createElement("div");
    note.className = "nuts-candidate-feedback-note";
    const label = current ? copy("修订意见", "Revision feedback")
      : copy(`第 ${round.version} 轮修订意见`, `Round ${round.version} feedback`);
    note.append(reviewLabel(label));
    const state = { queued: copy("待补充 · Agent 可领取", "Changes requested · Available to agent"),
      claimed: copy("待补充 · Agent 已领取", "Changes requested · Claimed by agent"),
      withdrawn: copy("已撤回", "Withdrawn") }[round.state];
    if (state) {
      const status = document.createElement("span");
      status.className = "nuts-candidate-review-status";
      status.textContent = state;
      note.append(status);
    }
    const body = document.createElement("p");
    body.className = "nuts-candidate-feedback-text";
    body.textContent = round.feedback;
    note.append(body);
    return note;
  }

  function disclosure(key, text, openSections) {
    const details = document.createElement("details");
    details.className = "nuts-candidate-disclosure";
    details.dataset.reviewSection = key;
    details.open = openSections.has(key);
    const summary = document.createElement("summary");
    summary.textContent = text;
    details.append(summary);
    return details;
  }

  function renderReview(section, entry, version, revisions, pending, openSections) {
    const current = pending ?? revisions.find(round => round.version === version);
    const review = document.createElement("div");
    review.className = "nuts-candidate-review";
    const draft = document.createElement("div");
    draft.className = "nuts-candidate-current-draft";
    draft.append(reviewLabel(version > 1
      ? copy(`当前版本 · 第 ${version} 版`, `Current draft · Version ${version}`)
      : copy("原稿", "Original")));
    appendDraft(draft, entry.item);
    if (current) review.append(feedbackNote(current, true));
    review.append(draft);
    section.append(review);

    if (version > 1) {
      const original = disclosure("original", copy("查看原稿", "View original"), openSections);
      appendDraft(original, entry.original, entry.original.title);
      section.append(original);
    }
    const earlier = revisions.filter(round => round !== current);
    if (earlier.length) {
      const history = disclosure("history", copy("以往修订记录", "Earlier revisions"), openSections);
      for (const round of earlier) {
        const record = document.createElement("div");
        record.className = "nuts-candidate-review-record";
        record.append(feedbackNote(round, false));
        if (round.item && round.version !== version) {
          const oldDraft = document.createElement("div");
          oldDraft.className = "nuts-candidate-previous-draft";
          oldDraft.append(reviewLabel(copy(`第 ${round.version} 版`, `Version ${round.version}`)));
          appendDraft(oldDraft, round.item, round.item.title);
          record.append(oldDraft);
        }
        history.append(record);
      }
      section.append(history);
    }
  }

  async function show(tab) {
    const request = generation;
    const read = ++readSequence;
    const active = () => request === generation && isActive(tab);
    try {
      const deliveries = await invoke("nuts_candidate_batches", { boardId: tab.nutsCandidateBoard });
      if (!active() || read !== readSequence || busy) return;
      const delivery = deliveries.find(entry => entry.id === tab.nutsCandidateId);
      if (!delivery) {
        page.textContent = copy("这次投递已不可用。", "This delivery is no longer available.");
        return;
      }
      const next = JSON.stringify([copy("zh-CN", "en-US"), delivery]);
      if (signature === next) return;
      // Only hydrate previews when the delivery changes, not on every status poll.
      const cards = new Map();
      if (delivery.materials && !delivery.stale) {
        const rows = await invoke("nuts_board_cards", { boardId: tab.nutsCandidateBoard });
        if (!active() || read !== readSequence || busy) return;
        for (const card of rows) if (!card.issue_id) cards.set(card.id, card);
      }
      const previousScroll = currentId === delivery.id ? page.scrollTop : scroll.get(delivery.id) || 0;
      currentId = delivery.id;
      signature = next;
      const content = document.createElement("article");
      content.className = "nuts-issue-content";
      const toolbar = document.createElement("div");
      toolbar.className = "nuts-issue-toolbar";
      const message = document.createElement("span");
      message.className = "nuts-issue-muted";
      message.setAttribute("role", "status");
      function button(container, icon, label, action, run) {
        const node = document.createElement("button");
        node.type = "button";
        node.dataset.candidateAction = action;
        if (icon) setIcon(node, icon, label);
        else {
          node.className = "nuts-skills-action-button";
          node.textContent = label;
        }
        node.onclick = async () => {
          if (busy) return;
          const topicId = node.closest("[data-candidate-id]")?.dataset.candidateId;
          const hadFocus = action === "request" || document.activeElement === node;
          busy = true;
          for (const control of page.querySelectorAll("button")) control.disabled = true;
          try { await run(); }
          catch (error) {
            if (active()) message.textContent = String(error).includes("NUTS_SUGGESTION_CHANGED")
              ? copy("关联卡片已变化，请返回收件箱查看。", "Linked cards changed. Return to the Inbox.")
              : String(error);
          }
          finally {
            if (active()) {
              busy = false;
              for (const control of page.querySelectorAll("button")) control.disabled = false;
              await show(tab);
              if (hadFocus && active()) {
                const section = [...page.querySelectorAll("[data-candidate-id]")].find(section => section.dataset.candidateId === topicId);
                const replacement = section?.querySelector(`[data-candidate-action="${action}"]`) || section?.querySelector("button");
                replacement?.focus({ preventScroll: true });
              }
            }
          }
        };
        container.append(node);
        return node;
      }
      const backButton = button(toolbar, "back", copy("返回收件箱", "Back to inbox"), "back", () => back(tab));
      backButton.classList.add("nuts-issue-back");
      toolbar.append(message);
      const header = document.createElement("header");
      header.className = "nuts-issue-header";
      const title = document.createElement("h1");
      title.textContent = delivery.title;
      const provenance = document.createElement("p");
      provenance.className = "nuts-issue-muted";
      provenance.textContent = copy(`Agent 投递 · ${delivery.items.length} 个选题`, `From agent · ${delivery.items.length} topics`);
      header.append(title, provenance);
      const summary = document.createElement("div");
      summary.className = "nuts-issue-section nuts-candidate-body";
      if (!delivery.materials) summary.innerHTML = renderMarkdown(delivery.summary);
      content.append(toolbar, header, summary);
      function confirmIssue(container, create) {
        const footer = document.createElement("div");
        footer.className = "nuts-suggestion-actions";
        button(footer, null, copy("确认建立议题", "Confirm and create issue"), "confirm-issue", async () => {
          const id = await create();
          if (id && active()) await showCreated(tab, id, Boolean(delivery.materials));
        });
        container.append(footer);
        return footer;
      }
      if (delivery.materials) {
        provenance.textContent = copy("来自白板 · 议题提案", "From this board · Issue proposal");
        function proposalPart(heading, text) {
          const h = document.createElement("h2");
          h.textContent = heading;
          const body = document.createElement("p");
          body.textContent = text;
          summary.append(h, body);
        }
        if (delivery.rationale) proposalPart(copy("为什么放在一起", "Why these materials belong together"), delivery.rationale);
        proposalPart(copy("准备讨论什么", "What to discuss"), delivery.summary);
        const section = document.createElement("section");
        section.className = "nuts-issue-section";
        const label = document.createElement("h2");
        label.textContent = copy("将归入议题的素材", "Materials to include");
        section.append(label);
        const materials = delivery.materials.map(item => {
          const card = cards.get(item.id);
          return card ? { ...card, body: card.url || card.excerpt } : { ...item, unavailable: true };
        });
        renderMaterials(section, materials, tab.nutsCandidateBoard);
        content.append(section);
        let footer;
        if (delivery.stale || materials.some(card => card.unavailable)) {
          const warning = document.createElement("p");
          warning.textContent = copy("关联卡片已变化，此建议无法直接创建。", "Linked cards changed. This suggestion is out of date.");
          footer = document.createElement("div");
          footer.className = "nuts-suggestion-actions";
          section.append(warning, footer);
        } else footer = confirmIssue(section, () => decideSuggestion(tab, delivery, true));
        const ignore = button(footer, null, copy("忽略", "Dismiss"), "dismiss", async () => {
          await decideSuggestion(tab, delivery, false);
          if (active()) await back(tab, true);
        });
        footer.prepend(ignore);
        page.replaceChildren(content);
        page.scrollTop = previousScroll;
        return;
      }
      const openSections = new Map();
      for (const details of page.querySelectorAll("[data-review-section][open]")) {
        const id = details.closest("[data-candidate-id]").dataset.candidateId;
        if (!openSections.has(id)) openSections.set(id, new Set());
        openSections.get(id).add(details.dataset.reviewSection);
      }
      for (const entry of delivery.items) {
        const section = document.createElement("section");
        section.className = "nuts-issue-section nuts-candidate-topic";
        section.dataset.candidateId = entry.id;
        const heading = document.createElement("div");
        heading.className = "nuts-candidate-heading";
        const name = document.createElement("h2");
        name.append(window.createNutsMaterialIcon("issue"), document.createTextNode(entry.item.title));
        const actions = document.createElement("div");
        actions.className = "nuts-agent-actions";
        const version = entry.version ?? 1;
        const revisions = entry.revisions ?? [];
        const pending = revisions.find(round => round.state === "queued" || round.state === "claimed");
        const target = { boardId: tab.nutsCandidateBoard, id: entry.id };
        async function decide(action) {
          await invoke("nuts_candidate_batch_decide", {
            boardId: tab.nutsCandidateBoard, batchId: delivery.id, candidateIds: [entry.id], action, expectedVersion: version,
          });
        }
        if (pending) {
          button(actions, "copy", copy("复制候选领取指令", "Copy candidate claim instructions"), "copy-claim",
            () => copyClaim(tab, entry.id));
          button(actions, "withdraw", copy("撤回补充请求", "Withdraw change request"), "withdraw",
            () => invoke("nuts_candidate_withdraw_revision", { ...target, version: pending.version }));
        } else {
          if (!entry.card_id) {
            button(actions, "attach", copy("放上白板", "Place on board"), "place", () => decide("place"));
          } else if (entry.state === "removed") {
            button(actions, "attach", copy("重新上板", "Place on board again"), "place", () => invoke("nuts_candidate_restore", {
              boardId: tab.nutsCandidateBoard, id: entry.id, removedCardId: entry.card_id,
            }));
          } else {
            button(actions, "board", copy("在白板查看", "Show on board"), "locate", () => locate(tab, entry.card_id));
          }
          if (entry.issue_id) {
            button(actions, "issue", copy("打开议题", "Open issue"), "issue", () => openIssue(entry.issue_id));
          } else {
            button(actions, "createIssue", copy("创建议题", "Create issue"), "issue", async () => {
              const id = await createIssue(entry, tab.nutsCandidateBoard);
              if (id && active()) await openIssue(id);
            });
          }
          if (!entry.card_id && !entry.issue_id) {
            const request = button(actions, "revise", copy("退回补充", "Request changes"), "request",
              () => editFeedback(entry.item.title, feedback =>
                invoke("nuts_candidate_request_revision", { ...target, expectedVersion: version, feedback })));
            request.setAttribute("aria-haspopup", "dialog");
          }
        }
        heading.append(name, actions);
        section.append(heading);
        if (revisions.length) {
          renderReview(section, entry, version, revisions, pending, openSections.get(entry.id) ?? new Set());
        } else {
          appendDraft(section, entry.item);
        }
        if (!entry.issue_id && !pending && entry.state !== "removed") {
          const label = document.createElement("h3");
          label.textContent = copy("将归入议题的素材", "Materials to include");
          section.append(label);
          renderMaterials(section, [{
            id: entry.card_id, kind: "note", title: entry.item.title,
            body: [entry.item.title, entry.item.reason].filter(Boolean).join("\n"),
          }], tab.nutsCandidateBoard);
          confirmIssue(section, async () => {
            const config = await invoke("nuts_board_config", { boardId: target.boardId });
            if (!active()) return;
            return invoke("nuts_candidate_create_issue", {
              ...target, expectedCardId: entry.card_id, expectedVersion: version,
              title: Array.from(entry.item.title).slice(0,160).join(""), goal: entry.item.reason,
              template: null, outputFormat: config.default_format || "markdown",
            });
          });
        }
        content.append(section);
      }
      page.replaceChildren(content);
      page.scrollTop = previousScroll;
    } catch (error) {
      if (active() && read === readSequence && !busy) page.textContent = String(error);
    }
  }
  page.addEventListener("contextmenu", event => {
    if (event.target.closest("textarea")) return;
    event.preventDefault();
    event.stopPropagation();
  });
  return { show, close };
};
