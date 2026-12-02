import {chromium,webkit} from 'playwright';
import assert from 'node:assert/strict';
for(const engine of [chromium,webkit]){
 const browser=await engine.launch();try{
 const page=await browser.newPage();await page.goto('http://127.0.0.1:5173');await page.locator('#side-settings').click();
 assert.equal(await page.locator('#font-size').inputValue(),'1.25');
 for(const id of ['font-size','line-height','paragraph-spacing'])assert.match(await page.locator(`label[for="${id}"]`).textContent(),/em/);
 await page.locator('#font-size').fill('1.5');await page.locator('#line-height').fill('1.3');await page.locator('#paragraph-spacing').fill('0.5');await page.locator('#apply-style').click();
 assert.equal(await page.evaluate(()=>window.__frontbook.snapshot().book.styles.font_size),24);
 assert.equal(await page.locator('.ProseMirror').evaluate(e=>getComputedStyle(e).fontSize),'24px');
 assert.ok(Math.abs(await page.locator('.ProseMirror').evaluate(e=>parseFloat(getComputedStyle(e).lineHeight))-31.2)<0.01);
 const before=await page.evaluate(()=>JSON.stringify(window.__frontbook.snapshot().book));
 assert.equal(await page.locator('#source-font-size').inputValue(),'0.8125');
 await page.locator('#source-font-size').fill('1.25');
 assert.equal(await page.locator('#source-code').evaluate(e=>getComputedStyle(e).fontSize),'20px');
 assert.equal(await page.evaluate(()=>JSON.stringify(window.__frontbook.snapshot().book)),before);
 await page.reload();await page.locator('#side-settings').click();
 assert.equal(await page.locator('#source-font-size').inputValue(),'1.25');
 assert.equal(await page.locator('#source-code').evaluate(e=>getComputedStyle(e).fontSize),'20px');
 // An invalid stored preference falls back without preventing startup.
 await page.evaluate(()=>localStorage.setItem('frontbook.sourceFontSize','999'));await page.reload();await page.locator('#side-settings').click();
 assert.equal(await page.locator('#source-font-size').inputValue(),'0.8125');
 }finally{await browser.close();}
}
console.log('兩引擎：em 字級換算、行高／段距單位、原始碼字級即時套用與偏好保存，書籍內容不受影響。');
