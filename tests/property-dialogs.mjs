import {setMetadata} from './ui-helpers.mjs';
import {chromium,webkit} from 'playwright';
import {readFile} from 'node:fs/promises';
import assert from 'node:assert/strict';
const png=[...await readFile('src-tauri/icons/icon.png')];
for(const engine of [chromium,webkit]){
  const browser=await engine.launch();
  try{
    const page=await browser.newPage({viewport:{width:1440,height:1000}});await page.goto('http://127.0.0.1:5173');
    for(const id of ['table-properties','image-properties'])assert.equal(await page.locator(`#${id}`).evaluate(node=>node.tagName),'DIALOG');
    await setMetadata(page,{title:'對話框測試書'});await setMetadata(page,{author:'測試作者'});

    assert.equal(await page.evaluate(()=>window.__frontbook.snapshot().book.metadata.title),'對話框測試書');
    const editor=page.locator('.ProseMirror');await editor.focus();await page.keyboard.press('Control+End');
    await editor.evaluate((element,bytes)=>{const transfer=new DataTransfer();transfer.items.add(new File([new Uint8Array(bytes)],'測試圖片.png',{type:'image/png'}));element.dispatchEvent(new DragEvent('drop',{dataTransfer:transfer,bubbles:true,cancelable:true}));},png);
    await editor.locator('figure img').waitFor();assert.equal(await page.locator('#image-properties').evaluate(dialog=>dialog.open),false);
    await editor.locator('figure img').click({button:'right'});await page.locator('#image-properties[open]').waitFor();
    await page.locator('#image-alt').fill('右鍵圖片說明');await page.locator('#image-caption').fill('圖說已更新');await page.selectOption('#image-width','60');await page.locator('#apply-image').click();
    assert.equal(await editor.locator('img').getAttribute('alt'),'右鍵圖片說明');assert.equal(await editor.locator('figcaption').textContent(),'圖說已更新');
    assert.equal(await page.locator('#image-properties').evaluate(dialog=>dialog.open),false);
    await editor.locator('img').click({button:'right'});await page.locator('#set-cover').click();assert.ok(await page.evaluate(()=>window.__frontbook.snapshot().book.cover_id));
    await page.locator('#image-properties').getByRole('button',{name:'關閉',exact:true}).click();
    await page.locator('#insert-table').click();assert.equal(await page.locator('#table-properties').evaluate(dialog=>dialog.open),true);
    await page.locator('#table-properties').getByRole('button',{name:'關閉',exact:true}).click();
    assert.equal(await page.getByRole('button',{name:'完成',exact:true}).count(),0);
    await editor.focus();await page.keyboard.press('Control+End');await page.keyboard.press('Enter');await page.keyboard.type('paragraph indent');
    await page.locator('#side-settings').click();await page.locator('#paragraph-indent').fill('2');await page.locator('#apply-book-indent').click();
    assert.equal(await editor.locator('p').first().evaluate(node=>getComputedStyle(node).textIndent),'40px');
    await page.locator('#vertical').click();assert.equal(await editor.locator('p').first().evaluate(node=>getComputedStyle(node).textIndent),'40px');
    await page.locator('#undo').click();assert.equal(await page.evaluate(()=>window.__frontbook.snapshot().book.vertical),false);
    await page.screenshot({path:`test-results/property-dialogs-${engine.name()}.png`});
  }finally{await browser.close();}
}
console.log('兩引擎：書籍資料列、圖片右鍵選取／屬性／封面、表格對話框通過。');
