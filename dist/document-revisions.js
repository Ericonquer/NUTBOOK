// This function runs inside the original HTML page's native child WebView.
function installRevisionPins(itemId, nonce, points, marking, english) {
  window.__nutbookRevisionMarkerOff?.();
  const controller = new AbortController();
  const options = { capture: true, signal: controller.signal };
  const surface = document.createElement("div");
  const shadow = surface.attachShadow({ mode: "open" });
  surface.style.cssText = "all:initial;position:fixed;inset:0;z-index:2147483647;pointer-events:none";
  document.documentElement.append(surface);
  const cursor = document.createElement("style");
  if (marking) cursor.textContent = "html,html *{cursor:crosshair!important}";
  document.documentElement.append(cursor);
  const tell = async point => {
    const payload = { itemId, nonce, point };
    if (window.__TAURI_INTERNALS__?.invoke) {
      try { await window.__TAURI_INTERNALS__.invoke("document_revision_point", payload); return; }
      catch (_) { /* Some child surfaces only expose the native title bridge. */ }
    }
    const original = document.title;
    const message = "__NUTBOOK_REVISION_POINT__:" + JSON.stringify(payload);
    window.__nutbookRevisionTitleAck = () => {
      if (document.title === message) document.title = original;
    };
    document.title = message;
  };
  function resolve(target) {
    try { return target.selector ? document.querySelector(target.selector) : null; }
    catch (_) { return null; }
  }
  const tip = document.createElement("span");
  tip.hidden = true;
  tip.setAttribute("aria-hidden", "true");
  tip.style.cssText = "position:absolute;z-index:1;padding:5px 8px;border-radius:8px;background:rgba(24,24,28,.94);color:white;font:10px/1 system-ui;white-space:nowrap;pointer-events:none";
  shadow.append(tip);
  const hideTip = () => { tip.hidden = true; };
  function showTip(pin) {
    tip.textContent = pin.getAttribute("aria-label");
    tip.hidden = false;
    const rect = pin.getBoundingClientRect();
    tip.style.left = Math.max(4, Math.min(rect.left + (rect.width - tip.offsetWidth) / 2, innerWidth - tip.offsetWidth - 4)) + "px";
    tip.style.top = (rect.bottom + tip.offsetHeight + 6 <= innerHeight ? rect.bottom + 6 : rect.top - tip.offsetHeight - 6) + "px";
  }
  const pins = [];
  const outline = document.createElement("span");
  outline.style.cssText = "display:none;position:absolute;box-sizing:border-box;border:2px solid;pointer-events:none";
  shadow.append(outline);
  // Keep hover separate from the selected pin and out of the document layout.
  const hover = outline.cloneNode(false);
  hover.style.borderColor = "#3276dc";
  hover.style.boxShadow = "0 0 0 1px #ffffffb3";
  hover.setAttribute("aria-hidden", "true");
  shadow.prepend(hover);
  let pointer;
  let hoverFrame = 0;
  function clearHover() {
    pointer = null;
    cancelAnimationFrame(hoverFrame);
    hoverFrame = 0;
    hover.style.display = "none";
  }
  function drawHover() {
    hoverFrame = 0;
    const el = document.elementFromPoint(pointer.x, pointer.y);
    if (!el || el === surface) { clearHover(); return; }
    const rect = el.getBoundingClientRect();
    Object.assign(hover.style, {
      display: rect.width && rect.height ? "block" : "none",
      left: rect.left + "px", top: rect.top + "px",
      width: rect.width + "px", height: rect.height + "px"
    });
  }
  function scheduleHover() {
    if (pointer && !hoverFrame) hoverFrame = requestAnimationFrame(drawHover);
  }
  let selected;
  let frame = 0;
  function layout() {
    frame = 0;
    for (const { pin, target } of pins) {
      const el = resolve(target);
      const rect = el?.getBoundingClientRect();
      const x = rect ? rect.left + rect.width * target.rx : target.x - scrollX;
      const y = rect ? rect.top + rect.height * target.ry : target.y - scrollY;
      pin.style.left = x + "px";
      pin.style.top = y + "px";
      pin.hidden = target.hash !== location.hash;
      if (selected === target.id) {
        outline.style.display = rect && !pin.hidden ? "block" : "none";
        if (rect) Object.assign(outline.style, {
          left: rect.left + "px", top: rect.top + "px", width: rect.width + "px",
          height: rect.height + "px", borderColor: pin.style.backgroundColor
        });
      }
    }
  }
  const schedule = () => { hideTip(); scheduleHover(); if (!frame) frame = requestAnimationFrame(layout); };
  const resize = new ResizeObserver(schedule);
  resize.observe(document.documentElement);
  for (const { target, number, fill } of points) {
    const pin = document.createElement("button");
    pin.textContent = String(number);
    pin.setAttribute("aria-label", (english ? "Annotation " : "标注 ") + number);
    pin.onpointerenter = () => showTip(pin);
    pin.onpointerleave = hideTip;
    pin.onfocus = () => { if (pin.matches(":focus-visible")) showTip(pin); };
    pin.onblur = hideTip;
    pin.style.cssText = "position:absolute;transform:translate(-50%,-50%);pointer-events:auto;cursor:pointer;border:2px solid white;border-radius:16px;min-width:23px;height:23px;background:#27272a;color:white;font:600 12px system-ui;box-shadow:0 1px 5px #0005";
    pin.style.backgroundColor = fill;
    pin.style.color = "#222";
    pin.onclick = () => { hideTip(); selected = target.id; layout(); tell({ action: "select", id: target.id }); };
    shadow.append(pin);
    pins.push({ pin, target });
    if (target.selector) {
      const el = resolve(target);
      if (el) resize.observe(el);
    }
  }
  layout();
  addEventListener("scroll", schedule, options);
  addEventListener("resize", schedule, options);
  addEventListener("hashchange", schedule, options);
  window.__nutbookRevisionLocate = id => {
    const entry = pins.find(entry => entry.target.id === id);
    if (!entry) return;
    const { target, pin } = entry;
    selected = target.id;
    if (target.hash !== location.hash) location.hash = target.hash;
    const el = resolve(target);
    if (el) el.scrollIntoView({ block: "center", inline: "nearest" });
    else scrollTo(target.x - innerWidth / 2, target.y - innerHeight / 2);
    layout();
    for (const entry of pins) entry.pin.style.outline = "";
    pin.style.outline = "2px solid #222";
    pin.focus({ preventScroll: true });
  };
  window.__nutbookRevisionMarkerOff = () => {
    controller.abort();
    clearHover();
    cancelAnimationFrame(frame);
    resize.disconnect();
    cursor.remove();
    surface.remove();
    delete window.__nutbookRevisionLocate;
    delete window.__nutbookRevisionMarkerOff;
  };
  if (!marking) return;
  addEventListener("pointermove", event => {
    if (event.pointerType === "touch" || event.composedPath().includes(surface)) {
      clearHover();
      return;
    }
    pointer = { x: event.clientX, y: event.clientY };
    scheduleHover();
  }, options);
  addEventListener("pointerout", event => {
    if (!event.relatedTarget || event.relatedTarget === surface) clearHover();
  }, options);
  addEventListener("pointercancel", clearHover, options);
  addEventListener("blur", clearHover, { signal: controller.signal });
  addEventListener("keydown", event => {
    if (event.key === "Escape") { clearHover(); cursor.remove(); tell({ action: "pause" }); }
  }, options);
  addEventListener("click", event => {
    if (event.composedPath().includes(surface) || !(event.target instanceof Element)) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    const el = event.target;
    const path = [];
    for (let node = el; node; node = node.parentElement) {
      if (node.id && document.getElementById(node.id) === node) { path.unshift("#" + CSS.escape(node.id)); break; }
      const index = node.parentElement ? Array.prototype.indexOf.call(node.parentElement.children, node) + 1 : 1;
      path.unshift(node.localName + ":nth-child(" + index + ")");
    }
    const rect = el.getBoundingClientRect();
    const selector = path.join(">");
    tell({ kind: "point", x: event.pageX, y: event.pageY, hash: location.hash.slice(0, 256),
      selector: selector.length < 1024 ? selector : "", rx: (event.clientX - rect.left) / (rect.width || 1),
      ry: (event.clientY - rect.top) / (rect.height || 1), tag: el.tagName, elementId: el.id.slice(0, 160),
      quote: (el.innerText || el.getAttribute("alt") || "").trim().slice(0, 320) });
  }, options);
}

