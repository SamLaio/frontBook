import {setTheme} from './ui-helpers.mjs';
import {setMetadata} from './ui-helpers.mjs';
import { chromium, webkit } from 'playwright';
import assert from 'node:assert/strict';

for (const engine of [chromium, webkit]) {
  const browser = await engine.launch();
  try {
    for (const [width, height] of [[1440, 1000], [900, 640]]) {
      const page = await browser.newPage({ viewport: { width, height } });
      await page.goto('http://127.0.0.1:5173');
      await setTheme(page,'day');
      await page.reload();
      assert.equal(await page.locator('#theme').inputValue(), 'day');
      assert.equal(await page.locator('#annotation').inputValue(), '');
      assert.equal(await page.locator('.document-tabs button').count(), 3);
      for(const id of ['title','author','translator','language','publisher','isbn'])assert.equal(await page.locator(`#book-info-dialog #${id}`).count(),1);
      assert.equal(await page.locator('#book-properties').evaluate(node=>node.tagName),'SECTION');
      assert.equal(await page.locator('.document-tabs #zoom').count(),1);
      assert.equal(await page.locator('.document-tabs #preview-width').count(),1);
      assert.equal(await page.locator('[aria-label="視圖與排版"]').count(),0);
      assert.equal(await page.locator('[aria-label="編輯工具"] #horizontal').count(),1);
      assert.equal(await page.locator('[aria-label="編輯工具"] #vertical').count(),1);
      const zoom=await page.locator('#zoom').boundingBox(),canvas=await page.locator('.canvas-wrap').boundingBox();assert.ok(zoom.y>=canvas.y+canvas.height);assert.ok(zoom.x<canvas.x+160);
      await setMetadata(page,{title:'上方資料列測試'});await setMetadata(page,{author:'測試作者'});
      assert.equal(await page.evaluate(()=>window.__frontbook.snapshot().book.metadata.title),'上方資料列測試');
      await page.selectOption('#zoom','1.5');assert.equal(await page.locator('#editor').evaluate(node=>node.style.zoom),'1.5');await page.selectOption('#zoom','1');

      await page.locator('.ProseMirror').evaluate(element => {
        const data = new DataTransfer(); data.setData('text/plain', '分區捲動測試文字。\n'.repeat(150));
        element.dispatchEvent(new ClipboardEvent('paste', { clipboardData: data, bubbles: true, cancelable: true }));
      });
      const positions = () => page.evaluate(() => ({ root: scrollY, header: document.querySelector('header').getBoundingClientRect().top,
        inspector: document.querySelector('.inspector').scrollTop, canvas: document.querySelector('.canvas-wrap').scrollTop }));
      await page.locator('.inspector').hover(); await page.mouse.wheel(0, 1500);
      if(await page.locator('.inspector').evaluate(panel=>panel.scrollHeight>panel.clientHeight))await page.waitForFunction(() => document.querySelector('.inspector').scrollTop > 0);
      const sidebar = await positions(); assert.equal(sidebar.root, 0); assert.equal(sidebar.header, 0); assert.equal(sidebar.canvas, 0);
      await page.mouse.wheel(0, 5000);
      await page.waitForTimeout(100);
      const atEnd = await positions(); assert.equal(atEnd.root, 0); assert.equal(atEnd.canvas, 0);
      await page.locator('.canvas-wrap').hover(); await page.mouse.wheel(0, 900);
      await page.waitForFunction(() => document.querySelector('.canvas-wrap').scrollTop > 0);
      const content = await positions(); assert.equal(content.inspector, atEnd.inspector); assert.equal(content.root, 0); assert.equal(content.header, 0);
      await page.screenshot({ path: `test-results/workspace-${engine.name()}-${width}.png` });
      await page.close();
    }
  } finally { await browser.close(); }
}
console.log('Chromium／WebKit：白天偏好、空白註音欄、底部檢視頁籤與兩種尺寸的分區滾輪通過。');
