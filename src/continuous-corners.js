// Apply the same two tangent cubics to app chrome in every host WebView.
// Install scoped style rules once, never watch the editor DOM or measure cards.
((hosts, sheets) => {
  const angle = Math.PI / 4;
  const t = Math.tan(angle / 2);
  const c = 1 - t;
  const b = c + 1.5 * t * t / Math.sin(angle);
  const d = 1 - Math.cos(angle);
  const turns = [[2, 0], [b, 0], [c, 0], [d, d], [0, c], [0, b], [0, 2]];
  const fixed = n => Number(n.toFixed(4));
  // Walk clockwise from the top edge. Each turn starts two radii from
  // the vertex and meets its mirror on the 45-degree diagonal.
  function corners(point, line, curve) {
    return [0, 1, 2, 3].map(i => {
      const [start, p, q, mid, u, v, end] = turns.map(([x, y]) =>
        point(...[[x, y], [y, -x], [-x, -y], [-y, x]][i], i));
      return line(start) + curve(mid, p, q) + curve(end, u, v);
    }).join('');
  }

  // CSS shape() follows the border box as it resizes. Keep short edges
  // monotonic even on a compact toolbar button.
  function shape(radius) {
    function axis(value, far, i) {
      if (!value) return far ? '100%' : '0px';
      const n = Math.abs(value);
      const amount = 'min(' + fixed(n * 25) + '%, ' + fixed((radius[i] ?? radius) * n) + 'px)';
      return far ? 'calc(100% - ' + amount + ')' : amount;
    }
    return 'shape(from 50% 0px' + corners(
      (x, y, i) => axis(x, i < 2, i) + ' ' + axis(y, i === 1 || i === 2, i),
      start => ', line to ' + start,
      (end, p, q) => ', curve to ' + end + ' with ' + p + ' / ' + q
    ) + ', close)';
  }

  // Draw the entire tab in one path, including the two concave joins.
  // Outsets occupy the existing gutter without changing layout or hit targets.
  function tab(radius, join, surface, bottom = false) {
    const top = 2 * radius;
    const side = top + join;
    const w = 2 * side + 2, h = top + join + 2;
    const inset = join ? 0.5 : 0;
    const left = join + inset, right = w - left;
    function turn(reach, point) {
      const [start, p, q, mid, u, v, end] = turns.map(([x, y]) =>
        point(x * reach / 2, y * reach / 2).map(fixed).join(' '));
      return 'L' + start + 'C' + p + ' ' + q + ' ' + mid + 'C' + u + ' ' + v + ' ' + end;
    }
    const path = 'M0 ' + h +
      (join ? turn(left, (x, y) => [left - x, h - y]) : '') +
      turn(top - 1, (x, y) => [left + y, inset + x]) +
      turn(top - 1, (x, y) => [right - x, inset + y]) +
      (join ? turn(left, (x, y) => [right + y, h - x]) : 'L' + w + ' ' + h) +
      (bottom ? 'M0 ' + (h - inset) + 'H' + w : '');
    const svg = '<svg xmlns="http://www.w3.org/2000/svg" width="' + w + '" height="' + h +
      '"><path d="' + path + '" fill="' + color(surface) + '" stroke="' + (join ? line : 'none') + '"/></svg>';
    const image = 'url("data:image/svg+xml,' + encodeURIComponent(svg) + '") ' +
      top + ' ' + side + ' ' + join + ' fill / ' + top + 'px ' + side + 'px ' + join + 'px / 0 ' + join + 'px';
    return 'background-color:transparent;border-shape:none;clip-path:none;border-image:' + image;
  }

  // WebKit lacks border-shape. Nine-slice only the paint, keeping native
  // layout, box shadows, focus outlines and out-of-bounds tooltips intact.
  const paints = new Map();
  function paint(key, value) {
    if (!paints.has(key)) paints.set(key, { name: '--nb-corner-' + paints.size, value });
    return 'var(' + paints.get(key).name + ')';
  }
  const contour = radius => paint('shape:' + radius, shape(radius));
  function frame(radius, stroke, fill = 'none', width = 1) {
    const key = [radius, stroke, fill, width].join('|');

    const slice = 2 * (Array.isArray(radius) ? Math.max(...radius) : radius);
    const size = 2 * slice + 2;
    const inset = width / 2;
    const coord = (n, far, i) => fixed((far ? size - inset : inset) - n * ((radius[i] ?? radius) - inset));
    const path = 'M' + size / 2 + ' ' + inset + corners(
      (x, y, i) => coord(x, i < 2, i) + ' ' + coord(-y, i === 1 || i === 2, i),
      start => 'L' + start,
      (end, p, q) => 'C' + p + ' ' + q + ' ' + end
    ) + 'Z';
    const svg = '<svg xmlns="http://www.w3.org/2000/svg" width="' + size + '" height="' + size +
      '"><path d="' + path + '" stroke="' + stroke + '" stroke-width="' + width + '" fill="' + fill + '"/></svg>';
    const value = 'url("data:image/svg+xml,' + encodeURIComponent(svg) + '") ' + slice +
      (fill === 'none' ? '' : ' fill') + ' / ' + slice + 'px';
    return paint(key, value);
  }

  const native = CSS.supports('border-shape', shape(8));
  const css = [];
  const host = document.currentScript.dataset.host;
  const root = getComputedStyle(document.documentElement);
  const color = value => value.replace(/^var\((--[\w-]+)(?:,\s*(.*))?\)$/, (_, name, fallback) =>
    root.getPropertyValue(name).trim() || fallback || 'transparent');
  const line = color('var(--line,#e2e2e4)');
  const border = (radius, stroke, width = 1) =>
    'background-clip:padding-box;border-image:' + frame(radius, color(stroke), 'none', width);
  const fill = (radius, value) =>
    'background-color:transparent;border-image:' + frame(radius, 'none', color(value), 0);
  function add(selector, body, media) {
    const rule = selector + '{' + body + '}';
    css.push(media ? '@media ' + media + '{' + rule + '}' : rule);
  }

  // WebKit must leave popovers, tab joins and keyboard focus outside the
  // painted box. Only clip the content of leaf surfaces, never their parent.
  const safe = ':where(:not(:focus-visible,[data-tooltip],.tab-chip,.nuts-board-tab,.topbar-search-field)' +
    ':not(:has([role=tooltip],[class*=tooltip],.tip,[role=menu],dialog,.nuts-issue-icon-button[data-tooltip])))';
  for (const sheet of hosts[host]) {
    for (const [selector, radius, stroke, background, media] of sheets[sheet]) {
      // border-shape forces a solid stroke even on dashed placeholders.
      if (stroke === 'dashed') continue;
      if (native) {
        add(selector, 'border-shape:' + (radius ? contour(radius) : 'none'), media);
      } else if (!radius) {
        // A more specific square or pill declaration cancels a shared radius.
        add(selector, 'border-image:none;clip-path:none', media);
      } else if (stroke) {
        add(selector, border(radius, stroke), media);
      } else if (background) {
        add(selector, fill(radius, background), media);
      } else if (!/item-card|library-card|\.textarea|\.inspector-rows|\.formatting-editor-overlay/.test(selector)) {
        const target = selector.includes('::') ? selector : ':is(' + selector + ')' + safe;
        add(target, 'clip-path:' + contour(radius), media);
      }
    }
  }

  // Border-only state changes don't redeclare radius. Keep their original
  // color and weight on WebKit as well as the normal-state silhouette.
  // Use an inset SVG stroke for file cards in both engines. A native
  // border-shape centers its stroke on the outside edge at fractional heights.
  if (host === 'main') {
    add('.item-card', 'border-shape:none;' + border(8, line));
    add('.item-card:hover', border(8, '#c9c9ce'));
    add('.item-card.path-missing', border(8, '#d2d2d8'));
    add('.main-shell.home-mode .item-card', 'border-shape:none;' + border(14, line));
    add('.main-shell.home-mode .item-card:hover', border(14, '#c9c9ce'));
    add('.main-shell.home-mode .item-card.path-missing', border(14, '#d2d2d8'));
  }
  if (!native && host === 'main') {
    add('#settingsLibrariesSection .settings-subsection-card,.nutbook-history .vh-tabs button,.history-capacity-menu button', 'border-image:none');
    add('#nutsSelection .nuts-tool-icon:is(:hover,:focus-visible)', fill(4, 'var(--surface-muted)'));
    add('.library-card.active', border(8, line));
    add('.textarea', border(12, line));
    add('.content-card.editing .textarea', border(20, line));
    add('.markdown-frontmatter-input:focus,.export-option.active,.export-template-card.active,.native-presentation-panel button.primary', border(8, '#000'));
    add('.native-presentation-panel button.native-close,.native-presentation-panel button.native-monitor-option', 'border-image:none');
    add('.nav-item.active', fill(8, '#fff'));
    add('.nav-item:hover,.brand-toggle:hover', fill(8, 'rgba(20,20,20,.06)'));
    add('.main-shell.home-mode .home-actions .icon-button:hover', fill(9, 'rgba(20,20,20,.06)'));
    add('.topbar-add-button:hover', fill(9, 'rgba(20,20,20,.05)'));
    add('#nutsSearchField > button:hover', fill(8, 'rgba(20,20,20,.05)'));
    add('#nutsViewTools #nutsZoomFit:not(:disabled):hover', fill(5, 'var(--surface-muted)'));
    add('.inspector-details-head .icon-button:is(:hover,:focus-visible)', fill(10, 'rgba(20,20,20,.06)'));
    add('.settings-artifact-sort .icon-button:is(:hover,[aria-expanded=true])', fill(8, '#f3f3f5'));
    add('.export-template-preview-card:is(:hover,:focus-visible,.active),.thumbnail-settings-feedback[data-tone=error],.markdown-find-row input:focus,.tag-management-input:focus,.tag-discovery-popup>input:focus,.export-engine-status.warn,.nutbook-history .vh-primary', 'border-image:none');
  }
  if (!native && (host === 'main' || host === 'quick')) {
    add('#nutsIssuePage button,#nutsReviewDialog .nuts-review-icon,#nutsReviewDialog .review-palette-trigger,#nutsWorkspace .nuts-note-capture .nuts-note-capture-icon', 'border-image:none');
    add('#nutsDesign :is(input,textarea):focus,#nutsWorkspace :is(#nutsRulesForm,#nutsIssueTemplateFields,#nutsNewBoardForm,#nutsReviewDialog) :is(select,input,textarea):focus,.nuts-management-results section button:hover', 'border-image:none');
    add('#nutsBoard .nuts-card[aria-pressed=true]', 'box-shadow:none;' + border(9, '#476aae', 2));
    add('.nuts-picker-trigger:is(:hover,[aria-expanded=true])', border(7, 'var(--ink-soft)'));
    add('#nutsWorkspace .nuts-board-actions .nuts-tool-icon:not(:disabled):is(:hover,:focus-visible)', fill(7, 'var(--surface-muted)'));
    add('#nutsBoard .nuts-link-actions .nuts-tool-icon:is(:hover,:focus-visible)', fill(5, 'var(--surface-muted)'));
    add('#nutsLinkDialog .nuts-link-options .nuts-tool-icon[aria-pressed=false]:not(:disabled):hover', fill(6, 'var(--surface-muted)'));
    add('#nutsLinkDialog .nuts-link-options .nuts-tool-icon[aria-pressed=true]', border(6, 'var(--ink-soft)'));
  }
  if (!native && host === 'presenter') {
    for (const [selector, radius] of [['.card,#target,#recoverMonitor', 8], ['#notesLeaveDialog', 16], ['#recoverDialog', 12]]) {
      add(':root[data-theme=dark] :is(' + selector + ')', border(radius, '#25282b'));
    }
    add(':root[data-theme=dark] #notesTooltip', fill(7, '#f4f4f5'));
    add(':root #target:focus', 'border-image:none');
  }
  if (!native && host === 'find') add('input:focus', 'border-image:none');
  if (!native) add('.nb-tag-editor .tag-editor-search:focus', 'border-image:none');
  if (host === 'main') {
    add('.tab-chip:hover:not(.active)', tab(12, 0, 'rgba(20,20,20,.05)'));
    add('.settings-tab:hover:not(.active)', tab(12, 0, 'rgba(20,20,20,.04)'));
    add('.tab-chip.active', tab(12, 12, 'var(--surface)'));
    add('.settings-tab.active,.export-format-tabbar .settings-tab.active', tab(12, 12, 'var(--surface-variant)'));
    const join = 6;
    add('#nutsBoardList .nuts-board-tab', tab(8, join, 'var(--surface-muted)', true));
    add('#nutsBoardList .nuts-board-tab[aria-current=page]', tab(8, join, 'var(--surface-variant)'));
  }
  const styles = document.createElement('style');
  const variables = Array.from(paints.values(), ({ name, value }) => name + ':' + value);
  css.unshift(':root{' + variables.join(';') + '}');
  styles.textContent = css.join('\n');
  document.head.append(styles);
})(/* HOST_STYLES */);
