window.NutbookNutsBoard = function ({ invoke, copy, writeClipboardText, confirm, report, notify, refreshIssues, refreshInbox, deleteIssue, onBoardChange, onCardRemoved, onNoteSaved, imageUsageButton, systemMaterial, openMaterial, copyImage, sizeLimitNotice, skills }) {
  const page = document.getElementById("nutsBoardPage");
  const visible = () => !page.hidden && !page.parentElement.hidden;
  const board = document.getElementById("nutsBoard");
  const viewport = document.getElementById("nutsBoardViewport");
  const formPanel = document.getElementById("nutsFormPanel");
  const workspace = document.getElementById("nutsWorkspace");
  const form = document.getElementById("nutsBoardForm");
  const field = document.getElementById("nutsBoardInput");
  const submit = document.getElementById("nutsBoardSubmit");
  const cancel = document.getElementById("nutsBoardCancel");
  const captureHeader = form.querySelector("header");
  const captureFooter = form.querySelector(".nuts-capture-actions");
  const marquee = document.getElementById("nutsMarquee");
  const groupLayer = document.getElementById("nutsGroupLayer");
  const groupHeaderSpace = 40;
  const captureInbox = "capture-inbox";
  let focusedIssueId = null;
  const cardLayer = document.getElementById("nutsCardLayer");
  const makeIssue = document.getElementById("nutsMakeIssue");
  const zoom = document.getElementById("nutsZoom");
  const pan = document.getElementById("nutsPan");
  const boardList = document.getElementById("nutsBoardList");
  const boardDialog = document.getElementById("nutsNewBoardDialog");
  const boardForm = document.getElementById("nutsNewBoardForm");
  const boardName = document.getElementById("nutsNewBoardName");
  const boardError = document.getElementById("nutsNewBoardError");
  const boardRulePreview = document.getElementById("nutsNewBoardRulePreview");
  const boardRuleToggle = document.getElementById("nutsNewBoardDefaultsTitle");
  const boardSkillToggle = document.getElementById("nutsNewBoardSkillsTitle");
  const boardSkillPreview = document.getElementById("nutsNewBoardSkillPreview");
  const boardImportRules = document.getElementById("nutsNewBoardImportRules");
  const boardImportSkill = document.getElementById("nutsNewBoardImportSkill");
  let newBoardRules = null;
  const newBoardSkills = new Map();
  const createBoard = document.getElementById("nutsNewBoardSubmit");
  const sceneSelect = window.NutbookNutsPicker("nutsSceneSelect", "nutsSceneLabel", applyScene);
  const sceneAbout = document.getElementById("nutsSceneAbout");
  const rulesDialog = document.getElementById("nutsRulesDialog");
  const ruleName = document.getElementById("nutsRuleName");
  const ruleText = document.getElementById("nutsRuleText");
  const currentRules = document.getElementById("nutsCurrentRules");
  const importRules = document.getElementById("nutsImportRules");
  const exportRules = document.getElementById("nutsExportRules");
  const ruleTemplate = window.NutbookNutsPicker("nutsRuleTemplate", "nutsRuleTemplateLabel");
  const ruleTemplates = document.getElementById("nutsRuleTemplates");
  const ruleTemplateToggle = document.getElementById("nutsRuleTemplatesTitle");
  const saveRules = document.getElementById("nutsSaveRules");
  const rulesError = document.getElementById("nutsRulesError");
  const issueFields = document.getElementById("nutsIssueTemplateFields");
  const issueTemplate = window.NutbookNutsPicker("nutsIssueTemplate", "nutsIssueTemplateLabel", applyIssueTemplate);
  const formats = [{ value: "markdown", label: "Markdown" }, { value: "html", label: "HTML" }];
  const defaultFormat = window.NutbookNutsPicker("nutsDefaultFormat", "nutsDefaultFormatLabel");
  const issueFormat = window.NutbookNutsPicker("nutsIssueFormat", "nutsIssueFormatLabel");
  const issueGoal = document.getElementById("nutsIssueGoal");
  const captureBoard = window.NutbookNutsPicker("nutsCaptureBoard", "nutsCaptureDestinationLabel");
  const captureDestination = document.getElementById("nutsCaptureDestination");
  const catalogRequests = new Map();
  let rulesSession;
  function getCatalog() {
    const language = copy("zh-CN", "en-US");
    if (!catalogRequests.has(language)) {
      catalogRequests.set(language, invoke("nuts_scene_catalog", { language }).catch(error => {
        catalogRequests.delete(language);
        throw error;
      }));
    }
    return catalogRequests.get(language);
  }
  const lastBoardKey = "nutbook.nuts.lastBoard";
  const viewportKey = id => `nutbook.nuts.viewport:${id}`;
  function readPreference(key) {
    try { return localStorage.getItem(key); } catch { return null; }
  }
  function writePreference(key, value) {
    try { localStorage.setItem(key, value); } catch {}
  }
  let boardId = readPreference(lastBoardKey) || "default";
  let boardChoices = [];
  const selected = new Set();
  const cards = new Map();
  let gesture, editor, suppressClick, loading = 0;
  let savingGroup = false;
  const minZoom = .01;
  let scale = 1;
  let cameraX = 0, cameraY = 0;
  let restoreViewportOnLoad = true;
  let viewportSaveTimer, pendingViewport;
  let captureDraft = "";
  let captureDraftDestination;
  let composingNote = false;
  let savingForm = false;
  let spaceDown = false;
  let dropSubscription;
  let dropTarget = Promise.resolve();

  function button(id, label) {
    const element = document.getElementById(id);
    if (element.classList.contains("nuts-tool-icon")) {
      labelIcon(element, label);
    } else {
      element.textContent = label;
      element.title = label;
    }
  }

  function labelIcon(element, label) {
    element.setAttribute("aria-label", label);
    element.dataset.tooltip = label;
    element.removeAttribute("title");
  }

  function labelResize(handle, card) {
    const percent = card.image_scale ?? 100;
    labelIcon(handle, copy(`缩放图片 · ${percent}%`, `Resize image · ${percent}%`));
  }

  const links = window.NutbookNutsLinks({
    invoke, copy, writeClipboardText, labelIcon, notify, report, readPreference, writePreference,
    current: () => boardId, cards, visible, onNoteSaved,
    reflow(target) {
      for (const card of target ? [target] : cards.values()) {
        if (card.kind !== "link") continue;
        links.paint(card);
        position(card, card.x, card.y);
      }
      renderGroups();
    },
  });

  const imageKinds = new Set(["png", "jpg", "jpeg", "gif", "webp"]);
  const thumbnails = new Map();
  let thumbnailsRunning = false;

  const cardWidth = card => card.width ?? 220;
  const cardHeight = card => card.height ?? 116;

  async function fetchThumbnail(cardId) {
    const src = await invoke("nuts_image_thumbnail", { cardId });
    const image = new Image();
    image.src = src;
    await image.decode();
    const scale = Math.min(1, 440 / image.naturalWidth, 480 / image.naturalHeight);
    return {
      src,
      width: Math.max(1, Math.round(image.naturalWidth * scale)),
      height: Math.max(1, Math.round(image.naturalHeight * scale)),
    };
  }

  function showThumbnail(card, preview) {
    if (!preview) return;
    let image = card.node.querySelector(".nuts-image-thumbnail");
    if (!image) {
      image = document.createElement("img");
      image.className = "nuts-image-thumbnail";
      image.alt = "";
      image.draggable = false;
      image.src = preview.src;
      card.node.prepend(image);
    }
    const scale = (card.image_scale ?? 100) / 100;
    image.width = Math.max(1, Math.round(preview.width * scale));
    image.height = Math.max(1, Math.round(preview.height * scale));
    card.width = Math.max(144, image.width + 12);
    card.height = image.height + 42;
    card.node.style.width = `${card.width}px`;
    card.node.style.height = `${card.height}px`;
    card.node.classList.add("has-image-thumbnail");
    card.resizeHandle.hidden = false;
    position(card, card.x, card.y);
  }

  function imageResizeHandle(card) {
    const handle = document.createElement("button");
    handle.type = "button";
    handle.className = "nuts-tool-icon nuts-image-resize";
    handle.hidden = true;
    handle.innerHTML = '<svg viewBox="0 0 20 20" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" aria-hidden="true"><path d="m5 15 10-10m-6 11 7-7m-3 7 3-3"/></svg>';
    labelResize(handle, card);
    const destination = boardId;
    let drag;
    let saving = false;

    function resize(current, percent) {
      current.image_scale = percent;
      labelResize(current.resizeHandle, current);
      showThumbnail(current, thumbnails.get(current.id));
      if (current.issue_id) renderGroups();
    }

    async function save(previous) {
      const percent = card.image_scale;
      if (percent === previous || cards.get(card.id) !== card) return;
      saving = true;
      try {
        await invoke("nuts_image_usage", { boardId: destination, cardId: card.id, issueId: card.issue_id, scale: percent });
        const current = cards.get(card.id);
        if (boardId === destination && current && current !== card) resize(current, percent);
      } catch (error) {
        if (cards.get(card.id) === card) resize(card, previous);
        report(error);
      } finally {
        saving = false;
      }
    }

    handle.addEventListener("pointerdown", event => {
      event.stopPropagation();
      const preview = thumbnails.get(card.id);
      if (event.button !== 0 || saving || drag || gesture || !preview) return;
      event.preventDefault();
      handle.setPointerCapture(event.pointerId);
      drag = {
        id: event.pointerId, x: event.clientX, y: event.clientY,
        percent: card.image_scale ?? 100, zoom: scale,
        width: preview.width, height: preview.height,
      };
      handle.classList.add("is-resizing");
    });
    handle.addEventListener("pointermove", event => {
      if (drag?.id !== event.pointerId) return;
      event.stopPropagation();
      const dx = (event.clientX - drag.x) / drag.zoom;
      const dy = (event.clientY - drag.y) / drag.zoom;
      const delta = (dx * drag.width + dy * drag.height) / (drag.width ** 2 + drag.height ** 2);
      resize(card, Math.min(150, Math.max(25, Math.round(drag.percent + 100 * delta))));
    });
    const finishResize = event => {
      if (drag?.id !== event.pointerId) return;
      event.stopPropagation();
      const { percent } = drag;
      drag = undefined;
      handle.classList.remove("is-resizing");
      if (event.type === "pointerup") void save(percent);
      else if (cards.get(card.id) === card) resize(card, percent);
    };
    for (const type of ["pointerup", "pointercancel", "lostpointercapture"]) {
      handle.addEventListener(type, finishResize);
    }
    for (const type of ["click", "dblclick"]) {
      handle.addEventListener(type, event => event.stopPropagation());
    }
    handle.addEventListener("keydown", event => {
      const steps = { ArrowLeft: -1, ArrowDown: -1, ArrowRight: 1, ArrowUp: 1 };
      if (!(event.key in steps)) return;
      event.preventDefault();
      event.stopPropagation();
      if (saving || drag || !thumbnails.get(card.id)) return;
      const previous = card.image_scale ?? 100;
      resize(card, Math.min(150, Math.max(25, previous + steps[event.key] * 5)));
      void save(previous);
    });
    return handle;
  }

  async function loadThumbnails() {
    if (thumbnailsRunning) return;
    thumbnailsRunning = true;
    try {
      while (visible()) {
        const card = [...cards.values()].find(card =>
          imageKinds.has(card.kind) && !thumbnails.has(card.id));
        if (!card) break;
        const preview = await fetchThumbnail(card.id).catch(() => null);
        const current = cards.get(card.id);
        if (current) {
          thumbnails.set(card.id, preview);
          showThumbnail(current, preview);
          if (preview && current.issue_id) renderGroups();
        }
      }
    } finally {
      thumbnailsRunning = false;
    }
  }

  let removalPending = false;
  document.getElementById("nutsRemoveSelection").addEventListener("click", () => {
    confirmRemoval(boardId, [...selected]);
  });

  async function confirmRemoval(destination, cardIds, issueId = null) {
    if (removalPending || !cardIds.length) return;
    removalPending = true;
    try {
      const confirmed = await confirm({
        title: copy("移除卡片", "Remove cards"),
        message: issueId
          ? copy("确定从白板和议题素材中移除这张卡片？", "Remove this card from the board and issue materials?")
          : cardIds.length === 1
          ? copy("确定从白板移除这张卡片？", "Remove this card from the board?")
          : copy(
            `确定从白板移除选中的 ${cardIds.length} 张卡片？`,
            `Remove the ${cardIds.length} selected cards from this board?`),
        note: copy("此操作无法撤销。", "This cannot be undone."),
        cancelText: copy("取消", "Cancel"),
        confirmText: copy("移除卡片", "Remove cards"),
      });
      if (!confirmed) return;
      await invoke("nuts_remove_board_cards", { boardId: destination, cardIds, issueId });
      if (visible() && boardId === destination) {
        for (const id of cardIds) selected.delete(id);
        await reload();
        viewport.focus({ preventScroll: true });
      }
      await onCardRemoved();
    } catch (error) {
      report(error);
    } finally {
      removalPending = false;
    }
  }

  function paintSelection() {
    makeIssue.disabled = selected.size === 0 || Boolean(editor);
    document.getElementById("nutsSelection").hidden = makeIssue.disabled;
    document.getElementById("nutsSelectedCount").textContent = copy(`已选 ${selected.size} 张卡片`, `${selected.size} selected`);
    button("nutsMakeIssue", copy("创建议题", "Create issue"));
    button("nutsRemoveSelection", copy("移除卡片", "Remove cards"));
    button("nutsClearSelection", copy("取消选择", "Clear selection"));
    for (const card of cards.values()) card.node.setAttribute("aria-pressed", selected.has(card.id));
  }

  document.getElementById("nutsClearSelection").addEventListener("click", () => {
    selected.clear();
    paintSelection();
    viewport.focus({ preventScroll: true });
  });

  function focusIssue(id) {
    const next = id || null;
    if (focusedIssueId === next) return;
    focusedIssueId = next;
    for (const frame of groupLayer.children) {
      frame.classList.toggle("nuts-group-focused", frame.dataset.issueId === focusedIssueId);
    }
  }

  function resizeIssueFolder(frame, width, height) {
    const widthStyle = `${width}px`, heightStyle = `${height}px`;
    if (frame.style.width === widthStyle && frame.style.height === heightStyle) return;
    frame.style.width = widthStyle;
    frame.style.height = heightStyle;
    const titleWidth = frame.querySelector(".nuts-group-title").offsetWidth;
    frame.style.setProperty("--issue-title-width", `${titleWidth}px`);
    const tabEnd = Math.max(80, titleWidth + 44);
    const right = width - .5;
    const bottom = height - .5;
    const tabTop = `M .5 10 Q .5 .5 10 .5 H ${tabEnd} C ${tabEnd + 12} .5 ${tabEnd + 10} 28 ${tabEnd + 24} 28`;
    const silhouette = [
      tabTop,
      `H ${width - 12} Q ${right} 28 ${right} 40`,
      `V ${height - 12} Q ${right} ${bottom} ${width - 12} ${bottom}`,
      `H 12 Q .5 ${bottom} .5 ${height - 12} Z`,
    ].join(" ");
    const [shape, tab, edge] = frame.firstElementChild.children;
    shape.setAttribute("d", silhouette);
    tab.setAttribute("d", `${tabTop} H .5 Z`);
    edge.setAttribute("d", silhouette);
  }

  function renderGroups() {
    const groups = new Map();
    for (const card of cards.values()) {
      if (!card.issue_id) continue;
      if (!groups.has(card.issue_id)) groups.set(card.issue_id, []);
      groups.get(card.issue_id).push(card);
    }
    for (const [id, members] of groups) {
      let frame = groupLayer.querySelector(`[data-issue-id="${id}"]`);
      if (!frame) {
        frame = document.createElement("div");
        frame.className = "nuts-group";
        frame.dataset.issueId = id;
        frame.classList.toggle("nuts-group-focused", id === focusedIssueId);
        const outline = document.createElementNS("http://www.w3.org/2000/svg", "svg");
        outline.setAttribute("class", "nuts-group-outline");
        outline.setAttribute("aria-hidden", "true");
        for (const part of ["shape", "tab", "edge"]) {
          const path = document.createElementNS(outline.namespaceURI, "path");
          path.setAttribute("class", `nuts-group-${part}`);
          outline.append(path);
        }
        const tab = outline.children[1];
        const title = document.createElement("button");
        title.type = "button";
        title.className = "nuts-group-title";
        const caption = document.createElement("span");
        caption.textContent = members[0].issue_title;
        title.setAttribute("aria-label", copy(`打开议题「${caption.textContent}」`, `Open issue: ${caption.textContent}`));
        title.append(caption);
        frame.addEventListener("click", event => {
          if (!title.contains(event.target) && event.target !== tab) return;
          if ((!suppressClick && !viewport.classList.contains("is-panning")) || event.detail === 0) refreshIssues(id).catch(report);
        });
        const remove = document.createElement("button");
        remove.type = "button";
        remove.className = "nuts-group-delete";
        const removeLabel = copy("删除议题", "Delete issue");
        remove.setAttribute("aria-label", removeLabel);
        remove.dataset.tooltip = removeLabel;
        remove.innerHTML = '<svg viewBox="0 0 16 16" width="13" height="13" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" aria-hidden="true"><path d="m4 4 8 8m0-8-8 8"/></svg>';
        remove.addEventListener("pointerdown", event => {
          if (event.button === 0) event.stopPropagation();
        });
        remove.onclick = async () => {
          remove.disabled = true;
          try { await deleteIssue(id); }
          catch (error) { report(error); }
          finally { remove.disabled = false; }
        };
        frame.append(outline, title, remove);
        groupLayer.append(frame);
      }
      const left = Math.min(...members.map(card => card.x)) - 10;
      const top = Math.min(...members.map(card => card.y)) - groupHeaderSpace;
      const right = Math.max(...members.map(card => card.x + cardWidth(card))) + 10;
      const bottom = Math.max(...members.map(card => card.y + cardHeight(card))) + 10;
      Object.assign(frame.style, { left: `${left}px`, top: `${top}px` });
      resizeIssueFolder(frame, right - left, bottom - top);
    }
  }

  function arrangeIssueCards(ids) {
    if (ids.length < 2) return [];
    const members = ids.map(id => cards.get(id));
    if (members.some(card => !card || card.issue_id)) {
      throw new Error(copy("选中的卡片已经变化，请重新选择。", "The selected cards have changed. Select them again."));
    }
    // Reserve enough room for images whose thumbnails have not finished loading.
    const dimensions = card => {
      if (imageKinds.has(card.kind) && !thumbnails.has(card.id)) {
        const factor = (card.image_scale ?? 100) / 100;
        return { width: Math.max(220, Math.round(440 * factor) + 12), height: Math.max(116, Math.round(480 * factor) + 42) };
      }
      return { width: cardWidth(card), height: cardHeight(card) };
    };
    const gap = 24;
    const columns = Math.min(3, Math.ceil(Math.sqrt(members.length)));
    const left = Math.min(...members.map(card => card.x));
    const top = Math.min(...members.map(card => card.y));
    // Use the board's reading order while keeping the issue material order intact.
    members.sort((a, b) => a.y - b.y || a.x - b.x);
    const columnWidths = Array(columns).fill(0);
    const rowHeights = Array(Math.ceil(members.length / columns)).fill(0);
    for (const [index, card] of members.entries()) {
      const { width, height } = dimensions(card);
      const column = index % columns;
      const row = Math.floor(index / columns);
      columnWidths[column] = Math.max(columnWidths[column], width);
      rowHeights[row] = Math.max(rowHeights[row], height);
    }
    const offsets = sizes => {
      let offset = 0;
      return sizes.map(size => {
        const start = offset;
        offset += size + gap;
        return start;
      });
    };
    const xOffsets = offsets(columnWidths);
    const yOffsets = offsets(rowHeights);
    const frame = {
      x: left - 10, y: top - groupHeaderSpace,
      width: xOffsets.at(-1) + columnWidths.at(-1) + 20,
      height: yOffsets.at(-1) + rowHeights.at(-1) + groupHeaderSpace + 10,
    };
    const selectedIds = new Set(ids);
    const obstacles = [...cards.values()].filter(card => !selectedIds.has(card.id))
      .map(card => ({ x: card.x, y: card.y, ...dimensions(card) }));
    for (const group of groupLayer.children) {
      obstacles.push({ x: group.offsetLeft, y: group.offsetTop, width: group.offsetWidth, height: group.offsetHeight });
    }
    // Move the whole folder to the nearer open space if its footprint intersects the board.
    const advance = (axis, other, size, otherSize) => {
      const aligned = obstacles.filter(item =>
        frame[other] < item[other] + item[otherSize] + gap &&
        frame[other] + frame[otherSize] + gap > item[other]);
      aligned.sort((a, b) => a[axis] - b[axis]);
      let start = frame[axis];
      for (const item of aligned) {
        if (start + frame[size] + gap <= item[axis]) break;
        start = Math.max(start, item[axis] + item[size] + gap);
      }
      return start - frame[axis];
    };
    const right = advance("x", "y", "width", "height");
    const below = advance("y", "x", "height", "width");
    const dx = right < below ? right : 0;
    const dy = right < below ? 0 : below;
    return members.map((card, index) => ({
      id: card.id, fromX: card.x, fromY: card.y,
      x: left + dx + xOffsets[index % columns],
      y: top + dy + yOffsets[Math.floor(index / columns)],
    }));
  }

  function position(card, x, y) {
    card.x = Math.round(x);
    card.y = Math.round(y);
    card.node.style.left = `${card.x}px`;
    card.node.style.top = `${card.y}px`;
    if (card.detachHandle) {
      card.detachHandle.style.left = `${card.x + cardWidth(card) - 30}px`;
      card.detachHandle.style.top = `${card.y + 4}px`;
    }
    if (card.usageButton) {
      card.usageButton.style.left = `${card.x + cardWidth(card) - (card.node.classList.contains("has-image-thumbnail") ? 48 : 34)}px`;
      const usageTop = card.node.classList.contains("has-image-thumbnail") ? cardHeight(card) - 34 : 5;
      card.usageButton.style.top = `${card.y + usageTop}px`;
    }
    if (card.resizeHandle) {
      card.resizeHandle.style.left = `${card.x + cardWidth(card) - 21}px`;
      card.resizeHandle.style.top = `${card.y + cardHeight(card) - 21}px`;
    }
  }

  async function reload() {
    const request = ++loading;
    const rows = await invoke("nuts_board_cards", { boardId });
    if (request !== loading || !visible()) return;
    cards.clear();
    cardLayer.replaceChildren();
    groupLayer.replaceChildren();
    for (const card of rows) {
      // Link actions are native buttons, so their card must not be a button too.
      const node = document.createElement(card.kind === "link" ? "div" : "button");
      if (card.kind === "link") {
        node.setAttribute("role", "group");
        node.tabIndex = 0;
      } else node.type = "button";
      node.className = "nuts-card";
      node.dataset.cardId = card.id;
      const isNote = card.kind === "note";
      const label = isNote ? card.excerpt : card.title;
      const cardLabel = card.issue_title ? `${label} · ${card.issue_title}` : label;
      node.setAttribute("aria-label", cardLabel);
      if (!card.issue_id) node.title = cardLabel;
      if (["note", "markdown"].includes(card.kind) || systemMaterial(card) || imageKinds.has(card.kind)) {
        const openLabel = isNote ? copy("双击查看全文", "Double-click to read the full note") : card.kind === "markdown" ? copy("打开 Markdown 素材", "Open Markdown material")
          : copy("双击用系统默认应用打开", "Double-click to open in the default app");
        node.title = `${openLabel} · ${cardLabel}`;
        node.setAttribute("aria-label", node.title);
        node.addEventListener("click", event => {
          if (event.target.closest("button") === node && event.detail === 0) {
            openMaterial(card, boardId, card.issue_id);
          }
        });
      }
      const caption = document.createElement("span");
      caption.className = "nuts-card-caption";
      const captionText = document.createElement("span");
      captionText.textContent = card.kind === "link" ? copy("链接", "Link") : card.kind === "note" ? "NUT" : card.kind === "markdown" ? "Markdown" : card.kind.toUpperCase();
      if (card.library_format) captionText.textContent = card.library_format.toUpperCase();
      const hasExcerpt = ["note", "markdown", "link"].includes(card.kind);
      const icon = window.createNutsMaterialIcon(card.library_format || card.kind, card.url);
      caption.append(captionText);
      if (hasExcerpt) caption.prepend(icon);
      const title = document.createElement("strong");
      title.className = "nuts-card-title";
      title.textContent = card.title;
      const excerpt = document.createElement("span");
      excerpt.className = "nuts-card-copy";
      excerpt.textContent = card.excerpt;
      node.append(caption);
      if (isNote) node.classList.add("nuts-note-card");
      else node.append(title);
      if (card.kind === "link") node.classList.add("nuts-link-card");
      if (hasExcerpt) {
        node.append(excerpt);
      } else {
        icon.classList.add("nuts-card-attachment-icon");
        node.append(icon);
      }
      card.node = node;
      if (card.issue_id && card.kind !== "library") {
        const handle = document.createElement("button");
        handle.type = "button";
        handle.className = "nuts-tool-icon nuts-detach-handle";
        handle.dataset.cardId = card.id;
        labelIcon(handle, copy("拖出议题", "Drag out of issue"));
        handle.innerHTML = '<svg viewBox="0 0 20 20" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><path d="M8 5H4v10h4m1-5h7m-3-3 3 3-3 3"/></svg>';
        handle.onclick = event => {
          if (event.detail === 0) moveBackToBoard(card).catch(report);
        };
        card.detachHandle = handle;
      }
      if (imageKinds.has(card.kind)) {
        node.classList.add("nuts-image-card");
        const usage = imageUsageButton(card, boardId, card.issue_id);
        usage.classList.add("nuts-card-image-usage", "nuts-tool-icon");
        for (const type of ["pointerdown", "click", "dblclick"]) {
          usage.addEventListener(type, event => event.stopPropagation());
        }
        card.usageButton = usage;
        card.resizeHandle = imageResizeHandle(card);
        card.resizeHandle.dataset.cardId = card.id;
      }
      showThumbnail(card, thumbnails.get(card.id));
      cardLayer.append(node);
      if (isNote) card.height = node.offsetHeight;
      if (card.kind === "link") links.paint(card);
      position(card, card.x, card.y);
      cards.set(card.id, card);
      if (card.detachHandle) cardLayer.append(card.detachHandle);
      if (card.usageButton) cardLayer.append(card.usageButton, card.resizeHandle);
    }
    for (const id of selected) if (!cards.has(id) || cards.get(id).issue_id) selected.delete(id);
    for (const id of thumbnails.keys()) if (!cards.has(id)) thumbnails.delete(id);
    void loadThumbnails().catch(report);
    links.scan();
    renderGroups();
    if (restoreViewportOnLoad && viewport.clientWidth && viewport.clientHeight) {
      restoreViewportOnLoad = false;
      restoreViewport();
    }
    paintSelection();
  }

  function origin() {
    const index = cards.size;
    return {
      x: Math.round((24 - cameraX) / scale) + (index % 4) * 24,
      y: Math.round((52 - cameraY) / scale) + (index % 4) * 24,
    };
  }

  async function addPaths(paths, destination = boardId, target = origin()) {
    const failures = [];
    const oversized = [];
    let imported = false;
    try {
      for (const [offset, path] of paths.entries()) {
        try {
          await invoke("nuts_board_file", { boardId: destination, path, x: target.x + offset * 22, y: target.y + offset * 22 });
          imported = true;
        } catch (error) {
          const notice = sizeLimitNotice(path, error);
          if (notice) oversized.push(notice);
          else failures.push(String(error));
        }
      }
      if (!visible() || destination !== boardId) return;
      if (oversized.length) notify(oversized.join(" · "), { duration: 4500 });
      if (failures.length) report(failures.join(" · "));
      if (imported) await reload();
    } catch (error) { report(error); }
  }

  function animateCapture(start, title) {
    if (!visible() || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const target = document.querySelector("#nutsDrawerButtons button")?.getBoundingClientRect();
    if (!target?.width) return;
    const flight = document.createElement("div");
    flight.className = "nuts-capture-flight";
    flight.setAttribute("aria-hidden", "true");
    const mascot = document.querySelector("#nutsNewNote .nuts-mascot").cloneNode();
    const paper = document.createElement("span");
    paper.className = "nuts-flight-paper";
    paper.textContent = title;
    flight.append(mascot, paper);
    document.body.append(flight);
    const at = (rect, scale) => `translate(${rect.left + rect.width / 2 - 18}px,${rect.top + rect.height / 2 - 18}px) scale(${scale})`;
    paper.animate([
      { opacity: 1, transform: "translate(-50%,-50%) scale(1)" },
      { opacity: 0, transform: "translate(-50%,-50%) scale(.08)" },
    ], { duration: 150, fill: "forwards" });
    const motion = flight.animate([
      { transform: at(start, 1), opacity: 1 },
      { transform: at(start, .86), opacity: 1, offset: .34 },
      { transform: at(target, .32), opacity: 0 },
    ], { duration: 390, easing: "cubic-bezier(.22,.75,.25,1)" });
    motion.finished.then(() => flight.remove(), () => flight.remove());
  }

  function boardLabel(choice) {
    return choice.id === "default" && (!choice.name || choice.name === "随手记")
      ? copy("随手记", "Quick notes") : choice.name;
  }

  function openForm(kind, point = origin(), destination = boardId, candidate = null, noteCard = null) {
    if (editor) return;
    const note = kind === "note" || kind === "edit-note";
    editor = { kind, point, boardId: destination, ids: [...selected], candidate, noteCard, ready: note };
    issueFields.hidden = kind !== "issue";
    captureDestination.hidden = kind !== "note";
    if (kind === "note") {
      const choices = boardChoices.length ? boardChoices : [{ id: "default" }];
      captureBoard.setOptions([
        { value: captureInbox, label: copy("收件箱", "Inbox") },
        ...choices.map(choice => ({ value: choice.id, label: boardLabel(choice) })),
      ], captureDraft ? (captureDraftDestination ?? destination) : destination);
      document.getElementById("nutsCaptureDestinationLabel").textContent = copy("保存到", "Save to");
    }
    issueTemplate.setOptions([]);
    issueGoal.value = "";
    issueFormat.setOptions([]);
    document.getElementById("nutsIssueRuleHint").textContent = "";
    if (kind === "issue") prepareIssueFields(editor);

    formPanel.dataset.kind = kind;
    form.classList.toggle("nuts-note-capture", note);
    field.value = noteCard?.excerpt ?? (note ? captureDraft : candidate?.item.title || "");
    editor.baseline = field.value;
    field.placeholder = kind === "note" ? copy("我刚想到……", "I just thought of…") : "";
    field.spellcheck = !note;
    document.getElementById("nutsCaptureError").textContent = "";
    field.rows = note ? 3 : 1;
    document.getElementById("nutsBoardInputLabel").textContent = noteCard ? copy("编辑灵感", "Edit idea")
      : note ? copy("记 NUT", "New NUT") : copy("议题名称", "Issue title");
    const saveLabel = noteCard ? copy("保存修改", "Save changes")
      : note ? copy("收下 NUT", "Save NUT") : copy("创建议题", "Create issue");
    const cancelLabel = kind === "note" ? copy("关闭", "Close") : copy("取消", "Cancel");
    cancel.classList.toggle("nuts-tool-icon", note);
    cancel.classList.toggle("nuts-note-capture-icon", note);
    submit.classList.toggle("nuts-text-action", note);
    cancel.setAttribute("aria-label", cancelLabel);
    submit.setAttribute("aria-label", saveLabel);
    submit.textContent = saveLabel;
    if (note) {
      captureHeader.append(cancel);
      cancel.innerHTML = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="m6 6 12 12M18 6 6 18"/></svg>';
      cancel.dataset.tooltip = cancelLabel;
      submit.dataset.tooltip = saveLabel;
      cancel.removeAttribute("title");
      submit.removeAttribute("title");
      submit.setAttribute("aria-keyshortcuts", navigator.platform.includes("Mac") ? "Meta+Enter" : "Control+Enter");
    } else {
      captureFooter.insertBefore(cancel, submit);
      cancel.textContent = cancelLabel;
      cancel.title = cancelLabel;
      submit.title = saveLabel;
      delete cancel.dataset.tooltip;
      delete submit.dataset.tooltip;
      submit.removeAttribute("aria-keyshortcuts");
    }
    syncCaptureSubmit();
    paintSelection();
    formPanel.showModal();
    field.focus();
    field.setSelectionRange(field.value.length, field.value.length);
  }
  function editNote(card, destination, trigger, keyboard = true) {
    if (editor) return;
    openForm("edit-note", undefined, destination, null, card);
    editor.returnFocus = trigger;
    editor.keyboardEdit = keyboard;
  }

  async function prepareIssueFields(session) {
    try {
      const [catalog, config] = await Promise.all([getCatalog(), invoke("nuts_board_config", { boardId: session.boardId })]);
      if (editor !== session) return;
      issueFormat.setOptions(formats, config.default_format === "html" ? "html" : "markdown", copy("交付格式", "Output format"));
      const scenario = catalog.scenes.find(scene => scene.id === config.scene);
      issueTemplate.setOptions([
        { value: "", label: copy("自定义议题", "Custom issue") },
        ...scenario.tasks.map(task => ({ value: task.key || task.name, label: task.name, goal: task.goal })),
        ...(config.issue_templates?.items ?? []).map(task => ({
          value: `custom:${task.key}`, label: task.name, goal: task.goal,
        })),
      ]);
      document.getElementById("nutsIssueRuleHint").textContent = copy(
        `使用「${config.rules.name}」的白板规则`, `Uses board rules: ${config.rules.name}`);
      session.ready = true;
    } catch (error) {
      if (editor === session) document.getElementById("nutsCaptureError").textContent = String(error);
    }
  }
  function applyIssueTemplate(option) {
    if (option.goal) issueGoal.value = option.goal;
  }

  let noteTooltipReset;
  function dismissNoteTooltip() {
    noteTooltipReset?.abort();
    noteTooltipReset = new AbortController();
    workspace.setAttribute("data-note-tooltip-dismissed", "");
    const reset = () => {
      workspace.removeAttribute("data-note-tooltip-dismissed");
      noteTooltipReset.abort();
      noteTooltipReset = null;
    };
    const options = { signal: noteTooltipReset.signal, passive: true };
    window.addEventListener("pointermove", reset, options);
    window.addEventListener("focusin", reset, options);
  }

  function closeForm(result = null) {
    const onComplete = editor?.onComplete;
    const returnFocus = editor?.returnFocus;
    const pointerEdit = editor?.keyboardEdit === false;
    const returningFromNote = editor?.kind === "note";
    if (returningFromNote) captureDraftDestination = captureDraft ? captureBoard.value : undefined;
    editor = null;
    if (formPanel.open) {
      formPanel.close();
      if (pointerEdit) {
        if (returnFocus === document.activeElement) returnFocus.blur();
        dismissNoteTooltip();
      } else if (returnFocus?.isConnected) {
        returnFocus.focus({ preventScroll: true });
      }
      if (returningFromNote && document.activeElement === viewport) {
        viewport.setAttribute("data-capture-focus-return", "");
      }
    }
    paintSelection();
    onComplete?.(result);
  }

  function clearCaptureFocusReturn() {
    viewport.removeAttribute("data-capture-focus-return");
  }
  viewport.addEventListener("blur", clearCaptureFocusReturn);
  viewport.addEventListener("keydown", clearCaptureFocusReturn);

  function syncCaptureSubmit() {
    submit.disabled = savingForm
      || (editor?.kind === "note" && !field.value.trim())
      || (editor?.kind === "edit-note" && (!field.value.trim() || field.value === editor.baseline));
    cancel.disabled = savingForm;
  }

  cancel.onclick = () => { if (!savingForm && !composingNote) closeForm(); };
  formPanel.addEventListener("cancel", event => {
    event.preventDefault();
    if (!savingForm && !composingNote) closeForm();
  });
  field.addEventListener("compositionstart", () => { composingNote = true; });
  field.addEventListener("compositionend", () => { composingNote = false; });
  field.addEventListener("input", () => {
    if (editor?.kind === "note") captureDraft = field.value;
    syncCaptureSubmit();
  });
  field.addEventListener("keydown", event => {
    if (!event.isComposing && event.keyCode !== 229 && event.key === "Enter" && (event.metaKey || event.ctrlKey)) {
      event.preventDefault();
      form.requestSubmit();
    }
  });
  document.getElementById("nutsNewNote").onclick = () => openForm("note");
  makeIssue.onclick = () => openForm("issue");
  async function chooseMaterials(destination = boardId, target = origin()) {
    try {
      const paths = await invoke("nuts_choose_materials", { language: copy("zh-CN", "en-US") });
      if (paths?.length) await addPaths(paths, destination, target);
    } catch (error) { report(error); }
  }
  document.getElementById("nutsAddMarkdown").onclick = () => chooseMaterials();

  form.addEventListener("submit", async event => {
    event.preventDefault();
    if (!editor?.ready || submit.disabled || composingNote) return;
    const input = field.value.trim();
    if (!input) { field.focus(); return; }
    savingForm = true;
    syncCaptureSubmit();
    field.readOnly = true;
    try {
      if (editor.kind === "edit-note") {
        const { noteCard, boardId: destination, returnFocus } = editor;
        await invoke("nuts_update_note", { id: noteCard.id, boardId: destination, expected: noteCard.excerpt, markdown: field.value });
        closeForm();
        if (visible() && boardId === destination) {
          const restoreCardFocus = returnFocus === document.activeElement;
          await reload().catch(report);
          if (restoreCardFocus && visible() && boardId === destination && document.activeElement === document.body) {
            cards.get(noteCard.id)?.node.focus({ preventScroll: true });
          }
        }
        await onNoteSaved();
        return;
      }
      if (editor.kind === "note") {
        const start = field.getBoundingClientRect();
        const destination = captureBoard.value || editor.boardId;
        const position = destination === boardId ? editor.point : { x: 30, y: 52 };
        await invoke("nuts_board_note", {
          boardId: destination === captureInbox ? null : destination, markdown: input, ...position,
        });
        captureDraft = "";
        closeForm();
        if (destination === boardId) {
          animateCapture(start, input.split("\n")[0]);
          await reload();
        } else if (destination === captureInbox) {
          animateCapture(start, input.split("\n")[0]);
          notify(copy("NUT 已保存到收件箱。", "NUT saved to the inbox."));
          refreshInbox();
        } else {
          report(copy("NUT 已保存到所选白板。", "NUT saved to the selected board."));
        }
        return;
      } else {
        const candidate = editor.candidate;
        const args = { boardId: editor.boardId, title: input, template: issueTemplate.value || null, goal: issueGoal.value, outputFormat: issueFormat.value };
        const id = candidate
          ? await invoke("nuts_candidate_create_issue", { ...args, id: candidate.id, expectedCardId: candidate.card_id, expectedVersion: candidate.version ?? 1 })
          : await invoke("nuts_board_issue", { ...args, cardIds: editor.ids, positions: arrangeIssueCards(editor.ids) });
        if (!candidate) selected.clear();
        closeForm(id);
        if (!candidate) await refreshIssues(id);
        return;
      }
    } catch (error) {
      const detail = String(error);
      document.getElementById("nutsCaptureError").textContent = detail.includes("NUT_NOTE_CHANGED")
        ? copy("灵感已在别处更改或移走。请保留这次输入，再重新打开灵感。", "This idea changed or moved elsewhere. Keep your text and reopen the idea.")
        : detail.includes("NUT_NOTE_ISSUE_SOURCE_CHANGED")
          ? copy("无法定位议题里的原素材。你的修改仍在编辑框里。", "The original issue material could not be located. Your changes are still in the editor.")
          : detail;
      if (editor?.kind === "issue" && !editor.candidate && visible()) void reload().catch(report);
    }
    finally {
      savingForm = false;
      syncCaptureSubmit();
      field.readOnly = false;
    }
  });

  function point(event) {
    const bounds = board.getBoundingClientRect();
    return { x: Math.round((event.clientX - bounds.left) / scale), y: Math.round((event.clientY - bounds.top) / scale) };
  }

  function paintPan() { viewport.classList.toggle("is-panning", spaceDown || pan.getAttribute("aria-pressed") === "true"); }
  function togglePan() {
    const enabled = pan.getAttribute("aria-pressed") !== "true";
    pan.setAttribute("aria-pressed", enabled);
    pan.dataset.tooltip = enabled
      ? copy("平移已开启 · 按住画布拖动", "Pan enabled · Drag the canvas")
      : copy("拖动画布", "Pan canvas");
    paintPan();
  }
  pan.onclick = togglePan;
  document.addEventListener("keydown", event => {
    if (visible() && event.code === "Space" && (event.target === board || event.target === viewport)) {
      event.preventDefault();
      spaceDown = true;
      paintPan();
    }
  });
  window.addEventListener("keyup", event => { if (event.code === "Space") { spaceDown = false; paintPan(); } });
  function paintCamera() {
    board.style.transform = `translate(${cameraX}px, ${cameraY}px) scale(${scale})`;
    const spacing = 20 * scale;
    // Draw every second (or fourth, etc.) grid point when the zoom would
    // otherwise pack fixed-size dots into subpixel background tiles.
    const grid = spacing * 2 ** Math.max(0, Math.ceil(Math.log2(10 / spacing)));
    viewport.style.backgroundSize = `${grid}px ${grid}px`;
    viewport.style.backgroundPosition = `${cameraX % grid}px ${cameraY % grid}px`;
  }

  function flushViewport() {
    clearTimeout(viewportSaveTimer);
    if (!pendingViewport) return;
    writePreference(viewportKey(pendingViewport.id), JSON.stringify(pendingViewport.view));
    pendingViewport = null;
  }

  function rememberViewport() {
    if (!viewport.clientWidth || !viewport.clientHeight) return;
    restoreViewportOnLoad = false;
    pendingViewport = { id: boardId, view: {
      x: (viewport.clientWidth / 2 - cameraX) / scale,
      y: (viewport.clientHeight / 2 - cameraY) / scale,
      scale,
    } };
    clearTimeout(viewportSaveTimer);
    viewportSaveTimer = setTimeout(flushViewport, 150);
  }
  window.addEventListener("pagehide", flushViewport);

  function restoreViewport() {
    let saved;
    try { saved = JSON.parse(readPreference(viewportKey(boardId))); } catch {}
    if (saved && Number.isFinite(saved.x) && Number.isFinite(saved.y)
      && Number.isFinite(saved.scale) && saved.scale >= minZoom && saved.scale <= 2) {
      const width = viewport.clientWidth / saved.scale, height = viewport.clientHeight / saved.scale;
      const left = saved.x - width / 2, top = saved.y - height / 2;
      const showsContent = [...cards.values()].some(card => card.x < left + width
        && card.x + cardWidth(card) > left && card.y < top + height && card.y + cardHeight(card) > top);
      if (!cards.size || showsContent) {
        cameraX = viewport.clientWidth / 2 - saved.x * saved.scale;
        cameraY = viewport.clientHeight / 2 - saved.y * saved.scale;
        setZoom(saved.scale);
        return;
      }
    }
    fitContent();
  }

  function setZoom(next) {
    scale = Math.min(2, Math.max(minZoom, next));
    paintCamera();
    zoom.textContent = `${Math.round(scale * 100)}%`;
    document.getElementById("nutsZoomOut").disabled = scale <= minZoom;
    document.getElementById("nutsZoomIn").disabled = scale >= 2;
  }
  function zoomAt(next, clientX, clientY) {
    const before = board.getBoundingClientRect();
    const x = (clientX - before.left) / scale;
    const y = (clientY - before.top) / scale;
    setZoom(next);
    cameraX += (clientX - before.left) - x * scale;
    cameraY += (clientY - before.top) - y * scale;
    paintCamera();
    rememberViewport();
  }
  function zoomFromCenter(change) {
    const bounds = viewport.getBoundingClientRect();
    zoomAt(Math.round((scale + change) * 100) / 100,
      bounds.left + viewport.clientWidth / 2, bounds.top + viewport.clientHeight / 2);
  }
  document.getElementById("nutsZoomOut").onclick = () => zoomFromCenter(-.15);
  document.getElementById("nutsZoomIn").onclick = () => zoomFromCenter(.15);
  viewport.addEventListener("wheel", event => {
    event.preventDefault();
    if (gesture || editor) return;
    const unit = event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? viewport.clientHeight : 1;
    if (event.ctrlKey || event.metaKey) {
      zoomAt(scale * Math.exp(-event.deltaY * unit * .006), event.clientX, event.clientY);
    } else {
      cameraX -= event.deltaX * unit;
      cameraY -= event.deltaY * unit;
      paintCamera();
      rememberViewport();
    }
  }, { passive: false });
  function fitContent() {
    const entries = [...cards.values()];
    if (!entries.length) { cameraX = cameraY = 0; setZoom(1); return; }
    const left = Math.min(...entries.map(card => card.x)) - 16;
    const top = Math.min(...entries.map(card => card.y - (card.issue_id ? groupHeaderSpace + 2 : 32)));
    const right = Math.max(...entries.map(card => card.x + cardWidth(card))) + 16;
    const bottom = Math.max(...entries.map(card => card.y + cardHeight(card))) + 16;
    setZoom(Math.min(1, (viewport.clientWidth - 24) / (right - left), (viewport.clientHeight - 52) / (bottom - top)));
    cameraX = (viewport.clientWidth - (right - left) * scale) / 2 - left * scale;
    cameraY = (viewport.clientHeight - (bottom - top) * scale) / 2 - top * scale;
    paintCamera();
  }
  document.getElementById("nutsZoomFit").onclick = () => { fitContent(); rememberViewport(); };

  const tabGestureLabel = () => copy("双击标签改名 · 长按显示删除按钮", "Double-click the tab to rename · Hold to show the Delete button");
  let gestureHint;
  let gestureHintTimer;
  let showedGestureHint = false;

  function hideGestureHint() {
    clearTimeout(gestureHintTimer);
    gestureHint?.remove();
    gestureHint = null;
  }

  function showFirstTabHint(id) {
    if (showedGestureHint || boardId !== id || !visible()) return;
    const key = "nuts.boardTabGestureHint.seen";
    try { if (localStorage.getItem(key)) return; } catch {}
    const tab = boardList.querySelector('[aria-current="page"]');
    if (!tab || tab.dataset.boardId !== id) return;
    tab.scrollIntoView({ block: "nearest", inline: "nearest" });
    const strip = boardList.parentElement;
    gestureHint = document.createElement("span");
    gestureHint.className = "nuts-tab-gesture-hint";
    gestureHint.setAttribute("role", "status");
    strip.append(gestureHint);
    gestureHint.textContent = tabGestureLabel();
    const offset = tab.getBoundingClientRect().left - strip.getBoundingClientRect().left;
    gestureHint.style.left = Math.max(0, Math.min(offset, strip.clientWidth - gestureHint.offsetWidth)) + "px";
    showedGestureHint = true;
    try { localStorage.setItem(key, "1"); } catch {}
    gestureHintTimer = setTimeout(hideGestureHint, 6000);
  }

  boardList.addEventListener("pointerdown", hideGestureHint);
  boardList.addEventListener("keydown", hideGestureHint);

  function updateCurrentBoardTab() {
    for (const tab of boardList.querySelectorAll(".nuts-board-tab")) {
      if (tab.dataset.boardId === boardId) tab.setAttribute("aria-current", "page");
      else tab.removeAttribute("aria-current");
    }
  }

  function editBoardName(choice, tab) {
    if (tab.hidden) return;
    const form = document.createElement("form");
    form.className = "nuts-board-name-form";
    const input = document.createElement("input");
    input.value = boardLabel(choice);
    input.required = true;
    input.maxLength = 45;
    input.setAttribute("aria-label", copy("白板名称", "Board name"));
    form.append(input);
    tab.hidden = true;
    tab.after(form);
    input.focus();
    input.select();
    const close = restoreFocus => {
      form.remove();
      tab.hidden = false;
      if (restoreFocus) tab.focus();
    };
    input.onblur = () => { if (!input.readOnly) close(false); };
    input.onkeydown = event => {
      if (event.isComposing) return;
      if (event.key === "Escape" && !input.readOnly) {
        event.preventDefault();
        close(true);
      }
      if (event.key === "Enter") event.stopPropagation();
    };
    form.onsubmit = async event => {
      event.preventDefault();
      if (input.readOnly) return;
      const name = input.value.trim();
      if (!name || name === choice.name) { close(true); return; }
      input.readOnly = true;
      try {
        await invoke("nuts_rename_board", { boardId: choice.id, name });
        const current = boardChoices.find(item => item.id === choice.id);
        if (current) current.name = name;
        choice.name = tab.textContent = name;
        close(form.isConnected && document.activeElement === input);
      } catch (error) {
        report(error);
        input.readOnly = false;
        if (document.activeElement !== input) close(false);
      }
    };
  }

  async function deleteEmptyBoard(choice, button) {
    if (button.disabled) return;
    if (boardChoices.length <= 1) {
      notify(copy("至少保留一个白板。", "Keep at least one board."));
      return;
    }
    button.disabled = true;
    const canDelete = checkOnly => invoke("nuts_remove_empty_board", { boardId: choice.id, checkOnly });
    const occupied = () => notify(copy("白板内还有内容，无法删除。", "Board still has content and cannot be deleted."));
    try {
      if (!await canDelete(true)) { occupied(); return; }
      const confirmed = await confirm({
        title: copy("删除白板", "Delete board"),
        message: copy(`确定删除「${boardLabel(choice)}」？`, `Delete “${boardLabel(choice)}”?`),
        cancelText: copy("取消", "Cancel"),
        confirmText: copy("删除白板", "Delete board"),
        danger: true,
      });
      if (!confirmed) return;
      if (!await canDelete(false)) { occupied(); return; }
      boardChoices = boardChoices.filter(item => item.id !== choice.id);
      renderBoardList();
      if (boardId === choice.id) await switchBoard(boardChoices[0].id);
      boardList.querySelector('[aria-current="page"]')?.focus();
    } catch (error) {
      report(error);
    } finally {
      button.disabled = false;
    }
  }

  function renderBoardList() {
    boardList.replaceChildren();
    for (const choice of boardChoices) {
      const entry = document.createElement("div");
      entry.className = "nuts-board-tab-entry";
      const tab = document.createElement("button");
      tab.type = "button";
      tab.className = "nuts-board-tab";
      tab.dataset.boardId = choice.id;
      tab.textContent = boardLabel(choice);
      tab.title = tabGestureLabel();
      entry.append(tab);
      let held = false;
      tab.onclick = () => {
        if (held) { held = false; return; }
        switchBoard(choice.id).catch(report);
      };
      {
        const remove = document.createElement("button");
        remove.type = "button";
        remove.className = "nuts-board-delete";
        remove.inert = true;
        const label = copy("删除白板", "Delete board");
        remove.title = label;
        remove.setAttribute("aria-label", label);
        remove.innerHTML = '<svg viewBox="0 0 16 16" width="12" height="12" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" aria-hidden="true"><path d="m4 4 8 8m0-8-8 8"/></svg>';
        let hideTimer;
        let hoveringDelete = false;
        const clearHideTimer = () => clearTimeout(hideTimer);
        const hideRemove = () => {
          clearHideTimer();
          hoveringDelete = false;
          remove.inert = true;
        };
        const scheduleHide = () => {
          clearHideTimer();
          if (remove.inert || hoveringDelete || document.activeElement === remove) return;
          hideTimer = setTimeout(() => {
            if (!remove.disabled) hideRemove();
          }, 4000);
        };
        remove.onpointerenter = event => {
          if (event.pointerType === "touch") return;
          hoveringDelete = true;
          clearHideTimer();
        };
        remove.onpointerleave = () => {
          hoveringDelete = false;
          scheduleHide();
        };
        remove.onfocus = clearHideTimer;
        remove.onclick = async () => {
          await deleteEmptyBoard(choice, remove);
          scheduleHide();
        };
        const startRename = () => {
          hideRemove();
          editBoardName(choice, tab);
        };
        tab.ondblclick = startRename;
        let timer, origin;
        const stop = () => clearTimeout(timer);
        tab.onpointerdown = event => {
          if (event.button !== 0) return;
          held = false;
          origin = [event.clientX, event.clientY];
          stop();
          timer = setTimeout(() => {
            held = true;
            remove.inert = false;
            scheduleHide();
          }, 500);
        };
        tab.onpointermove = event => {
          if (origin && Math.hypot(event.clientX - origin[0], event.clientY - origin[1]) > 6) stop();
        };
        tab.onpointerup = tab.onpointerleave = tab.onpointercancel = stop;
        tab.oncontextmenu = event => { if (held) event.preventDefault(); };
        entry.onkeydown = event => {
          if (event.target === tab && event.key === "F2") { event.preventDefault(); startRename(); }
          if (event.target === tab && event.key === "Delete") {
            event.preventDefault();
            remove.inert = false;
            remove.focus();
          }
          if (event.key === "Escape" && !remove.inert && !remove.disabled) {
            hideRemove();
            tab.focus();
          }
        };
        entry.onfocusout = event => {
          if (event.relatedTarget && !entry.contains(event.relatedTarget) && !remove.disabled) hideRemove();
          else if (event.target === remove && event.relatedTarget) queueMicrotask(scheduleHide);
        };
        entry.append(remove);
      }
      boardList.append(entry);
    }
    updateCurrentBoardTab();
  }

  async function switchBoard(id) {
    if (id === boardId) return;
    hideGestureHint();
    flushViewport();
    boardId = id;
    writePreference(lastBoardKey, id);
    restoreViewportOnLoad = true;
    focusIssue(null);
    gesture = null;
    marquee.hidden = true;
    selected.clear();
    cards.clear();
    cardLayer.replaceChildren();
    groupLayer.replaceChildren();
    cameraX = cameraY = 0;
    setZoom(1);
    paintSelection();
    updateCurrentBoardTab();
    onBoardChange();
    await reload();
  }
  let defaultSceneName = "";
  function setNewBoardSectionOpen(toggle, preview, open) {
    toggle.setAttribute("aria-expanded", String(open));
    preview.hidden = !open;
  }
  boardRuleToggle.onclick = () => setNewBoardSectionOpen(boardRuleToggle, boardRulePreview, boardRulePreview.hidden);
  boardSkillToggle.onclick = () => setNewBoardSectionOpen(boardSkillToggle, boardSkillPreview, boardSkillPreview.hidden);

  function showNewBoardPreset(option) {
    const preset = option.preset;
    boardRulePreview.textContent = (newBoardRules ?? preset.rules) || copy("暂无规则", "No rules yet");
    boardRuleToggle.textContent = newBoardRules === null
      ? copy("默认规则", "Default rules")
      : copy("待导入规则", "Rules to import");
    boardRuleToggle.title = boardRuleToggle.textContent;
    const builtins = skills.sceneSkills(preset.skill)
      .filter(skill => !newBoardSkills.has(skill.id.toLowerCase()));
    const imported = skills.fileSkills([...newBoardSkills.values()]);
    const items = [...builtins, ...imported];
    boardSkillToggle.textContent = imported.length
      ? copy("白板 Skills", "Board Skills")
      : copy("默认 Skills", "Default Skills");
    boardSkillToggle.title = boardSkillToggle.textContent;
    boardSkillPreview.replaceChildren(items.length ? skills.preview(items) : copy("暂无 Skills", "No Skills yet"));
  }
  function applyScene(option) {
    if (!option) return;
    if (!boardName.value || boardName.value === defaultSceneName) boardName.value = option.label;
    defaultSceneName = option.label;
    sceneAbout.textContent = option.preset.about;
    showNewBoardPreset(option);
  }
  function setNewBoardBusy(busy) {
    createBoard.disabled = boardImportRules.disabled = boardImportSkill.disabled = busy;
    document.getElementById("nutsNewBoardCancel").disabled = busy;
  }
  async function selectNewBoardFile(kind) {
    if (createBoard.disabled) return;
    setNewBoardBusy(true);
    boardError.textContent = "";
    try {
      if (kind === "rules") {
        const text = await invoke("nuts_import_rules");
        if (text === null) return;
        newBoardRules = text;
        setNewBoardSectionOpen(boardRuleToggle, boardRulePreview, true);
        boardRulePreview.scrollTop = 0;
      } else {
        const skill = await invoke("nuts_choose_board_skill");
        if (skill === null) return;
        newBoardSkills.set(skill.id.toLowerCase(), skill);
        setNewBoardSectionOpen(boardSkillToggle, boardSkillPreview, true);
      }
      showNewBoardPreset(sceneSelect.selected);
    } catch (error) {
      boardError.textContent = String(error);
    } finally {
      setNewBoardBusy(false);
      (kind === "rules" ? boardImportRules : boardImportSkill).focus();
    }
  }
  boardImportRules.onclick = () => selectNewBoardFile("rules");
  boardImportSkill.onclick = () => selectNewBoardFile("skill");
  document.getElementById("nutsBoardSkills").onclick = () => skills.openBoard(boardId);
  document.getElementById("nutsOpenBoardFolder").onclick = () =>
    invoke("nuts_open_board_folder", { boardId }).catch(report);

  document.getElementById("nutsNewBoard").onclick = async () => {
    const current = boardId;
    try {
      const catalog = await getCatalog();
      if (!visible() || boardId !== current || boardDialog.open) return;
      boardForm.reset();
      newBoardRules = null;
      newBoardSkills.clear();
      setNewBoardSectionOpen(boardRuleToggle, boardRulePreview, false);
      setNewBoardSectionOpen(boardSkillToggle, boardSkillPreview, false);
      boardRulePreview.scrollTop = 0;
      boardError.textContent = "";
      sceneSelect.setOptions(catalog.scenes.map(scene => ({ value: scene.id, label: scene.name, preset: scene })));
      applyScene(sceneSelect.selected);
      boardDialog.showModal();
      boardName.focus();
    } catch (error) { report(error); }
  };

  document.getElementById("nutsBoardRules").onclick = async () => {
    const current = boardId;
    try {
      const [catalog, config] = await Promise.all([getCatalog(), invoke("nuts_board_config", { boardId: current })]);
      if (!visible() || boardId !== current || rulesDialog.open) return;
      rulesSession = { boardId: current, version: config.rules.version, savedText: config.rules.text, templates: catalog.scenes };
      defaultFormat.setOptions(formats, config.default_format === "html" ? "html" : "markdown", copy("新议题默认交付格式", "Default format for new issues"));
      ruleName.value = config.rules.name;
      ruleText.value = config.rules.text;
      setRuleImportPreview(false);
      showRuleTemplates(false);
      rulesError.textContent = "";
      ruleTemplate.setOptions(catalog.scenes.map(item => ({ label: item.name, value: item.id })), config.scene);
      rulesDialog.showModal();
      ruleText.focus();
    } catch (error) { report(error); }
  };
  function setRuleImportPreview(importing) {
    currentRules.hidden = !importing;
    document.getElementById("nutsCurrentRuleText").value = importing ? rulesSession.savedText : "";
    updateRulePreviewLabels();
  }
  function updateRulePreviewLabels() {
    button("nutsRuleTextLabel", currentRules.hidden ? "AGENTS.md" : copy("待导入规则", "Rules to import"));
    button("nutsSaveRules", currentRules.hidden ? copy("保存白板规则", "Save board rules") : copy("确认导入并保存", "Confirm import and save"));
  }
  function setRuleFileBusy(busy) {
    importRules.disabled = busy;
    exportRules.disabled = busy;
    saveRules.disabled = busy;
    ruleTemplateToggle.disabled = busy;
    document.getElementById("nutsDraftRule").disabled = busy;
    ruleText.readOnly = busy;
  }
  importRules.onclick = async () => {
    if (!rulesSession || saveRules.disabled) return;
    rulesError.textContent = "";
    setRuleFileBusy(true);
    let imported = false;
    try {
      const text = await invoke("nuts_import_rules");
      if (text === null) return;
      ruleText.value = text;
      setRuleImportPreview(true);
      showRuleTemplates(false);
      imported = true;
    } catch (error) {
      rulesError.textContent = String(error);
    } finally {
      setRuleFileBusy(false);
      (imported ? ruleText : importRules).focus();
    }
  };
  exportRules.onclick = async () => {
    if (!rulesSession || saveRules.disabled) return;
    rulesError.textContent = "";
    setRuleFileBusy(true);
    try {
      const path = await invoke("nuts_export_rules", { boardId: rulesSession.boardId });
      if (path) rulesError.textContent = copy("已导出 AGENTS.md", "Exported AGENTS.md");
    } catch (error) {
      rulesError.textContent = String(error);
    } finally {
      setRuleFileBusy(false);
      exportRules.focus();
    }
  };
  function showRuleTemplates(open) {
    ruleTemplates.hidden = !open;
    ruleTemplateToggle.setAttribute("aria-expanded", String(open));
  }
  ruleTemplateToggle.onclick = () => showRuleTemplates(ruleTemplates.hidden);
  document.getElementById("nutsDraftRule").onclick = () => {
    const template = rulesSession?.templates.find(item => item.id === ruleTemplate.value);
    if (!template) return;
    setRuleImportPreview(false);
    ruleName.value = template.name;
    ruleText.value = [
      copy("# 白板工作规则", "# Board rules"),
      template.rules,
    ].filter(Boolean).join("\n\n");
    showRuleTemplates(false);
    ruleText.focus();
  };
  document.getElementById("nutsRulesCancel").onclick = () => { if (!saveRules.disabled) rulesDialog.close(); };
  rulesDialog.addEventListener("cancel", event => { if (saveRules.disabled) event.preventDefault(); });
  document.getElementById("nutsRulesForm").onsubmit = async event => {
    event.preventDefault();
    if (!rulesSession || saveRules.disabled) return;
    saveRules.disabled = true;
    rulesError.textContent = "";
    try {
      await invoke("nuts_save_rules", { boardId: rulesSession.boardId, expected: rulesSession.version, defaultFormat: defaultFormat.value, name: ruleName.value, text: ruleText.value });
      rulesDialog.close();
    } catch (error) { rulesError.textContent = String(error); }
    finally { saveRules.disabled = false; }
  };
  document.getElementById("nutsNewBoardCancel").onclick = () => boardDialog.close();
  boardDialog.addEventListener("cancel", event => { if (createBoard.disabled) event.preventDefault(); });
  boardForm.onsubmit = async event => {
    event.preventDefault();
    if (createBoard.disabled) return;
    const name = boardName.value.trim();
    if (!name) { boardName.focus(); return; }
    setNewBoardBusy(true);
    try {
      const id = await invoke("nuts_create_board", {
        name, scene: sceneSelect.value, language: copy("zh-CN", "en-US"),
        rules: newBoardRules, skills: [...newBoardSkills.values()],
      });
      boardChoices.push({ id, name });
      renderBoardList();
      boardDialog.close();
      await switchBoard(id);
      showFirstTabHint(id);
    } catch (error) {
      if (boardDialog.open) boardError.textContent = String(error);
      else report(error);
    } finally { setNewBoardBusy(false); }
  };

  viewport.addEventListener("dblclick", event => {
    if (viewport.classList.contains("is-panning")) return;
    const card = cards.get(event.target.closest(".nuts-card")?.dataset.cardId);
    if (card && (["note", "markdown"].includes(card.kind) || systemMaterial(card) || imageKinds.has(card.kind))) {
      openMaterial(card, boardId, card.issue_id);
    } else if (card?.kind === "link") {
      invoke("open_external_url_command", { payload: { url: card.url || card.excerpt } }).catch(report);
    } else if (!event.target.closest(".nuts-card, .nuts-group")) openForm("note", point(event));
  });
  document.addEventListener("paste", event => {
    if (!visible() || page.parentElement.querySelector("dialog[open]") || event.target.closest?.("input, textarea, [contenteditable=true]")) return;
    const clipboard = event.clipboardData;
    const supportsImage = type => /^image\/(png|jpeg|gif|webp)$/.test(type);
    const image = [...(clipboard?.files || [])].find(file => supportsImage(file.type))
      || [...(clipboard?.items || [])].find(item => item.kind === "file" && supportsImage(item.type))?.getAsFile();
    const text = clipboard?.getData("text/plain").trim();
    const isWebUrl = value => /^https?:\/\/[^\s]+$/i.test(value || "");
    const webUrl = isWebUrl(text);
    let imageUrl = webUrl && /\.(png|jpe?g|gif|webp)$/i.test(text.split(/[?#]/, 1)[0]) ? text : "";
    const html = clipboard?.getData("text/html");
    if (!image && !imageUrl && html && html.length <= 64 * 1024) {
      const template = document.createElement("template");
      template.innerHTML = html;
      const images = template.content.querySelectorAll("img");
      const src = images[0]?.getAttribute("src");
      if (images.length === 1 && !template.content.textContent.trim() && isWebUrl(src)) imageUrl = src;
    }
    if (!image && !imageUrl && !webUrl) return;
    event.preventDefault();
    const destination = boardId;
    const at = origin();
    const add = async () => {
      if (image || imageUrl) {
        if (image?.size > 10 * 1024 * 1024) throw new Error(copy("图片超过 10 MB", "Image exceeds 10 MB"));
        const data = image ? await new Promise((resolve, reject) => {
          const reader = new FileReader();
          reader.onload = () => resolve(reader.result);
          reader.onerror = () => reject(reader.error);
          reader.readAsDataURL(image);
        }) : imageUrl;
        await invoke("nuts_paste_image", { boardId: destination, data, ...at });
      } else {
        await invoke("nuts_board_link", { boardId: destination, text, ...at });
      }
      if (visible() && boardId === destination) await reload();
    };
    add().catch(report);
  });
  viewport.addEventListener("click", event => {
    if (suppressClick) { suppressClick = false; return; }
    if (viewport.classList.contains("is-panning") && event.detail !== 0) return;
    const id = event.target.closest(".nuts-card")?.dataset.cardId;
    if (event.target.closest(".nuts-group") || cards.get(id)?.issue_id) return;
    if (id) {
      if (selected.has(id)) selected.delete(id);
      else selected.add(id);
    } else selected.clear();
    paintSelection();
  });
  viewport.addEventListener("focusin", event => {
    if (event.target === viewport && gesture?.issueId) return;
    const card = cards.get(event.target.closest("[data-card-id]")?.dataset.cardId);
    focusIssue(card?.issue_id || event.target.closest(".nuts-group")?.dataset.issueId);
  });
  viewport.addEventListener("focusout", event => {
    if (event.relatedTarget && !viewport.contains(event.relatedTarget)) focusIssue(null);
  });
  document.addEventListener("pointerdown", event => {
    if (focusedIssueId && !viewport.contains(event.target)) focusIssue(null);
  });
  viewport.addEventListener("pointerdown", event => {
    if (savingGroup || (event.button !== 0 && event.button !== 1)) return;
    suppressClick = false;
    const card = cards.get(event.target.closest(".nuts-card, .nuts-detach-handle")?.dataset.cardId);
    const panning = event.button === 1 || viewport.classList.contains("is-panning");
    const issueId = !card && !panning ? event.target.closest(".nuts-group")?.dataset.issueId : undefined;
    if (!panning) focusIssue(card?.issue_id || issueId);
    const members = issueId ? [...cards.values()].filter(member => member.issue_id === issueId)
      .map(member => ({ card: member, x: member.x, y: member.y })) : [];
    gesture = { id: event.pointerId, start: point(event), clientX: event.clientX, clientY: event.clientY,
      left: cameraX, top: cameraY, card, panning, additive: event.shiftKey,
      x: card?.x, y: card?.y, moved: false, issueId, members,
      detaching: !panning && Boolean(card?.issue_id && event.target.closest(".nuts-detach-handle")) };
    if (panning) event.preventDefault();
  });
  viewport.addEventListener("pointermove", event => {
    if (!gesture || gesture.id !== event.pointerId) return;
    const dx = event.clientX - gesture.clientX;
    const dy = event.clientY - gesture.clientY;
    if (!gesture.moved && Math.hypot(dx, dy) < 5) return;
    if (!gesture.moved) viewport.setPointerCapture(event.pointerId);
    gesture.moved = true;
    if (gesture.panning) {
      viewport.classList.add("is-dragging-canvas");
      cameraX = gesture.left + dx;
      cameraY = gesture.top + dy;
      paintCamera();
      return;
    }
    const end = point(event), start = gesture.start;
    if (gesture.members.length) {
      const members = gesture.members;
      gesture.dx = end.x - start.x;
      gesture.dy = end.y - start.y;
      for (const member of members) position(member.card, member.x + gesture.dx, member.y + gesture.dy);
      renderGroups();
      return;
    }
    if (gesture.card) {
      markDropIssue(gesture, event);
      position(gesture.card, gesture.x + end.x - start.x, gesture.y + end.y - start.y);
      if (gesture.detaching) {
        const allowed = canDetachAt(event);
        viewport.classList.toggle("nuts-detach-ready", allowed);
        viewport.dataset.detachHint = copy("松开后移回白板", "Release to move to the board");
      } else if (gesture.card.issue_id) renderGroups();
      return;
    }
    const x = Math.min(start.x, end.x), y = Math.min(start.y, end.y);
    const right = Math.max(start.x, end.x), bottom = Math.max(start.y, end.y);
    gesture.bounds = { x, y, right, bottom };
    Object.assign(marquee.style, { left: `${x}px`, top: `${y}px`, width: `${right - x}px`, height: `${bottom - y}px` });
    marquee.hidden = false;
  });

  function markDropIssue(current, event) {
    const frames = [...groupLayer.children];
    for (const frame of frames) frame.classList.remove("nuts-group-drop");
    current.dropIssue = undefined;
    if (!current.card || current.card.issue_id || current.panning) return;
    for (const element of document.elementsFromPoint(event.clientX, event.clientY)) {
      const frame = element.closest(".nuts-group");
      if (!frame) continue;
      current.dropIssue = frame.dataset.issueId;
      frame.classList.add("nuts-group-drop");
      break;
    }
  }

  function canDetachAt(event, moving = gesture?.card) {
    const elements = document.elementsFromPoint(event.clientX, event.clientY);
    const target = elements.find(element =>
      !moving || ![moving.node, moving.detachHandle, moving.resizeHandle, moving.usageButton]
        .some(node => node?.contains(element)));
    if (!target || !viewport.contains(target) || target.closest("button")) return false;
    return !elements.some(element => element.closest(".nuts-group"));
  }

  async function moveBackToBoard(card) {
    const right = Math.max(...[...cards.values()].map(entry => entry.x + cardWidth(entry)));
    await detach(card, right + 24, card.y);
    if (visible()) await focusCard(card.id);
  }

  async function focusCard(id) {
    const card = cards.get(id);
    if (!card) return false;
    cameraX = (viewport.clientWidth - cardWidth(card) * scale) / 2 - card.x * scale;
    cameraY = (viewport.clientHeight - cardHeight(card) * scale) / 2 - card.y * scale;
    paintCamera();
    rememberViewport();
    card.node.focus({ preventScroll: true });
    if (!matchMedia("(prefers-reduced-motion: reduce)").matches) {
      card.node.animate([{ outline: "3px solid var(--ink)" }, { outline: "3px solid transparent" }], 1400);
    }
    return true;
  }

  async function detach(card, x, y) {
    await invoke("nuts_board_detach_card", { boardId, issueId: card.issue_id, cardId: card.id, x, y });
    await reload();
    await onCardRemoved();
  }

  function restoreGesture(current) {
    if (!current?.moved || current.panning) return;
    if (current.card) position(current.card, current.x, current.y);
    for (const member of current.members) position(member.card, member.x, member.y);
    renderGroups();
  }

  async function finish(event, cancelled) {
    if (gesture?.id !== event.pointerId) return;
    const current = gesture;
    gesture = null;
    viewport.classList.remove("is-dragging-canvas", "nuts-detach-ready");
    marquee.hidden = true;
    groupLayer.querySelector(".nuts-group-drop")?.classList.remove("nuts-group-drop");
    if (!current.moved) return;
    suppressClick = true;
    if (current.panning) { rememberViewport(); return; }
    if (cancelled) { restoreGesture(current); return; }
    if (current.members.length) {
      if (!current.dx && !current.dy) return;
      savingGroup = true;
      try {
        await invoke("nuts_board_move_group", { issueId: current.issueId, dx: current.dx, dy: current.dy });
      } catch (error) {
        if (cards.get(current.members[0].card.id) === current.members[0].card) restoreGesture(current);
        report(error);
      } finally { savingGroup = false; }
    } else if (current.card && !current.panning) {
      const card = current.card;
      try {
        if (current.detaching) {
          if (canDetachAt(event, card)) await detach(card, card.x, card.y);
          else restoreGesture(current);
        } else if (current.dropIssue) {
          await invoke("nuts_board_attach_card", { boardId, issueId: current.dropIssue, cardId: card.id, x: card.x, y: card.y });
          await reload();
        } else await invoke("nuts_board_move", { id: card.id, x: card.x, y: card.y });
      }
      catch (error) { position(card, current.x, current.y); renderGroups(); report(error); }
    } else if (!current.panning && current.bounds) {
      const box = current.bounds;
      if (!current.additive) selected.clear();
      for (const card of cards.values()) {
        if (!card.issue_id && card.x < box.right && card.x + cardWidth(card) > box.x && card.y < box.bottom && card.y + cardHeight(card) > box.y) selected.add(card.id);
      }
      paintSelection();
    }
  }
  window.addEventListener("pointerup", event => finish(event, false));
  window.addEventListener("pointercancel", event => finish(event, true));
  window.addEventListener("keydown", event => {
    if (event.key === "Escape" && gesture?.detaching) {
      event.preventDefault();
      finish({ pointerId: gesture.id }, true);
    }
  });
  window.addEventListener("blur", () => { spaceDown = false; paintPan(); focusIssue(null); });

  return {
    links,
    contextMenu(target, event) {
      const destination = boardId;
      const at = event.detail === 0 && !event.clientX && !event.clientY ? origin() : point(event);
      const card = cards.get(target.closest(".nuts-card, .nuts-image-resize, .nuts-detach-handle")?.dataset.cardId);
      const issueId = card?.issue_id || target.closest(".nuts-group")?.dataset.issueId;
      const image = imageKinds.has(card?.kind);
      return {
        kind: card?.kind === "note" ? card.issue_id ? "nuts-issue-note-card" : "nuts-board-note-card"
          : card?.kind === "link" ? card.issue_id ? "nuts-issue-link-card" : "nuts-board-link-card"
          : image ? card.issue_id ? "nuts-issue-image-card" : "nuts-board-image-card"
          : card?.kind === "library" ? "nuts-library-card" : card?.issue_id ? "nuts-issue-card" : issueId ? "nuts-issue-group" : card ? "nuts-board-card" : "nuts-board",
        async run(action) {
          if (!visible() || boardId !== destination) return;
          if (card?.kind === "link" && action.includes("link")) return links.action(action, cards.get(card.id));
          if (action === "nuts-copy-image" && image) await copyImage(card, destination, card.issue_id);
          if (action === "nuts-open-image" && image) await openMaterial(card, destination, card.issue_id);
          if (action === "nuts-note") openForm("note", at, destination);
          if (action === "nuts-edit-note" && card?.kind === "note") {
            const current = cards.get(card.id);
            if (current?.kind === "note") editNote(current, destination, current.node);
          }
          if (action === "nuts-material") await chooseMaterials(destination, at);
          if (action === "nuts-fit") document.getElementById("nutsZoomFit").click();
          if (action === "nuts-detach-card" && card) await moveBackToBoard(card);
          if (action === "nuts-remove-card" && card) await confirmRemoval(destination, [card.id], card.issue_id);
          if (action === "nuts-open-issue" && issueId) await refreshIssues(issueId);
          if (action === "nuts-delete-issue" && issueId) await deleteIssue(issueId);
        },
      };
    },
    confirmRemoval,
    editNote,
    createCandidateIssue(candidate, destination) {
      if (editor) return Promise.resolve(null);
      return new Promise(resolve => {
        openForm("issue", undefined, destination, candidate);
        editor.onComplete = resolve;
      });
    },
    reload,
    current: () => boardId,
    switchBoard,
    nameFor: id => {
      const choice = boardChoices.find(choice => choice.id === id);
      return choice ? boardLabel(choice) : undefined;
    },
    prepareCaptureExit() {
      flushViewport();
      if (savingForm || composingNote) {
        document.getElementById("nutsCaptureError").textContent = composingNote
          ? copy("请先确认输入法候选文字。", "Confirm the composed text first.")
          : copy("正在保存，请稍候。", "Saving. Please wait.");
        return false;
      }
      if (editor?.kind === "note" || editor?.kind === "edit-note") closeForm();
      return true;
    },
    async capture(destination = boardId) {
      if (!visible() || boardDialog.open || rulesDialog.open) return;
      if (!boardChoices.length) boardChoices = await invoke("nuts_boards", { language: copy("zh-CN", "en-US") });
      if (destination === null || !boardChoices.some(choice => choice.id === destination)) {
        destination = captureInbox;
      }
      if (visible() && destination) openForm("note", destination === boardId ? origin() : { x: 30, y: 52 }, destination);
    },
    point,
    async locate(id, destination = boardId) {
      if (!cards.has(id)) await reload();
      return visible() && destination === boardId && focusCard(id);
    },
    localize,
    issueDropTarget(issueId, subscribe) {
      dropTarget = dropTarget.catch(() => {}).then(async () => {
        if (issueId) await subscribe();
        await invoke("nuts_board_drop_target", { active: !!issueId, issueId });
      });
      return dropTarget;
    },
    async open(listen) {
      localize();
      const next = await invoke("nuts_boards", { language: copy("zh-CN", "en-US") });
      if (!visible()) return;
      boardChoices = next;
      renderBoardList();
      dropSubscription ??= listen("nuts-board-file-drop", event => { if (visible()) addPaths(event.payload); })
        .catch(error => { dropSubscription = undefined; throw error; });
      await dropSubscription;
      if (visible()) {
        dropTarget = dropTarget.catch(() => {}).then(() => invoke("nuts_board_drop_target", { active: visible() }));
        await dropTarget;
      }
      if (!visible()) return;
      if (boardChoices.some(choice => choice.id === boardId)) {
        writePreference(lastBoardKey, boardId);
        await reload();
      } else if (boardChoices.length) await switchBoard(boardChoices[0].id);
    },
    close() {
      if (gesture?.panning && gesture.moved) rememberViewport();
      flushViewport();
      restoreViewportOnLoad = true;
      hideGestureHint();
      loading += 1;
      restoreGesture(gesture);
      focusIssue(null);
      gesture = null;
      viewport.classList.remove("is-dragging-canvas", "nuts-detach-ready");
      marquee.hidden = true;
      renderGroups();
      dropTarget = dropTarget.catch(() => {}).then(() => invoke("nuts_board_drop_target", { active: visible() }));
      return dropTarget;
    },
  };

  function localize() {
      links.toolbar();
      document.getElementById("nutsTagline").textContent = copy("随手记下，慢慢长成。", "Capture ideas. Let them grow.");
      for (const [id, label] of Object.entries({
        nutsSceneLabel: copy("从场景开始", "Start from a scene"),
        nutsBoardRules: copy("工作规则", "Board rules"),
        nutsOpenBoardFolder: copy("打开白板文件夹", "Open board folder"),
        nutsBoardSkills: copy("白板 Skill", "Board Skills"),
        nutsNewBoardImportRules: copy("导入规则", "Import rules"),
        nutsNewBoardImportSkill: copy("导入 Skill", "Import Skill"),
        nutsRulesTitle: copy("白板工作规则", "Board rules"),
        nutsRuleNameLabel: copy("规则名称", "Rule name"),
        nutsRuleTemplatesTitle: copy("查看模板", "See templates"),
        nutsRuleTemplateLabel: copy("起步模板", "Starter template"),
        nutsDraftRule: copy("载入默认规则", "Load default rules"),
        nutsRulesCancel: copy("取消", "Cancel"),
        nutsCurrentRulesLabel: copy("当前已保存规则", "Current saved rules"),
        nutsImportRules: copy("导入 Markdown", "Import Markdown"),
        nutsExportRules: copy("导出 AGENTS.md", "Export AGENTS.md"),
        nutsIssueTemplateLabel: copy("议题模板", "Issue template"),
        nutsDefaultFormatLabel: copy("新议题默认交付格式", "Default format for new issues"),
        nutsIssueFormatLabel: copy("交付格式", "Output format"),
        nutsIssueGoalLabel: copy("这次想做成什么？", "What should this produce?"),
      })) button(id, label);
      updateRulePreviewLabels();
      button("nutsNewBoard", copy("新建白板", "New board"));
      button("nutsNewBoardTitle", copy("新建白板", "New board"));
      button("nutsNewBoardLabel", copy("白板名称", "Board name"));
      button("nutsNewBoardCancel", copy("取消", "Cancel"));
      button("nutsNewBoardSubmit", copy("创建白板", "Create board"));
      button("nutsNewNote", copy("记 NUT", "New NUT"));
      button("nutsAddMarkdown", copy("添加素材", "Add materials"));
      button("nutsPan", copy("拖动画布", "Pan canvas"));
      if (pan.getAttribute("aria-pressed") === "true") pan.dataset.tooltip = copy("平移已开启 · 按住画布拖动", "Pan enabled · Drag the canvas");
      for (const [id, text] of [["nutsZoomOut", copy("缩小", "Zoom out")], ["nutsZoomIn", copy("放大", "Zoom in")]]) {
        const control = document.getElementById(id);
        control.setAttribute("aria-label", text);
        control.title = text;
      }
      button("nutsZoomFit", copy("适应内容", "Fit content"));
      zoom.title = copy("当前缩放", "Current zoom");
      zoom.setAttribute("aria-label", zoom.title);
      board.setAttribute("aria-label", copy("NUTS 白板", "NUTS board"));
      document.getElementById("nutsBoardHint").textContent = copy("双击空白记 NUT · 粘贴链接或拖入文件 · 框选或点选归拢", "Double-click to capture · Paste links or drop files · Drag a box or click cards to group");
      for (const card of cards.values()) {
        if (card.kind === "link") links.localizeCard(card);
        if (card.usageButton) labelIcon(card.usageButton, copy("图片用途", "Image use"));
        if (card.resizeHandle) labelResize(card.resizeHandle, card);
        if (card.detachHandle) labelIcon(card.detachHandle, copy("拖出议题", "Drag out of issue"));
      }
      viewport.dataset.detachHint = copy("松开后移回白板", "Release to move to the board");
      paintSelection();
      renderBoardList();
  }
};
