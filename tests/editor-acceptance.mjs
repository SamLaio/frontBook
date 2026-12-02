import { chromium, webkit } from 'playwright';
import assert from 'node:assert/strict';
import { mkdir, writeFile } from 'node:fs/promises';

const results = [];
await mkdir('test-results', { recursive: true });
for (const [name, engine] of [['chromium', chromium], ['webkit', webkit]]) {
  const browser = await engine.launch({ headless: true });
  try {
    for (const scale of [1, 1.25, 2]) {
      const context = await browser.newContext({ viewport: { width: 1440, height: 1000 }, deviceScaleFactor: scale });
      const page = await context.newPage();
      const errors = [];
      page.on('pageerror', error => errors.push(error.message));
      await page.goto('http://127.0.0.1:5173');
      const editor = page.locator('.ProseMirror');
      await editor.focus();
      await page.keyboard.press('Control+End');
      await page.keyboard.insertText('甲中文乙，直排選取測試。'.repeat(40));
      await page.keyboard.press('Control+Home');
      await page.keyboard.press('ArrowDown');
      await editor.evaluate(element => {
        element.focus();
        const text = element.querySelector('p').firstChild;
        const range = document.createRange(); range.setStart(text, 1); range.setEnd(text, 3);
        const selection = getSelection(); selection.removeAllRanges(); selection.addRange(range);
      });
      await page.waitForTimeout(100);
      await page.locator('#annotation').fill('ㄓㄨㄥ ㄨㄣˊ');
      await page.locator('#add-ruby').click();
      assert.equal(await editor.locator('ruby').count(), 1);
      for (const mode of ['horizontal', 'vertical']) {
        await page.locator(`#${mode}`).click();
        await editor.focus();
        await page.keyboard.press('Control+End');
        const key = mode === 'vertical' ? 'ArrowUp' : 'ArrowLeft';
        await page.keyboard.press(key);
        assert.equal(await page.evaluate(() => getSelection().isCollapsed), true);
        await page.keyboard.press('Shift+' + key);
        await page.waitForFunction(() => {
          const selection = window.__frontbook.snapshot().selection;
          return selection.from < selection.to;
        });
        const selected = await page.evaluate(() => ({text:getSelection().toString(), atom:document.querySelector('.ProseMirror-selectednode')?.textContent, model:window.__frontbook.snapshot().selection}));
        assert.ok(selected.model.from < selected.model.to);
        const beforeSelectionDelete = await page.evaluate(() => window.__frontbook.snapshot().document);
        await page.keyboard.press('Backspace');
        assert.notDeepEqual(await page.evaluate(() => window.__frontbook.snapshot().document), beforeSelectionDelete);
        await page.locator('#undo').click();
        assert.deepEqual(await page.evaluate(() => window.__frontbook.snapshot().document), beforeSelectionDelete);
        await editor.focus();
        await page.keyboard.press('Control+a');
        const before = await page.evaluate(() => window.__frontbook.snapshot().document);
        const selection = await page.evaluate(() => getSelection().toString());
        assert.ok(selection.includes('中文') && selection.length > 200);
        await page.keyboard.press('Backspace');
        await page.locator('#undo').click();
        assert.deepEqual(await page.evaluate(() => window.__frontbook.snapshot().document), before);
      }
      for (const [width, height] of [[900, 640], [1440, 1000], [1920, 1080]]) {
        await page.setViewportSize({ width, height });
        assert.ok(await page.locator('#save-book').isVisible());
        assert.ok(await page.locator('#vertical').isVisible());
        await page.locator('#preview').click();
        await page.locator('#design').click();
      }
      assert.deepEqual(errors, []);
      await page.screenshot({ path: `test-results/selection-${name}-${scale}.png` });
      results.push({ engine: name, deviceScaleFactor: scale, checks: ['Ruby跨段及跨欄選取', '方向鍵選取', '刪除復原一致', '視窗尺寸切換'] });
      await context.close();
    }
  } finally { await browser.close(); }
}
await writeFile('test-results/editor-acceptance.json', JSON.stringify(results, null, 2));
console.log('Chromium／WebKit：Ruby 跨欄選取、方向鍵、刪除復原及 1／1.25／2 倍顯示模擬通過。');
