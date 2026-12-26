import { checkNestedCorner, checkTabContour } from './corner-assertions.mjs';
import assert from 'node:assert/strict';
import { pathToFileURL } from 'node:url';
import { chromium, webkit } from 'playwright';

const engine = process.env.NUTBOOK_CAPTURE_BROWSER === 'webkit' ? webkit : chromium;
const browser = await engine.launch();
try {
  const page = await browser.newPage({ deviceScaleFactor: Number(process.env.NUTBOOK_TEST_SCALE || 1), viewport: { width: 1200, height: 800 } });
  page.setDefaultTimeout(6000);
  const errors = [];
  page.on('pageerror', e => errors.push(e.message));
  const capture = async name => {
    if (process.env.NUTBOOK_AUDIT_SHOTS) await page.screenshot({ path: process.env.NUTBOOK_AUDIT_SHOTS + '/' + name + '-' + engine.name() + '.png' });
  };
  await page.goto(pathToFileURL(process.cwd() + '/dist/index.html').href);
  await page.waitForFunction(() => typeof loadItems === 'function' && !appState.isBooting);
  async function checkFrames(selector, radius) {
    const frames = await page.locator(selector).evaluateAll(nodes => nodes.map(node => {
      const s = getComputedStyle(node);
      const curves = s.borderShape && s.borderShape !== 'none'
        ? s.borderShape.match(/curve to/g)
        : decodeURIComponent(s.borderImageSource).match(/C[0-9]/g);
      return [s.borderRadius, curves?.length || 0, s.clipPath];
    }));
    assert.ok(frames.length, selector);
    for (const frame of frames) assert.deepEqual(frame, [radius + 'px', 8, 'none'], selector);
  }
  const cards = page.locator('.item-card[data-open-item]');
  await cards.first().waitFor();
  await checkTabContour(page.locator('.tab-chip.active'), 12);
  await checkNestedCorner(cards.first().locator('.thumb-wrap'), '.item-card');
  await checkFrames('.item-card[data-open-item]', 14);
  // Check rendered pixels, not just CSS border widths. Half-pixel strokes
  // can have the same computed width and still fade on the top and bottom.
  async function checkStroke() {
    const png = await page.screenshot();
    const edges = await cards.first().evaluate(async (card, data) => {
      const img = new Image();
      img.src = 'data:image/png;base64,' + data;
      await img.decode();
      const canvas = document.createElement('canvas');
      canvas.width = img.width;
      canvas.height = img.height;
      const ctx = canvas.getContext('2d');
      ctx.drawImage(img, 0, 0);
      const { left, right, top, bottom, width, height } = card.getBoundingClientRect();
      const scale = img.width / innerWidth;
      function sample(x, y, vertical) {
        const px = Math.round(x * scale), py = Math.round(y * scale);
        const values = [];
        for (let i = -scale - 1; i <= scale + 1; i++) {
          values.push(ctx.getImageData(px + (vertical ? i : 0), py + (vertical ? 0 : i), 1, 1).data[0]);
        }
        return values;
      }
      return [sample(left, top + height / 2, true), sample(right, top + height / 2, true),
        sample(left + width / 2, top, false), sample(left + width / 2, bottom, false)];
    }, png.toString('base64'));
    const ink = Math.min(...edges.flat());
    for (const edge of edges) {
      assert.equal(edge.filter(value => Math.abs(value - ink) <= 1).length,
        await page.evaluate(() => devicePixelRatio), JSON.stringify(edges));
    }
  }
  await checkStroke();
  await capture('library-rest');
  // Sample the lift between frames so subpixel translation cannot slip
  // through a comparison of the two resting states.
  await cards.first().evaluate(card => {
    card.addEventListener('transitionrun', function sampleLift(e) {
      if (e.propertyName !== 'transform') return;
      const lift = card.getAnimations().find(a => a.transitionProperty === 'transform');
      if (!lift) return;
      card.removeEventListener('transitionrun', sampleLift);
      lift.pause();
      lift.currentTime = lift.effect.getTiming().duration * 0.35;
      window.testLift = lift;
    });
  });
  await cards.first().hover();
  await page.waitForFunction(() => window.testLift?.playState === 'paused');
  await checkStroke();
  await page.evaluate(() => window.testLift.finish());
  await checkFrames('.item-card:hover', 14);
  await cards.first().evaluate(card => Promise.all(card.getAnimations().map(a => a.finished)));
  await checkStroke();
  await capture('library');
  await page.locator('#settingsButton').click();
  await checkNestedCorner(page.locator('#settingsMenu .popover-option:visible').first(), '#settingsMenu');
  await page.locator('[data-open-settings-tab="preferences"]').click();
  await checkTabContour(page.locator('#settingsScrim .settings-tab.active'), 12);
  await checkFrames('.settings-modal', 22);
  await checkFrames('.settings-section:visible', 18);
  await checkFrames('.preference-row:visible', 14);
  await capture('settings');
  await page.locator('#closeSettingsButton').click();
  await page.evaluate(() => { window.answer = appConfirm({ message: 'Continue?' }); });
  await checkFrames('#confirmScrim .confirm-card', 20);
  await page.locator('[data-confirm-cancel]').click();
  assert.equal(await page.evaluate(() => window.answer), false);
  // These two inject a fresh style block on first open.
  await page.evaluate(() => { nativePresentationModalShell(); });
  await checkFrames('.native-presentation-panel', 20);
  await page.evaluate(() => {
    removeNativePresentationDialog();
    showDefaultAppFinderFallbackDialog('html');
  });
  await checkFrames('.external-open-prompt-card', 10);
  assert.deepEqual(errors, []);
  console.log('Continuous corners passed on file cards, preferences, confirmation dialogs.');
} finally {
  await browser.close();
}
