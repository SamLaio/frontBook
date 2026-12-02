import {pathToFileURL} from 'node:url';
import {chromium,webkit} from 'playwright';
import assert from 'node:assert/strict';
export async function checkLinks(page,onInternal){
 const editor=page.locator('.ProseMirror');
 await page.locator('#add-chapter').click();await page.getByRole('button',{name:'新增',exact:true}).click();
 await editor.focus();await page.keyboard.press('Control+End');await page.keyboard.insertText('山中小節');await page.selectOption('#format','h2');
 await page.locator('#chapters button').first().click();await editor.focus();await page.keyboard.press('Control+End');await page.keyboard.insertText('前往山中小節');await page.keyboard.press('Shift+Home');
 await page.locator('#link').click();await page.locator('#link-dialog[open]').waitFor();assert.equal(await page.locator('#link-kind').inputValue(),'internal');
 const target={id:await page.locator('#link-chapter option').nth(1).getAttribute('value')};await page.selectOption('#link-chapter',target.id);const heading=await page.locator('#link-heading option').filter({hasText:'山中小節'}).getAttribute('value');await page.selectOption('#link-heading',heading);
 assert.ok((await page.locator('#link-destination').textContent()).includes('山中小節'));assert.ok(!(await page.locator('#link-dialog').innerText()).includes('chapter:id-'));
 await page.screenshot({path:`test-results/link-picker-${process.env.FRONTBOOK_ENGINE||'browser'}.png`});
 await page.locator('#link-dialog').getByRole('button',{name:'套用',exact:true}).click();await page.locator('#link-dialog').waitFor({state:'detached'});
 assert.equal(await editor.locator('a').getAttribute('href'),`chapter:${target.id}#${heading}`);if(onInternal)await onInternal(target,heading);
 await page.locator('#link').click();assert.equal(await page.locator('#link-chapter').inputValue(),target.id);assert.equal(await page.locator('#link-heading').inputValue(),heading);await page.keyboard.press('Escape');await page.locator('#link-dialog').waitFor({state:'detached'});
 await page.locator('#undo').click();assert.equal(await editor.locator('a').count(),0);await page.locator('#redo').click();assert.equal(await editor.locator('a').count(),1);
 await page.locator('#link').click();await page.selectOption('#link-heading','');await page.locator('#link-dialog').getByRole('button',{name:'套用',exact:true}).click();await page.waitForFunction(href=>document.querySelector('.ProseMirror a')?.getAttribute('href')===href,`chapter:${target.id}`);
 await page.locator('#link').click();await page.selectOption('#link-kind','external');await page.locator('#link-url').fill('javascript:alert(1)');await page.locator('#link-dialog').getByRole('button',{name:'套用',exact:true}).click();assert.ok(await page.locator('#link-dialog').isVisible());assert.ok((await page.locator('#link-error').textContent()).includes('完整網址'));
 await page.locator('#link-url').fill('https://example.com/book');await page.locator('#link-dialog').getByRole('button',{name:'套用',exact:true}).click();await page.locator('#link-dialog').waitFor({state:'detached'});assert.equal(await editor.locator('a').getAttribute('href'),'https://example.com/book');
 await page.locator('#link').click();assert.equal(await page.locator('#link-kind').inputValue(),'external');assert.equal(await page.locator('#link-url').inputValue(),'https://example.com/book');await page.locator('#link-cancel').click();await page.locator('#link-dialog').waitFor({state:'detached'});
 await page.locator('#link').click();await page.locator('#link-remove').click();await page.locator('#link-dialog').waitFor({state:'detached'});assert.equal(await editor.locator('a').count(),0);
}
if(import.meta.url===pathToFileURL(process.argv[1]).href){
 for(const engine of [chromium,webkit]){const browser=await engine.launch();try{const page=await browser.newPage({viewport:{width:1440,height:1000}});await page.goto('http://127.0.0.1:5173');await checkLinks(page);}finally{await browser.close();}}
 console.log('兩引擎：書內章節／標題選擇、章首、修改帶入、取消、復原、外部網址驗證與移除通過。');
}