window.NutbookRevisions = {
  create(host) {
    const running = new Map();
    let current;
    const key = tab => tab.nutsReview ? `nuts.html.review.${tab.nutsReview.issue.id}.${tab.nutsReview.draft.version}` : "nutbook.document-revision." + (tab.item?.filePath || tab.id);
    const text = (zh, en) => host.english() ? en : zh;
    const editableReview = ({ issue, draft }) =>
      issue.status === "review" && !issue.archived_at && issue.latest_version === draft.version;
    const load = tab => JSON.parse(localStorage.getItem(key(tab)) || '{"notes":[]}');
    const save = (tab, state) => {
      delete state.returned;
      state.notes.forEach((note, index) => { note.number = index + 1; });
      localStorage.setItem(key(tab), JSON.stringify(state));
    };
    const removeEmpty = tab => {
      const state = load(tab);
      state.notes = state.notes.filter(note => note.text.trim() || note.originalText?.trim());
      save(tab, state);
    };
    const colors = window.NutbookReviewColors;
    const el = (tag, value, className) => {
      const node = document.createElement(tag);
      if (value) node.textContent = value;
      if (className) node.className = className;
      return node;
    };
    const button = (label, click, primary) => {
      const node = el("button", label, primary ? "button button-primary" : "button");
      node.type = "button";
      node.onclick = click;
      return node;
    };
    const script = (tab, script) => host.invoke("eval_html_runtime_script_command", { itemId: tab.id, script });
    function notes(tab) {
      return load(tab).notes;
    }
    function select(id, locate) {
      if (!current) return;
      const { pane, html, tab } = current;
      current.selected = id;
      current.palette.sync();
      const row = [...pane.querySelectorAll("[data-note]")].find(row => row.dataset.note === id);
      if (!row) return;
      pane.querySelector("[aria-current]")?.removeAttribute("aria-current");
      row.setAttribute("aria-current", "true");
      row.scrollIntoView({ block: "nearest" });
      if (!locate) { row.querySelector("textarea,button")?.focus({ preventScroll: true }); return; }
      if (html) void script(tab, "window.__nutbookRevisionLocate?.(" + JSON.stringify(id) + ")");
      else {
        const pin = [...document.querySelectorAll(".revision-pin")].find(pin => pin.dataset.revisionId === id);
        if (pin) { pin.scrollIntoView({ block: "center" }); pin.focus({ preventScroll: true }); }
        else current.status.textContent = text("原文位置已变动", "Original passage has moved");
      }
    }
    function syncEditor(tab) {
      if (current?.tab !== tab || current.html) return;
      host.editor(tab)?.setRevisionNotes(notes(tab).filter(note => note.target.kind !== "whole"), id => select(id, false));
    }
    function markers(session) {
      if (!session.html) { syncEditor(session.tab); return; }
      const points = [...(session.history || []), ...notes(session.tab)].filter(note => note.target.kind === "point").map(({ target, number, color }) => ({ target, number, fill: colors.fill(color) }));
      const args = [session.tab.id, session.nonce, points, session.marking && !session.locked && !session.modeButton?.disabled, host.english()];
      return script(session.tab, "(" + installRevisionPins.toString() + ")(..." + JSON.stringify(args) + ")")
        .catch(error => host.feedback(session.tab, host.error(error)));
    }
    function close() {
      if (!current) return;
      const { tab, pane, picker, html } = current;
      clearInterval(current.reviewTimer);
      current = null;
      removeEmpty(tab);
      colors.hideTooltip();
      picker?.destroy();
      pane.remove();
      if (html) { void script(tab, "window.__nutbookRevisionMarkerOff?.()"); }
      else host.editor(tab)?.setRevisionNotes([], null);
    }
    const withDraft = (tab, task) => host.withDraft ? host.withDraft(tab, task) : task();

    async function apply(tab, id) {
      await withDraft(tab, async markdownDraft => {
        const result = await host.invoke("apply_document_revision", { itemId: tab.id, revisionId: id, markdownDraft });
        const state = load(tab);
        if (state.candidate === id) delete state.candidate;
        state.notes = [];
        delete state.failed;
        save(tab, state);
        await host.refresh(tab, result, markdownDraft).catch(error => host.feedback(tab, host.error(error)));
      });
    }
    async function dispatch(session) {
      const { tab, picker } = session;
      const provider = picker?.value;
      const batch = notes(tab);
      if (!provider || !batch.length || running.has(tab.id) || batch.some(note => note.editing)) return;
      const round = { provider, count: batch.length, stage: "starting", cancelling: false };
      running.set(tab.id, round);
      const previous = load(tab);
      delete previous.interrupted;
      delete previous.failed;
      save(tab, previous);
      session.provider = "";
      paint(session);
      try {
        // Capture the base while the editor is locked, then release it while the agent works.
        const markdownDraft = await withDraft(tab, draft => draft);
        const id = await host.invoke("dispatch_document_revision", { itemId: tab.id, provider, markdownDraft, annotations: batch.map(({ target, text, number }) => ({ target: { ...target, number }, text })) });
        const state = load(tab);
        state.candidate = id;
        save(tab, state);
        round.stage = "writing";
        paint(current?.tab === tab ? current : null);
        await apply(tab, id);
      } catch (error) {
        const latest = load(tab);
        const problem = host.error(error);
        if (!latest.candidate) {
          latest.failed = round.cancelling ? "cancelled" : problem.includes("HTML_REVISION_TIMED_OUT") ? "timeout" : true;
        }
        save(tab, latest);
        if (!round.cancelling) {
          host.feedback(tab, latest.failed === "timeout"
            ? text("Agent 超过 10 分钟未交回 HTML 修订稿。意见已保留，可重新派发。", "The Agent did not return the HTML revision within 10 minutes. Your comments are available to dispatch again.")
            : problem);
        }
      }
      finally { running.delete(tab.id); paint(current?.tab === tab ? current : null); }
    }
    function paint(session, focusId) {
      if (!session || session !== current) return;
      const { tab, list, footer, status, notice, modeButton } = session;
      colors.hideTooltip();
      session.picker?.destroy();
      list.replaceChildren();
      footer.replaceChildren();
      const state = load(tab);
      const entries = notes(tab);
      const previous = session.history || [];
      const round = running.get(tab.id);
      const locked = Boolean(round || state.candidate || session.sending || (tab.nutsReview && (session.historyError || !editableReview(tab.nutsReview))));
      const providerName = round?.provider === "codex" ? "Codex" : "WorkBuddy";
      notice.hidden = !round && !state.failed && !state.interrupted;
      notice.replaceChildren();
      if (round) {
        const working = text(
          `${providerName} 正在根据本轮 ${round.count} 条意见修订。新版返回后，可以继续添加意见。`,
          `${providerName} is working on ${round.count} comments. You can add more comments after the new version returns.`
        );
        const message = session.html ? ({
          starting: text(`正在准备资料并启动 ${providerName}…`, `Preparing materials and starting ${providerName}…`),
          reconnecting: text("正在重新连接模型服务…", "Reconnecting to the model service…"),
          writing: text("修订稿已返回，正在写回原文件…", "Revision returned. Writing it to the original file…"),
        }[round.stage] || text(
          `${providerName} 正在修订 ${round.count} 条意见。返回后可继续标注。`,
          `${providerName} is revising ${round.count} comments. Add more after it returns.`
        )) : working;
        notice.append(el("span", round.cancelling ? text("正在取消本轮修订…", "Cancelling this revision…") : message));
        if (session.html && round.stage !== "writing") {
          const cancel = button(text("取消本轮", "Cancel revision"), async () => {
            round.cancelling = true;
            paint(session);
            try {
              await host.invoke("cancel_html_document_revision", { itemId: tab.id });
            } catch (error) {
              if (running.get(tab.id) !== round) return;
              round.cancelling = false;
              paint(session);
              status.textContent = host.error(error);
            }
          });
          cancel.classList.add("revision-round-cancel");
          cancel.disabled = round.cancelling;
          notice.append(cancel);
        }
      } else if (state.interrupted) {
        notice.textContent = text("上轮修订因应用重启中断。意见已保留，可重新派发。", "The previous revision was interrupted when the app restarted. Your comments are available to dispatch again.");
      } else if (state.failed) {
        notice.textContent = {
          cancelled: text("本轮修订已取消。意见已保留，可重新派发。", "The revision was cancelled. Your comments are available to dispatch again."),
          timeout: text("Agent 超过 10 分钟未交稿。意见已保留，可重新派发。", "The Agent did not return a draft within 10 minutes. Your comments are available to dispatch again."),
        }[state.failed] || text("本轮修订失败。意见已保留，可以编辑后重新派发。", "The revision failed. Your comments are available to edit and dispatch again.");
      }
      if (modeButton) modeButton.disabled = locked;
      session.locked = locked;
      session.whole.disabled = locked;
      session.palette.sync();
      status.textContent = "";
      const update = (id, fn) => {
        const latest = load(tab);
        const note = latest.notes.find(entry => entry.target.id === id);
        if (note) fn(note, latest);
        save(tab, latest);
      };
      for (const note of [...previous, ...entries]) {
        const id = note.target.id;
        const row = el("li", "", "review-comment-card");
        row.dataset.note = id;
        const wholeNote = note.target.kind === "whole";
        const link = wholeNote ? el("div") : button("", () => select(id, true));
        const excerpt = note.target.quote || (wholeNote ? text("整篇意见", "Whole document") : text("页面标注", "Page annotation"));
        colors.cardHeading(link, note.number, note.color, excerpt);
        if (session.selected === id) row.setAttribute("aria-current", "true");
        row.append(link);
        const actions = el("div", "", "revision-row-actions");
        if (locked || previous.includes(note)) {
          row.append(el("p", note.text));
          list.append(row);
          continue;
        }
        if (note.editing) {
          const input = el("textarea");
          input.maxLength = 2000;
          input.placeholder = text("写下修订意见", "Describe the revision");
          input.setAttribute("aria-label", input.placeholder);
          input.value = note.text;
          const done = button(text("保存标注", "Save annotation"), () => {
            if (!input.value.trim()) return;
            update(id, entry => { entry.text = input.value.trim(); delete entry.editing; delete entry.originalText; });
            paint(session);
          }, true);
          done.disabled = !input.value.trim();
          input.oninput = () => { update(id, entry => entry.text = input.value); done.disabled = !input.value.trim(); };
          input.onkeydown = event => {
            if (event.key === "Enter" && !event.isComposing && (event.metaKey || event.ctrlKey)) { event.preventDefault(); done.click(); }
          };
          row.append(input);
          actions.append(done);
        } else {
          row.append(el("p", note.text));

        }
        const remove = () => {
          if (session.selected === id) session.selected = null;
          update(id, (_, latest) => latest.notes = latest.notes.filter(entry => entry.target.id !== id));
          paint(session);
        };
        if (note.editing) {
          actions.prepend(button(text("取消", "Cancel"), () => {
            update(id, (entry, latest) => {
              if (typeof entry.originalText === "string") {
                entry.text = entry.originalText;
                delete entry.originalText;
                delete entry.editing;
              } else {
                latest.notes = latest.notes.filter(candidate => candidate.target.id !== id);
              }
            });
            paint(session);
          }));
        } else {
          actions.append(colors.noteActions(text, {
            edit() {
              update(id, entry => { entry.originalText = entry.text; entry.editing = true; });
              paint(session, id);
            },
            color() {
              session.colorTarget = id;
              session.palette.open();
            },
            remove
          }));
        }
        row.append(actions);
        list.append(row);
      }
      if (state.candidate && !running.has(tab.id)) {
        status.textContent = text("候选稿已保留", "Revision candidate retained");
        const perform = fn => async () => {
          try { await fn(); paint(session); } catch (error) { status.textContent = host.error(error); }
        };
        footer.append(button(text("查看候选稿", "View candidate"), async () => {
          try {
            const value = await host.invoke("document_revision_candidate", { itemId: tab.id, revisionId: state.candidate });
            const area = el("textarea"); area.readOnly = true; area.value = value; list.append(area); area.focus();
          } catch (error) { status.textContent = host.error(error); }
        }), button(text("重试写回", "Retry writeback"), perform(async () => {
          await apply(tab, state.candidate);
        })),
        button(text("放弃候选稿", "Dismiss candidate"), perform(async () => {
          await host.invoke("dismiss_document_revision", { itemId: tab.id, revisionId: state.candidate });
          const latest = load(tab); delete latest.candidate; save(tab, latest);
        })));
      } else if (tab.nutsReview) {
        const { issue, draft } = tab.nutsReview;
        if (locked) {
          status.textContent = session.sending ? text("正在提交…", "Submitting…") : text("当前版本仅供查看", "Read only");
        } else {
          const label = text("提交并开放修订", "Submit and open revision");
          const submit = button(label, async () => {
            if (session.sending) return;
            session.sending = true;
            const comments = notes(tab).map(({ text, target, color }) => ({
              text, color, target: target.kind === "point" ? target : null
            }));
            paint(session);
            try {
              await host.invoke("nuts_queue_review", { issueId: issue.id, version: draft.version, comments });
              localStorage.removeItem(key(tab));
              session.history = entries;
              await host.reviewQueued(tab);
              session.sending = false;
              if (current === session) paint(session);
            } catch (error) {
              session.sending = false;
              if (current === session) { paint(session); status.textContent = host.error(error); }
            }
          }, true);
          submit.dataset.reviewSubmit = "";
          submit.style.marginInlineStart = "auto";
          submit.disabled = !entries.length || entries.some(note => note.editing);
          footer.append(submit);
          if (!entries.length) status.textContent = text("点击页面添加标注，暂停标注后可操作页面。", "Click to annotate. Pause to interact with the page.");
        }
      } else if (!locked) {
        const field = el("div", "", "document-revision-provider");
        const label = el("span", text("派给", "Assign to"));
        label.id = "documentRevisionProviderLabel";
        const root = el("div"); root.id = "documentRevisionProvider";
        field.append(label, root);
        const send = button(text("派发 " + entries.length + " 条", "Dispatch " + entries.length), () => dispatch(session), true);
        footer.append(field, send);
        const ready = entries.length && !entries.some(note => note.editing) && !running.has(tab.id);
        session.picker = window.NutbookNutsPicker(root.id, label.id, option => {
          session.provider = option?.value; send.disabled = !ready || !session.provider;
        });
        session.provider ||= window.nutbookNutsAgent?.defaultProvider?.() || "";
        session.picker.setOptions([{ value: "codex", label: "Codex", icon: "assets/agent-icons/codex.png" }, { value: "workbuddy", label: "WorkBuddy", icon: "assets/agent-icons/workbuddy.png" }], session.provider || "", text("选择 Agent", "Choose Agent"));
        send.disabled = !ready || !session.provider;
        if (!entries.length) status.textContent = session.html ? text("点击页面添加标注", "Click the page to annotate") : text("划选正文，再点浮动工具栏的批注图标", "Select text, then click the comment icon in the floating toolbar");
      }
      if (tab.nutsReview && !session.sending && !session.historyError) {
        const { issue, draft } = tab.nutsReview;
        window.renderNutsReviewActions?.({
          issue, version: draft.version, footer, list, status, submit: locked ? null : footer.querySelector("[data-review-submit]"),
          pending: entries.length, busy: entries.some(note => note.editing), refresh: () => session.refreshReview(true)
        });
      }
      if (session.historyError) status.textContent = session.historyError;
      void markers(session);
      footer.hidden = !footer.childElementCount;
      if (focusId && session.html) void host.invoke("focus_main_webview_command").catch(console.error);
      if (focusId) list.querySelector('[data-note="' + CSS.escape(focusId) + '"] textarea')?.focus();
    }
    function add(session, target) {
      const state = load(session.tab);
      if (session.locked || running.has(session.tab.id) || state.candidate) { paint(session); return; }
      const number = Math.max(session.history?.length || 0, ...state.notes.map(note => note.number)) + 1;
      const id = crypto.randomUUID();
      state.notes.push({ number, target: { ...target, id }, color: state.defaultColor, text: "", editing: true });
      session.selected = id;
      save(session.tab, state);
      paint(session, id);
    }
    async function panel(tab, target) {
      if (!tab || host.active() !== tab) return;
      if (current?.tab !== tab) {
        close();
        const pane = el("aside", "", "document-revision-pane");
        pane.setAttribute("data-i18n-skip", "");
        const title = text("AI 标注修订", "AI revision annotations");
        pane.setAttribute("aria-label", title);
        const html = tab.preview.fileType === "html-runtime";
        const head = el("header", "", "review-toolbar");
        const exit = colors.iconControl(button("", () => {
          close();
          if (tab.nutsReview) host.setReviewCollapsed(tab, true);
        }), "close", text("关闭标注栏", "Close annotations"));
        head.append(exit);
        const list = el("ol");
        const status = el("p"); status.setAttribute("role", "status");
        const footer = el("footer");
        const notice = el("div", "", "review-round-notice");
        notice.setAttribute("role", "status");
        notice.hidden = true;
        pane.append(head, notice, list, status, footer);
        document.querySelector(".viewer-pane").append(pane);
        const session = current = { pane, tab, list, status, notice, footer, html, nonce: crypto.randomUUID(), marking: true, locked: Boolean(tab.nutsReview) };
        removeEmpty(tab);
        const whole = session.whole = colors.iconControl(button("", () => add(session, { kind: "whole" })), "whole", text("整篇意见", "Whole document"));
        const tools = el("div", "", "review-sidebar-tools");
        tools.append(whole);
        session.palette = colors.picker(text, () => {
          const state = load(tab);
          const note = state.notes.find(entry => entry.target.id === session.colorTarget);
          return { color: note ? note.color : state.defaultColor, disabled: session.locked,
            label: note ? text(`更改第 ${note.number} 条颜色`, `Change color of comment ${note.number}`) : undefined };
        }, color => {
          const state = load(tab);
          const note = state.notes.find(entry => entry.target.id === session.colorTarget);
          if (note) note.color = color;
          else state.defaultColor = color;
          save(tab, state);
          session.colorTarget = null;
          paint(session, note?.editing ? note.target.id : undefined);
        });
        session.palette.element.querySelector(".review-palette-trigger").addEventListener("click", () => {
          session.colorTarget = null;
          session.palette.sync();
        }, true);
        tools.append(session.palette.element);
        head.prepend(tools);
        if (session.html) {
          const toggle = button("", () => { session.marking = !session.marking; session.mode(); void markers(session); });
          session.mode = () => {
            colors.iconControl(toggle, session.marking ? "pause" : "mark", session.marking ? text("暂停标注", "Pause annotation") : text("继续标注", "Resume annotation"));
            toggle.setAttribute("aria-pressed", String(session.marking));
          };
          session.modeButton = toggle;
          session.mode(); tools.insertBefore(toggle, session.palette.element);
          // NUTS uses the viewer’s serialized attach and ready callback.
          if (tab.nutsReview) {
            if (tab.reviewCollapsed) host.setReviewCollapsed(tab, false);
          } else await host.syncHtml();
          if (current !== session) return;
        }
        if (tab.nutsReview) {
          const { issue, draft } = tab.nutsReview;
          // A background tab can outlive a revision, archive or saved result.
          whole.disabled = session.modeButton.disabled = true;
          const [issues, history] = await Promise.all([
            host.invoke("nuts_list"),
            host.invoke("nuts_review_history", { issueId: issue.id, version: draft.version })
          ]).catch(error => {
            session.historyError = host.error(error);
            return [[], []];
          });
          if (current !== session) return;
          session.refreshReview = async force => {
            if (current !== session || session.sending) return;
            const before = tab.nutsReview.issue;
            if (!force && !["open", "claimed"].includes(before.status)) return;
            const latest = (await host.invoke("nuts_list")).find(entry => entry.id === issue.id);
            if (current !== session || !latest || tab.nutsReview.issue !== before) return;
            if (force || latest.status !== before.status || latest.latest_version !== before.latest_version || latest.archived_at !== before.archived_at) {
              tab.nutsReview.issue = latest;
              paint(session);
            }
          };
          session.reviewTimer = setInterval(() => session.refreshReview(false).catch(() => {}), 3500);
          const latest = issues.find(entry => entry.id === issue.id);
          if (latest) tab.nutsReview.issue = latest;
          else session.historyError ||= text("议题不可用", "Issue unavailable");
          if (history.length && !notes(tab).length) {
            const restored = history.map(({target, text, color}, i) => ({
              number: i+1, text, color, target: target || { kind: "whole", id: crypto.randomUUID() }
            }));
            if (!session.historyError && editableReview(tab.nutsReview)) {
              save(tab, { ...load(tab), notes: restored });
            } else session.history = restored;
          }
        } else if (!running.has(tab.id)) {
          const pending = await host.invoke("pending_document_revision", { itemId: tab.id }).catch(() => undefined);
          if (current !== session) return;
          const latest = load(tab);
          if (pending !== undefined && !running.has(tab.id)) {
            latest.candidate = pending?.candidate;
            latest.interrupted = pending?.interrupted === true;
            save(tab, latest);
          }
        }
      }
      if (target) add(current, target);
      else { if (current.html) { current.marking = true; current.mode(); } paint(current); }
    }
    host.listen("document-revision-point", ({ payload }) => {
      const s = current;
      if (!s?.html || payload?.nonce !== s.nonce || payload.itemId !== s.tab.id || host.active() !== s.tab) return;
      const p = payload.point;
      if (p?.action === "pause") { s.marking = false; s.mode(); void markers(s); }
      else if (p?.action === "select") {
        void host.invoke("focus_main_webview_command").catch(console.error);
        select(p.id, false);
      }
      else if (p?.kind === "point" && s.marking && Number.isFinite(p.x) && Number.isFinite(p.y)) add(s, p);
    }).catch(console.error);
    host.listen("document-revision-progress", ({ payload }) => {
      const round = running.get(payload?.itemId);
      if (!round || round.stage === "writing" || !["working", "reconnecting"].includes(payload.stage)) return;
      round.stage = payload.stage;
      if (current?.tab.id === payload.itemId) paint(current);
    }).catch(console.error);
    return {
      panel, syncEditor,
      isOpen: tab => current?.tab === tab,
      syncHtmlMarkers(itemId) {
        if (current?.html && current.tab.id === itemId && host.active() === current.tab) void markers(current);
      },
      syncTab(tab) { if (current && current.tab !== tab) close(); }
    };
  }
};
