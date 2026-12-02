import {chromium,webkit} from 'playwright';
import assert from 'node:assert/strict';
for(const engine of [chromium,webkit]){
  const browser=await engine.launch();
  try{
    const page=await browser.newPage({viewport:{width:1440,height:1000}});await page.goto('http://127.0.0.1:5173');assert.equal(await page.locator('header #search-book').count(),0);const editor=page.locator('.ProseMirror');
    await editor.focus();await page.keyboard.press('Control+End');await page.keyboard.insertText('第一段關鍵中文。');
    await page.locator('#add-chapter').click();await page.getByRole('button',{name:'新增',exact:true}).click();
    await editor.focus();await page.keyboard.press('Control+End');await page.keyboard.insertText('第二段關鍵中文。');
    await page.keyboard.press('Control+f');await page.locator('#search-query').fill('關鍵中文');await page.locator('#search-query').press('Enter');
    await page.waitForFunction(()=>document.querySelector('#search-results').children.length===2);
    assert.equal(await page.locator('#search-results .search-hit').count(),2);
    assert.ok((await page.locator('#search-results').textContent()).includes('第一章'));
    await page.screenshot({path:`test-results/search-${engine.name()}.png`});
    assert.equal(await page.locator('#search-dialog').count(),0);await page.locator('#search-results .search-hit').first().click();assert.equal(await page.locator('#sidebar-search').isVisible(),true);
    await page.waitForFunction(()=>getSelection().toString()==='關鍵中文');
    assert.ok((await editor.textContent()).includes('第一段'));assert.ok(!(await editor.textContent()).includes('第二段'));await page.keyboard.insertText('修改後');await page.waitForFunction(()=>document.querySelector('#search-results').children.length===1);await page.locator('#undo').click();await page.waitForFunction(()=>document.querySelector('#search-results').children.length===2);
    await page.locator('#side-search').click();await page.waitForFunction(()=>document.activeElement.id==='search-query');await page.locator('#search-query').fill('[找不到的字]');await page.locator('#search-query').press('Enter');
    await page.waitForFunction(()=>document.querySelector('#search-status').textContent==='沒有符合的文字。');await page.keyboard.press('Escape');
    assert.equal(await page.locator('#sidebar-search').isVisible(),false);
  }finally{await browser.close();}
}
console.log('兩引擎：Ctrl+F 全書搜尋、下方結果清單、跨章點擊定位並選取、無結果及 Escape 通過。');
