import {setMetadata} from './ui-helpers.mjs';
import {createHash} from 'node:crypto';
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

const fixture2=join(process.cwd(),'test-results/import-fixtures/EPUB2-原目錄.epub');const fixture3=join(process.cwd(),'test-results/import-fixtures/EPUB3-原目錄.epub');const saved=join(profile,'imported.frontbook'),exported=join(profile,'edited.epub');const hash=async p=>createHash('sha256').update(await readFile(p)).digest('hex');const original=await hash(fixture2);
try{
 const page=await start();const editor=page.locator('.ProseMirror');await setMetadata(page,{title:'原本未儲存的書'});await editor.focus();await page.keyboard.press('Control+End');await page.keyboard.insertText('原稿保留');
 async function pick(path){console.log('WAIT_OPEN:'+path);await page.locator('#open-book').click();}
 async function ready(){await page.locator('#import-accept:not([disabled])').waitFor({timeout:120000});}
 await pick(fixture2);await ready();await page.locator('#import-cancel').click();await page.waitForFunction(()=>!document.body.classList.contains('busy'));assert.equal(await page.locator('#title').inputValue(),'原本未儲存的書');assert.ok((await editor.textContent()).includes('原稿保留'));assert.equal(await hash(fixture2),original);
 await pick(fixture2);await ready();assert.ok((await page.locator('#import-summary').textContent()).includes('2.0'));await page.locator('#import-accept').click();await page.getByRole('button',{name:'放棄',exact:true}).click();await page.waitForFunction(()=>document.querySelector('#title').value==='匯入測試');assert.equal(await page.locator('#toc-panel').count(),0);assert.equal(await page.locator('#chapters button').count(),3);
 await page.locator('#side-toc').click();await page.locator('#side-edit-toc').click();await page.getByRole('treeitem',{name:'原書第一節',exact:true}).click();await page.locator('#toc-jump').click();await page.waitForFunction(()=>!document.body.classList.contains('busy'));await editor.focus();await page.keyboard.press('Control+End');await page.keyboard.insertText('桌面新增');await page.locator('#undo').click();assert.ok(!(await editor.textContent()).includes('桌面新增'));await page.locator('#redo').click();
 console.log('WAIT_SAVE:'+saved);await page.locator('#save-book').click();await page.waitForFunction(()=>document.querySelector('#message').textContent.includes('專案已儲存'),null,{timeout:120000});const project=JSON.parse(await readFile(saved,'utf8'));assert.equal(project.schema_version,2);assert.equal(project.toc_mode,'original');assert.ok(JSON.stringify(project).includes('桌面新增'));
 console.log('WAIT_EXPORT:'+exported);await page.locator('#export-book').click();await page.waitForFunction(()=>document.querySelector('#message').textContent.includes('已匯出 EPUB'),null,{timeout:120000});assert.equal((await readFile(exported)).readUInt32LE(0),0x04034b50);assert.equal(await hash(fixture2),original);
 await pick(saved);await page.waitForFunction(()=>document.querySelector('#message').textContent==='已開啟專案。',null,{timeout:120000});assert.equal(await page.locator('#toc-panel').count(),0);await page.locator('#side-toc').click();await page.locator('#side-edit-toc').click();assert.ok((await page.locator('#book-toc').textContent()).includes('原書第一節'));await page.locator('#toc-cancel').click();await page.waitForFunction(()=>!document.body.classList.contains('busy'));
 await pick(fixture3);await ready();await page.locator('#import-accept').click();await page.waitForFunction(()=>document.querySelector('#message').textContent.includes('EPUB 已匯入'),null,{timeout:120000}).catch(async()=>{await page.waitForFunction(()=>document.querySelector('#message').textContent.includes('EPUB 已匯入'));});
 await page.locator('#check-format').click();await page.waitForFunction(()=>document.querySelector('#validation-result').textContent.includes('格式檢查通過'));
 await editor.focus();await page.keyboard.press('Control+Home');await page.selectOption('#format','h2');await page.locator('#side-settings').click();await page.locator('#paragraph-indent').fill('2');await page.locator('#apply-paragraph-indent').click();assert.equal(await editor.locator('h2').first().evaluate(n=>n.style.textIndent),'2em');
 console.log('Windows：EPUB2／3 原生開啟、取消原稿保護、原目錄、編輯／復原、v2 儲存重開、Rust 匯出及標題縮排通過。');console.log('ARTIFACT_PROFILE:'+profile);
}finally{await stop();}
