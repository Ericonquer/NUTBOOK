window.createNutsCandidateReader = function ({ invoke, copy, isActive, back, locate, renderMarkdown, setIcon, createIssue, openIssue }) {
  const page = document.getElementById("nutsCandidatePage");
  let generation = 0;
  let signature = "";
  let busy = false;
  let currentId = null;
  const scroll = new Map();

  function close() {
    if (currentId) scroll.set(currentId, page.scrollTop);
    generation += 1;
    busy = false;
    currentId = null;
    signature = "";
    page.replaceChildren();
  }

  async function show(tab) {
    const request = generation;
    const active = () => request === generation && isActive(tab);
    try {
      const deliveries = await invoke("nuts_candidate_batches", { boardId: tab.nutsCandidateBoard });
      if (!active()) return;
      const delivery = deliveries.find(entry => entry.id === tab.nutsCandidateId);
      if (!delivery) {
        page.textContent = copy("这次投递已不可用。", "This delivery is no longer available.");
        return;
      }
      const next = JSON.stringify(delivery);
      if (signature === next || busy) return;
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
        setIcon(node, icon, label);
        node.onclick = async () => {
          if (busy) return;
          const topicId = node.closest("[data-candidate-id]")?.dataset.candidateId;
          const hadFocus = document.activeElement === node;
          busy = true;
          for (const control of page.querySelectorAll("button")) control.disabled = true;
          try { await run(); }
          catch (error) { if (active()) message.textContent = String(error); }
          finally {
            if (active()) {
              busy = false;
              for (const control of page.querySelectorAll("button")) control.disabled = false;
              await show(tab);
              if (hadFocus) {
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
      summary.innerHTML = renderMarkdown(delivery.summary);
      content.append(toolbar, header, summary);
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
        async function decide(action) {
          await invoke("nuts_candidate_batch_decide", {
            boardId: tab.nutsCandidateBoard, batchId: delivery.id, candidateIds: [entry.id], action,
          });
        }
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
        heading.append(name, actions);
        section.append(heading);
        const body = document.createElement("div");
        body.className = "nuts-candidate-body";
        body.innerHTML = renderMarkdown(entry.item.markdown);
        section.append(body);
        if (entry.item.url) {
          const source = document.createElement("a");
          source.href = entry.item.url;
          source.textContent = entry.item.url;
          source.title = copy("打开来源", "Open source");
          section.append(source);
        }
        content.append(section);
      }
      page.replaceChildren(content);
      page.scrollTop = previousScroll;
    } catch (error) {
      if (active()) page.textContent = String(error);
    }
  }
  page.addEventListener("contextmenu", event => { event.preventDefault(); event.stopPropagation(); });
  return { show, close };
};
