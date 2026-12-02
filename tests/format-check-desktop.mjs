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
 const page=await start();await setMetadata(page,{title:'格式檢查測試書'});await setMetadata(page,{author:'測試作者'});
 const before=await page.locator('#save-status').textContent();await page.locator('#check-format').click();await page.waitForFunction(()=>document.querySelector('#validation-result').textContent.includes('格式檢查通過'));
 assert.ok((await page.locator('#validation-result').textContent()).includes('個檔案'));assert.equal(await page.locator('#save-status').textContent(),before);assert.equal(await page.locator('#validation-panel').evaluate(n=>n.open),true);
 await setMetadata(page,{author:''});await page.locator('#check-format').click();await page.waitForFunction(()=>document.querySelector('#validation-result').textContent.includes('書名與作者'));assert.equal(await page.locator('#author').inputValue(),'');
 console.log('Windows：格式檢查按鈕、實際 EPUB 通過報告、必要資料錯誤提示及未儲存狀態保留通過。');
}finally{await stop();}
