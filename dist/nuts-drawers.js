window.NutbookNutsDrawers = function ({ copy, openIssue, locateCard, openManagement, openCandidate, openCapture, placeCapture, setIcon, report }) {
  const cabinet = document.getElementById("nutsCabinet");
  const buttons = document.getElementById("nutsDrawerButtons");
  const pane = document.getElementById("nutsDrawer");
  const items = document.getElementById("nutsDrawerItems");
  const heading = document.getElementById("nutsDrawerHeading");
  const shade = document.getElementById("nutsDrawerShade");
  const closeButton = document.getElementById("nutsDrawerClose");
  const acknowledged = new Set();
  let current = -1;
  let labels = [];
  let groups = [[], [], [], []];
  let signature = "";
  const viewport = document.getElementById("nutsBoardViewport");
  let drag;

  function finishDrag() {
    if (!drag) return;
    const { row, pointerId, preview } = drag;
    drag = null;
    if (row.hasPointerCapture(pointerId)) row.releasePointerCapture(pointerId);
    preview?.remove();
    shade.classList.remove("nuts-capture-dragging");
    viewport.classList.remove("nuts-capture-drop-target");
  }

  function wireCaptureDrag(row, capture, submit) {
    let ignoreClick = false;
    row.addEventListener("pointerdown", event => {
      if (event.button !== 0 || event.pointerType === "touch" || drag) return;
      ignoreClick = false;
      drag = { row, pointerId: event.pointerId, x: event.clientX, y: event.clientY };
      row.setPointerCapture(event.pointerId);
    });
    row.addEventListener("pointermove", event => {
      if (drag?.row !== row || drag.pointerId !== event.pointerId) return;
      if (!drag.preview) {
        if (Math.hypot(event.clientX - drag.x, event.clientY - drag.y) < 6) return;
        ignoreClick = true;
        drag.preview = document.createElement("div");
        drag.preview.className = "nuts-capture-drag-preview";
        drag.preview.textContent = capture.title;
        drag.preview.setAttribute("aria-hidden", "true");
        cabinet.append(drag.preview);
        shade.classList.add("nuts-capture-dragging");
      }
      drag.preview.style.left = `${event.clientX + 10}px`;
      drag.preview.style.top = `${event.clientY + 10}px`;
      viewport.classList.toggle("nuts-capture-drop-target", viewport.contains(document.elementFromPoint(event.clientX, event.clientY)));
    });
    const end = event => {
      if (drag?.row !== row || drag.pointerId !== event.pointerId) return;
      const dropped = event.type === "pointerup" && drag.preview
        && viewport.contains(document.elementFromPoint(event.clientX, event.clientY));
      finishDrag();
      if (dropped) void submit(event);
      else render();
    };
    row.addEventListener("pointerup", end);
    row.addEventListener("pointercancel", end);
    row.addEventListener("lostpointercapture", end);
    return event => event.detail !== 0 && ignoreClick;
  }

  function close(restoreFocus = true) {
    const previous = current;
    finishDrag();
    current = -1;
    render();
    if (restoreFocus && previous >= 0) buttons.children[previous]?.focus();
  }

  function render() {
    if (drag) return;
    for (const [index, button] of [...buttons.children].entries()) {
      const entries = groups[index];
      const [label, count, dot] = button.querySelector(".nuts-drawer-caption").children;
      label.textContent = labels[index];
      count.textContent = entries.length;
      dot.hidden = !entries.some(entry => entry.status === "claimed" || !acknowledged.has(entry.id + ":" + entry.status));
      button.setAttribute("aria-expanded", String(index === current));
      button.title = labels[index];
    }
    pane.hidden = shade.hidden = current < 0;
    if (current < 0) return;
    pane.style.setProperty("--drawer-center", `${(current + .5) * 25}%`);
    heading.textContent = labels[current];
    const entries = groups[current];
    const nextSignature = JSON.stringify([current, labels, entries]);
    if (nextSignature === signature) return;
    signature = nextSignature;
    items.replaceChildren();
    if (!entries.length) {
      const empty = document.createElement("p");
      empty.textContent = copy("这里还没有内容", "Nothing here yet");
      items.append(empty);
    }
    for (const entry of entries) {
      const row = document.createElement("button");
      row.type = "button";
      row.className = "nuts-drawer-item";
      const title = document.createElement("strong");
      title.textContent = entry.title;
      const state = document.createElement("small");
      state.textContent = {
        note: "NUT", markdown: "Markdown", link: copy("链接", "Link"),
        draft: copy("待开放", "Not yet open"),
        open: copy("待领取", "Open for claim"),
        claimed: copy("Agent 进行中", "Agent working"),
        review: copy("待审阅", "Ready for review"),
        done: copy("已入库", "In library"),
      }[entry.status] || entry.status.toUpperCase();
      if (entry.capture) state.textContent = copy("快记", "Quick NUT");
      if (entry.candidate) state.textContent = copy("Agent 投递", "From agent") + copy(` · ${entry.candidate.items.length} 个选题`, ` · ${entry.candidate.items.length} topics`);
      row.append(title, state);
      row.title = entry.title;
      let ignoreClick;
      if (entry.capture) {
        const line = document.createElement("div");
        line.className = "nuts-drawer-capture";
        const place = document.createElement("button");
        place.type = "button";
        setIcon(place, "attach", copy("放到白板", "Place on board"));
        place.className = "nuts-tool-icon nuts-drawer-capture-place";
        const submit = async event => {
          if (place.disabled) return;
          place.disabled = true;
          row.disabled = true;
          try {
            await placeCapture(entry.capture, event);
          } catch (error) {
            report(error);
          } finally {
            row.disabled = place.disabled = false;
            render();
          }
        };
        place.onclick = () => submit();
        ignoreClick = wireCaptureDrag(row, entry.capture, submit);
        line.append(row, place);
        items.append(line);
      } else {
        items.append(row);
      }
      row.addEventListener("click", event => {
        if (ignoreClick?.(event)) return;
        const open = current === 0 ? locateCard : openIssue;
        const action = entry.candidate ? () => openCandidate(entry.candidate)
          : entry.capture ? () => openCapture(entry.capture) : () => open(entry.id);
        close(false);
        action().catch(report);
      });
    }
    if (current === 3) {
      const more = document.createElement("button");
      more.type = "button";
      more.className = "nuts-tool-icon nuts-drawer-management";
      const label = copy("查看全部议题", "View all issues");
      more.setAttribute("aria-label", label);
      more.dataset.tooltip = label;
      more.innerHTML = '<svg width="18" height="18" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" aria-hidden="true"><rect x="3" y="4" width="14" height="12" rx="2"/><path d="M8 4v12m4-12v12"/></svg>';
      more.onclick = () => {
        close(false);
        openManagement().catch(report);
      };
      items.append(more);
    }
  }

  for (let index = 0; index < 4; index++) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "nuts-drawer-toggle";
    button.setAttribute("aria-controls", pane.id);
    button.innerHTML = '<span class="nuts-drawer-slot" aria-hidden="true"></span><span class="nuts-drawer-caption"><strong></strong><span></span><i aria-hidden="true"></i></span>';
    button.onclick = () => {
      if (current === index) { close(); return; }
      current = index;
      for (const entry of groups[index]) acknowledged.add(entry.id + ":" + entry.status);
      render();
      closeButton.focus();
    };
    buttons.append(button);
  }
  closeButton.onclick = () => close();
  shade.onclick = () => close();
  document.addEventListener("keydown", event => {
    if (current >= 0 && event.key === "Escape") {
      event.preventDefault();
      close();
    }
  });

  return {
    close,
    openInbox() {
      current = 0;
      render();
      closeButton.focus();
    },
    update(issues, cards, deliveries = [], captures = []) {
      labels = [copy("收件箱", "Inbox"), copy("待推进", "Next up"), copy("进行中", "In progress"), copy("成果", "Results")];
      groups = [
        [
          ...captures.slice().reverse().map(capture => ({ id: capture.id, title: capture.title, status: "note", capture })),
          ...deliveries.map(delivery => ({ id: delivery.id, title: delivery.title,
            status: "delivery", candidate: delivery })),
          ...cards.filter(card => !deliveries.some(delivery => delivery.items.some(entry => entry.card_id === card.id)))
            .map(card => ({ id: card.id, title: card.title, status: card.kind })),
        ],
        issues.filter(issue => ["draft", "open"].includes(issue.status)),
        issues.filter(issue => ["claimed", "review"].includes(issue.status)),
        issues.filter(issue => issue.status === "done"),
      ];
      closeButton.title = shade.title = copy("关闭抽屉", "Close drawer");
      closeButton.setAttribute("aria-label", closeButton.title);
      shade.setAttribute("aria-label", shade.title);
      cabinet.setAttribute("aria-label", copy("抽屉", "Drawers"));
      render();
    },
  };
};
