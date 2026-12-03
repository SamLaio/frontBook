import {setMetadata} from './ui-helpers.mjs';
import { spawn } from 'node:child_process';
import { chromium } from 'playwright';
import assert from 'node:assert/strict';
import { mkdir, mkdtemp, readFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createServer } from 'node:net';

if(process.platform!=='win32')throw new Error('此工具驗證 Windows WebView2；其他平台請依 TODO 的引擎測試執行。');
const profile=await mkdtemp(join(tmpdir(),'frontbook-test-'));
let child,browser;
async function start(){
 const probe=createServer();await new Promise(resolve=>probe.listen(0,'127.0.0.1',resolve));const port=probe.address().port;await new Promise(resolve=>probe.close(resolve));
 child=spawn('src-tauri/target/debug/frontbook.exe',[],{windowsHide:true,env:{...process.env,FRONTBOOK_TEST_DATA_DIR:profile,WEBVIEW2_USER_DATA_FOLDER:join(profile,"webview"),WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:`--remote-debugging-port=${port}`},stdio:'ignore'});
 let failure;child.on('error',e=>failure=e);let version;
 for(let i=0;i<150;i++){if(failure)throw failure;if(child.exitCode!==null)throw new Error('桌面程式提前結束。');try{version=await(await fetch(`http://127.0.0.1:${port}/json/version`)).json();browser=await chromium.connectOverCDP(`http://127.0.0.1:${port}`);break;}catch{await new Promise(r=>setTimeout(r,100));}}
 assert.ok(version);assert.ok(browser);const page=browser.contexts()[0].pages().find(p=>!p.url().startsWith('devtools:'));assert.ok(page);await page.waitForSelector('.ProseMirror');assert.ok(!page.url().includes(':5173'));return page;
}
async function stop(){if(browser){await browser.close();browser=null;}if(child){if(child.exitCode===null){child.kill();await new Promise(resolve=>child.once('exit',resolve));}child=null;}}
try{
 let page=await start();const errors=[];page.on('pageerror',e=>errors.push(e.message));
 await setMetadata(page,{title:'桌面復原測試書'});await setMetadata(page,{author:'測試作者'});
 const editor=page.getByRole('textbox',{name:'章節內容'});await editor.focus();await page.keyboard.press('Control+End');await page.keyboard.insertText('中文桌面內容𠮷😀');
 await page.locator('#side-settings').click();await page.locator('#paragraph-indent').fill('2');await page.locator('#apply-book-indent').click();await page.locator('#paragraph-indent').fill('1.5');await page.locator('#apply-paragraph-indent').click();
 await page.locator('#vertical').click();assert.equal(await editor.evaluate(e=>getComputedStyle(e).writingMode),'vertical-rl');
 await page.locator('#preview').click();await page.waitForSelector('#preview-frame:not([hidden])');assert.equal(await page.locator('#preview-frame').contentFrame().locator('h1').textContent(),'第一章');
 assert.equal(await page.locator('#preview-frame').contentFrame().locator('p').first().evaluate(node=>getComputedStyle(node).textIndent),'30px');
 await page.locator('#code').click();await page.waitForFunction(()=>document.querySelector('#source-code').textContent.includes('中文桌面內容'));assert.ok((await page.locator('#source-code').textContent()).includes('vertical')===false);assert.ok((await page.locator('#source-code').textContent()).includes('中文桌面內容'));
 assert.ok((await page.locator('#source-code').textContent()).split('\n').length>8);
 await page.selectOption('#source-type','css');await page.waitForFunction(()=>document.querySelector('#source-code').textContent.includes('font-family'));
 assert.ok((await page.locator('#source-code').textContent()).includes('vertical-rl'));
 await page.locator('#format-source').click();
 await page.selectOption('#source-type','xhtml');await page.waitForFunction(()=>document.querySelector('#source-code').textContent.includes('中文桌面內容'));
 await page.locator('#design').click();await page.locator('#undo').click();await page.locator('#redo').click();
 await editor.focus();await page.keyboard.press('Control+End');await page.locator('#insert-table').click();await page.locator('#create-table').click();
 await editor.locator('th p').first().click();await page.keyboard.insertText('桌面表格內容');
 await page.locator('#preview').click();await page.locator('#preview-frame').contentFrame().locator('table').waitFor();
 await page.locator('#design').click();await page.keyboard.press('Control+f');await page.locator('#search-query').fill('桌面表格');await page.locator('#search-query').press('Enter');
 await page.locator('#search-results .search-hit').first().click();await page.waitForFunction(()=>getSelection().toString()==='桌面表格');
 await editor.focus();await page.keyboard.press('Control+End');
 await editor.evaluate((element,bytes)=>{const transfer=new DataTransfer();transfer.items.add(new File([new Uint8Array(bytes)],'桌面圖片.png',{type:'image/png'}));element.dispatchEvent(new DragEvent('drop',{dataTransfer:transfer,bubbles:true,cancelable:true}));},[...await readFile('src-tauri/icons/icon.png')]);
 await editor.locator('figure img').waitFor();await editor.locator('figure img').click({button:'right'});await page.locator('#image-properties[open]').waitFor();await page.locator('#image-alt').fill('桌面右鍵圖片');await page.locator('#apply-image').click();
 assert.equal(await editor.locator('figure img').getAttribute('alt'),'桌面右鍵圖片');
 for(let i=0;i<80;i++){try{const draft=JSON.parse(await readFile(join(profile,'recovery.frontbook'),'utf8'));if(draft.vertical&&draft.metadata.title==='桌面復原測試書'&&JSON.stringify(draft).includes('桌面表格內容'))break;}catch{}await new Promise(r=>setTimeout(r,100));}
 const draft=JSON.parse(await readFile(join(profile,'recovery.frontbook'),'utf8'));assert.ok(JSON.stringify(draft).includes('中文桌面內容𠮷😀'));
 assert.ok(JSON.stringify(draft).includes('桌面表格內容'));
 await mkdir('test-results',{recursive:true});await page.screenshot({path:'test-results/v1-desktop.png',fullPage:true});assert.deepEqual(errors,[]);
 await stop();
 page=await start();await page.waitForSelector('#dialog[open]');assert.match(await page.locator('#dialog-body').textContent(),/桌面復原測試書/);await page.getByRole('button',{name:'復原',exact:true}).last().click();
 await page.waitForFunction(()=>document.querySelector('#title').value==='桌面復原測試書');assert.ok((await page.locator('.ProseMirror').textContent()).includes('中文桌面內容𠮷😀'));
 console.log('Windows 內嵌 EXE：Rust 預覽、XHTML、橫直排、復原／重做、自動復原寫入及終止後重開恢復通過。');
}finally{await stop();console.log(`測試復原資料：${profile}`);}
