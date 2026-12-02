import {chromium,webkit} from 'playwright';
import assert from 'node:assert/strict';
for(const engine of [chromium,webkit]){
 const browser=await engine.launch();try{
 const page=await browser.newPage({viewport:{width:1440,height:1000}});await page.goto('http://127.0.0.1:5173');
 for(const id of ['undo','bold','italic','underline','insert-image','insert-table','side-settings','horizontal','vertical']){const button=page.locator('#'+id);assert.ok(await button.getAttribute('aria-label'));assert.ok(await button.getAttribute('title'));assert.equal(await button.locator('svg').count(),1);}
 const editor=page.locator('.ProseMirror');await editor.focus();await page.keyboard.press('Control+End');await page.keyboard.type('first');await page.keyboard.press('Enter');await page.keyboard.type('second');await page.keyboard.press('Enter');await page.keyboard.type('third');
 await page.locator('#side-settings').click();await page.locator('#paragraph-indent').fill('2');await page.locator('#apply-paragraph-indent').click();
 assert.deepEqual(await editor.locator('p').evaluateAll(nodes=>nodes.map(n=>n.style.textIndent)),['','','2em']);
 await page.locator('#undo').click();assert.equal(await editor.locator('p').last().evaluate(n=>n.style.textIndent),'');await page.locator('#redo').click();
 await editor.focus();await page.keyboard.press('Control+a');await page.locator('#paragraph-indent').fill('1.5');await page.locator('#apply-paragraph-indent').click();
 assert.deepEqual(await editor.locator('p').evaluateAll(nodes=>nodes.map(n=>n.style.textIndent)),['1.5em','1.5em','1.5em']);
 await page.locator('#vertical').click();assert.equal(await editor.locator('p').first().evaluate(n=>getComputedStyle(n).textIndent),'30px');
 await page.locator('#reset-paragraph-indent').click();assert.deepEqual(await editor.locator('p').evaluateAll(nodes=>nodes.map(n=>n.style.textIndent)),['','','']);
 await editor.focus();await page.keyboard.press('Control+Home');await page.selectOption('#format','h2');await page.locator('#paragraph-indent').fill('2');await page.locator('#apply-paragraph-indent').click();assert.equal(await editor.locator('h2').first().evaluate(n=>n.style.textIndent),'2em');
 await page.locator('#paragraph-indent').fill('1');await page.locator('#apply-book-indent').click();assert.equal(await page.evaluate(()=>window.__frontbook.snapshot().book.styles.paragraph_indent),1);assert.equal(await editor.locator('h2').first().evaluate(n=>n.style.textIndent),'2em');
 await page.screenshot({path:`test-results/toolbar-indent-${engine.name()}.png`});
 }finally{await browser.close();}
}
console.log('兩引擎：圖示名稱／提示、目前段落、跨段選取、復原重做、直排及還原全書預設通過。');
