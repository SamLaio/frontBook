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

process.env.PATH=join(process.env.SystemRoot||'C:/Windows','System32');
const output=join(profile,'no-java.epub');
try{
 const page=await start();await setMetadata(page,{title:'Rust 直接匯出'});await setMetadata(page,{author:'測試作者'});const editor=page.locator('.ProseMirror');await editor.focus();await page.keyboard.press('Control+End');await page.keyboard.insertText('不需要 Java 的匯出測試。');
 await page.locator('#export-book').click();console.log('匯出對話框目的路徑：'+output);
 let bytes;for(let i=0;i<240;i++){try{bytes=await readFile(output);break;}catch{}await new Promise(r=>setTimeout(r,500));}
 assert.ok(bytes,'未收到匯出檔案');assert.equal(bytes.readUInt32LE(0),0x04034b50);await page.waitForFunction(()=>document.querySelector('#message').textContent.includes('已匯出 EPUB：'));console.log('無 Java PATH：Rust 原生匯出成功，ZIP 標頭與 UI 成功訊息通過。');
}finally{await stop();}
