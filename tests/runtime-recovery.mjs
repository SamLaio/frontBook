import {chromium} from 'playwright';
import assert from 'node:assert/strict';
import {startRuntime,ready} from './runtime-helpers.mjs';
import {mkdtemp,readFile} from 'node:fs/promises';import {tmpdir} from 'node:os';import {join} from 'node:path';
const profile=await mkdtemp(join(tmpdir(),'frontbook-recovery-'));const browser=await chromium.launch();let runtime;
try{
 runtime=await startRuntime({profile});let page=await browser.newPage();await page.goto(runtime.url);await ready(page);await page.locator('#side-settings').click();await page.selectOption('#theme','night');await page.locator('#source-font-size').fill('1.4');await page.locator('.ProseMirror').focus();await page.keyboard.press('Control+End');await page.keyboard.insertText('異常結束後的中文草稿');await page.waitForTimeout(1200);assert.ok((await readFile(join(profile,'recovery.frontbook'),'utf8')).includes('異常結束後的中文草稿'));
 await page.locator('#quit-app').click();await page.getByRole('button',{name:'取消',exact:true}).click();await ready(page);assert.equal(runtime.child.exitCode,null);
 runtime.child.kill();await runtime.exited();await page.close();
 runtime=await startRuntime({profile,dialogs:[join(profile,'復原保存.frontbook')]});page=await browser.newPage();await page.goto(runtime.url);await page.locator('#dialog').getByRole('button',{name:'復原',exact:true}).click();await ready(page);assert.ok((await page.locator('.ProseMirror').textContent()).includes('異常結束後的中文草稿'));assert.equal(await page.locator('#theme').inputValue(),'night');assert.equal(await page.locator('#source-font-size').inputValue(),'1.4');
 await page.locator('#quit-app').click();await page.locator('#dialog').getByRole('button',{name:'儲存',exact:true}).click();await runtime.exited();assert.ok((await readFile(join(profile,'復原保存.frontbook'),'utf8')).includes('異常結束後的中文草稿'));
 console.log('取消結束、異常復原、跨隨機埠偏好、離開前儲存通過');
}finally{await browser.close();if(runtime)await runtime.stop();}
