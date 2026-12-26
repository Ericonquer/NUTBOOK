import assert from "node:assert/strict";

export async function checkTabContour(tab, reach) {
  const state = await tab.evaluate(el => {
    const s = getComputedStyle(el);
    return [s.borderImageOutset.split(" ").map(parseFloat), decodeURIComponent(s.borderImageSource).match(/C[0-9]/g)?.length];
  });
  assert.deepEqual(state, [[0, reach], 8], "Tab must include both upper corners and both reverse curves");
}

export async function checkNestedCorner(inner, parent) {
  const result = await inner.evaluate((node, selector) => {
    const outer = node.parentElement.closest(selector);
    const a = outer.getBoundingClientRect(), b = node.getBoundingClientRect();
    const scale = a.width / outer.offsetWidth;
    return [parseFloat(getComputedStyle(outer).borderTopLeftRadius),
      parseFloat(getComputedStyle(node).borderTopLeftRadius),
      Math.round((b.left - a.left) / scale), Math.round((b.top - a.top) / scale)];
  }, parent);
  const [outside, inside, left, top] = result;
  assert.equal(left, top, parent + " corner should be evenly inset");
  assert.equal(outside - inside, left, parent + " inner radius must account for border and padding");
}
