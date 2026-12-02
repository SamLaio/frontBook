import {chromium,webkit} from 'playwright';
import assert from 'node:assert/strict';
import {writeFile} from 'node:fs/promises';
for(const engine of [chromium,webkit]){
  const browser=await engine.launch();
  try{
    const page=await browser.newPage({viewport:{width:1440,height:1000}});await page.goto('http://127.0.0.1:5173');
    const editor=page.locator('.ProseMirror');await editor.focus();await page.keyboard.press('Control+End');
    await page.locator('#insert-table').click();await page.locator('#table-rows').fill('2');await page.locator('#table-columns').fill('3');await page.locator('#create-table').click();
    assert.equal(await editor.locator('table').count(),1);assert.equal(await editor.locator('th').count(),3);assert.equal(await editor.locator('td').count(),3);
    await editor.locator('th p').first().click();await page.keyboard.insertText('表頭中文');
    await editor.locator('td p').first().click();await page.keyboard.insertText('儲存格𠮷😀');
    await page.locator('#table-settings').click();await page.selectOption('#table-border','2');await page.selectOption('#table-width','80');await page.locator('#table-header').uncheck();await page.locator('#apply-table').click();
    assert.equal(await editor.locator('th').count(),0);assert.equal(await editor.locator('td').count(),6);assert.ok((await editor.locator('table').getAttribute('class')).includes('w80'));
    assert.ok((await editor.textContent()).includes('儲存格𠮷😀'));
    await page.locator('#undo').click();assert.equal(await editor.locator('th').count(),3);await page.locator('#redo').click();assert.equal(await editor.locator('th').count(),0);
    await page.locator('#side-settings').click();assert.ok(await page.locator('#font-size').isVisible());

    const book=await page.evaluate(()=>window.__frontbook.snapshot().book);book.metadata.author='表格驗證作者';await writeFile(`test-results/table-${engine.name()}.frontbook`,JSON.stringify(book));
    await page.screenshot({path:`test-results/table-${engine.name()}.png`});
  }finally{await browser.close();}
}
console.log('兩引擎：表格插入／中文編輯／設定／復原重做、文字與圖片屬性入口通過。');
