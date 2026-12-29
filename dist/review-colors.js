window.NutbookReviewColors = (() => {
  const palette = {
    yellow: ["黄", "Yellow", "#fde68a"],
    blue: ["蓝", "Blue", "#bfdbfe"],
    green: ["绿", "Green", "#bbf7d0"],
    pink: ["粉", "Pink", "#fbcfe8"],
    purple: ["紫", "Purple", "#ddd6fe"]
  };
  const key = value => Object.hasOwn(palette, value) ? value : "yellow";
  const fill = value => palette[key(value)][2];
  const tooltipControls = new WeakSet();

  function hideTooltip() {
    if (window.__nutbookChipTipController?.activeBadge?.hasAttribute("data-review-tooltip")) {
      window.__nutbookChipTipController.hide();
    }
  }

  function labelControl(node, label) {
    node.removeAttribute("title");
    node.setAttribute("aria-label", label);
    node.dataset.reviewTooltip = label;
    if (!tooltipControls.has(node)) {
      tooltipControls.add(node);
      const show = () => window.__nutbookChipTipController?.show(node, node.dataset.reviewTooltip, { preferBelow: node.dataset.reviewTooltipPlacement !== "above" });
      const hide = () => {
        if (window.__nutbookChipTipController?.activeBadge === node) hideTooltip();
      };
      node.addEventListener("pointerenter", show);
      node.addEventListener("pointerleave", hide);
      node.addEventListener("focus", () => { if (node.matches(":focus-visible")) show(); });
      node.addEventListener("blur", hide);
      node.addEventListener("click", hide);
      node.addEventListener("keydown", event => { if (event.key === "Escape") hide(); });
    }
    return node;
  }

  function cardHeading(node, number, color, excerpt) {
    node.classList.add("revision-location");
    const badge = document.createElement("span");
    badge.className = "review-number";
    badge.style.backgroundColor = fill(color);
    badge.textContent = String(number);
    const label = document.createElement("span");
    label.textContent = excerpt;
    node.replaceChildren(badge, label);
  }

  function iconControl(node, icon, label) {
    const paths = {
      back: '<path d="m9 5-5 5 5 5M4 10h12"/>',
      dropdown: '<path d="m5.5 8 4.5 4.5L14.5 8"/>',
      edit: '<path d="m4 13 9-9 3 3-9 9-4 1 1-4Zm7-7 3 3"/>',
      color: '<path d="M10 2.5a7.5 7.5 0 1 0 0 15h1.3a1.6 1.6 0 0 0 1.1-2.8 1 1 0 0 1 .7-1.7h2.2c1.7 0 2.2-1.1 2.2-2.6A7.5 7.5 0 0 0 10 2.5Z"/><path d="M6 8h.1M9 5.7h.1M13 6.4h.1M5.9 11.5H6"/>',
      selection: '<path d="M3 4h14M3 8h8m2 6h6m-3-3v6"/>',
      remove: '<path d="M4 6h12M8 6V3h4v3M6 6l1 11h6l1-11M9 9v5m2-5v5"/>',
      star: '<path d="M10 2.5 12.2 7.8 17.5 10l-5.3 2.2-2.2 5.3-2.2-5.3L2.5 10l5.3-2.2L10 2.5Z"/>',
      whole: '<path d="M4 3h8l4 4v10H4zM8 11h5m-2.5-2.5v5"/>',
      close: '<path d="m6 6 8 8m0-8-8 8"/>',
      pause: '<path d="M7 5v10m6-10v10"/>',
      mark: '<circle cx="10" cy="10" r="4"/><path d="M10 2v4m0 8v4M2 10h4m8 0h4"/>',
      more: '<path stroke-width="2.5" d="M4 10h.1m5.9 0h.1m5.9 0h.1"/>'
    };
    node.classList.add("review-icon-control");
    labelControl(node, label);
    node.innerHTML = `<svg width="18" height="18" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${paths[icon]}</svg>`;
    return node;
  }
  function noteActions(copy, actions) {
    const row = document.createElement("div");
    row.className = "review-note-actions";
    const toggle = iconControl(document.createElement("button"), "more", copy("更多", "More"));
    toggle.type = "button";
    const icons = document.createElement("div");
    icons.className = "review-note-icons";
    function setOpen(open) {
      toggle.setAttribute("aria-expanded", String(open));
      icons.hidden = !open;
    }
    toggle.onclick = () => setOpen(icons.hidden);
    row.onkeydown = event => {
      if (event.key !== "Escape" || icons.hidden) return;
      event.preventDefault();
      event.stopPropagation();
      setOpen(false);
      toggle.focus();
    };
    for (const [icon, zh, en, action] of [
      ["edit", "编辑", "Edit", actions.edit],
      ["color", "更改颜色", "Change color", actions.color],
      ["remove", "移除", "Remove", actions.remove]
    ]) {
      const control = iconControl(document.createElement("button"), icon, copy(zh, en));
      control.type = "button";
      control.onclick = () => {
        toggle.focus();
        setOpen(false);
        action();
      };
      icons.append(control);
    }
    setOpen(false);
    row.append(toggle, icons);
    return row;
  }

  function picker(copy, read, change) {
    const wrapper = document.createElement("div");
    wrapper.className = "review-color-picker";
    const trigger = document.createElement("button");
    trigger.type = "button";
    trigger.className = "review-palette-trigger";
    trigger.innerHTML = '<svg aria-hidden="true" viewBox="0 0 20 20" width="17" height="17" fill="none" stroke="currentColor" stroke-width="1.5"><path d="M10 2.5a7.5 7.5 0 1 0 0 15h1.3a1.6 1.6 0 0 0 1.1-2.8 1 1 0 0 1 .7-1.7h2.2c1.7 0 2.2-1.1 2.2-2.6A7.5 7.5 0 0 0 10 2.5Z"/><path stroke-linecap="round" d="M6 8h.1M9 5.7h.1M13 6.4h.1M5.9 11.5H6"/></svg><span aria-hidden="true"></span>';
    const popover = document.createElement("div");
    popover.setAttribute("popover", "auto");
    popover.className = "review-color-swatches";
    trigger.setAttribute("aria-haspopup", "true");
    trigger.setAttribute("aria-expanded", "false");
    const buttons = Object.entries(palette).map(([id, [zh, en, color]]) => {
      const swatch = document.createElement("button");
      swatch.type = "button";
      labelControl(swatch, copy(zh, en));
      swatch.style.setProperty("--swatch", color);
      swatch.onclick = () => {
        popover.hidePopover();
        change(id);
        sync();
        trigger.focus();
      };
      popover.append(swatch);
      return [id, swatch];
    });
    function sync() {
      const selection = read();
      const color = key(selection.color);
      labelControl(trigger, selection.label || copy("批注颜色", "Annotation color"));
      trigger.lastElementChild.style.backgroundColor = fill(color);
      trigger.disabled = Boolean(selection.disabled);
      for (const [id, swatch] of buttons) swatch.setAttribute("aria-pressed", String(id === color));
      if (trigger.disabled && popover.matches(":popover-open")) popover.hidePopover();
    }
    function open() {
      if (trigger.disabled) return;
      sync();
      const rect = trigger.getBoundingClientRect();
      popover.style.left = Math.max(8, Math.min(rect.left, innerWidth - 180)) + "px";
      popover.style.top = rect.bottom + 5 + "px";
      popover.showPopover();
      popover.querySelector('[aria-pressed="true"]')?.focus();
    }
    trigger.onclick = () => {
      if (popover.matches(":popover-open")) { popover.hidePopover(); return; }
      open();
    };
    popover.addEventListener("toggle", () => trigger.setAttribute("aria-expanded", String(popover.matches(":popover-open"))));
    wrapper.append(trigger, popover);
    sync();
    return { element: wrapper, sync, open };
  }
  return { key, fill, palette, picker, iconControl, labelControl, hideTooltip, cardHeading, noteActions };
})();
