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
 const page=await start();const errors=[];page.on('pageerror',e=>errors.push(e.message));await page.waitForFunction(()=>!document.body.classList.contains('busy'));await setMetadata(page,{title:'原生取代驗證',author:'測試作者'});const editor=page.locator('.ProseMirror');await editor.focus();await page.keyboard.press('Control+End');await page.keyboard.insertText('甲 甲');await page.locator('#add-chapter').click();await page.getByRole('button',{name:'新增',exact:true}).click();await editor.focus();await page.keyboard.press('Control+End');await page.keyboard.insertText('甲');await page.locator('#side-search').click();await page.locator('#search-query').fill('甲');await page.locator('#search-query').press('Enter');assert.equal(await page.locator('#search-results .search-hit').count(),3);await page.locator('#replace-text').fill('乙');await page.locator('#replace-all').click();await page.waitForFunction(()=>!document.body.classList.contains('busy'));assert.equal(await page.locator('#search-results .search-hit').count(),0);assert.ok((await editor.textContent()).includes('乙'));await page.locator('#undo').click();assert.equal(await page.locator('#search-results .search-hit').count(),3);await page.locator('#redo').click();assert.equal(await page.locator('#search-results .search-hit').count(),0);await page.locator('#check-format').click();await page.waitForFunction(()=>document.querySelector('#validation-result').textContent.includes('格式檢查通過'));assert.equal(await page.locator('header #edit-toc').count(),0);assert.deepEqual(errors,[]);await page.screenshot({path:'test-results/replace-desktop.png'});console.log('Windows WebView2：全書取代、單次復原／重做及 Rust 格式檢查通過，資料位於隔離測試目錄。');
}finally{await stop();}
