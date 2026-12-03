import {writeFile} from 'node:fs/promises';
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

const name=process.env.FRONTBOOK_LONG_SINGLE==='1'?'長篇-單章':'長篇-多章';const fixture=JSON.parse(await readFile(`test-results/import-fixtures/${name}.frontbook`,'utf8'));await writeFile(join(profile,'recovery.frontbook'),JSON.stringify(fixture));let monitor;const metrics=join(profile,'memory.json');let started;
try{
 const page=await start();monitor=spawn('python',['tools/monitor-test-memory.py',String(child.pid),metrics],{windowsHide:true,stdio:'ignore'});started=Date.now();await page.waitForFunction(()=>document.querySelector('#dialog').open||document.querySelector('#validation-panel').open);if(!await page.locator('#dialog').evaluate(d=>d.open))throw Error(await page.locator('#validation-result').textContent());await page.locator('#dialog').getByRole('button',{name:'復原',exact:true}).click();await page.waitForFunction(()=>document.querySelector('#title').value==='長篇匯入驗收');const editor=page.locator('.ProseMirror');const before=await editor.textContent();assert.ok(before.length>10000);
 await editor.focus();await page.keyboard.press('Control+End');await page.keyboard.insertText('長篇新增驗收');await page.locator('#undo').click();assert.ok(!(await editor.textContent()).includes('長篇新增驗收'));await page.locator('#redo').click();assert.ok((await editor.textContent()).includes('長篇新增驗收'));
 await page.locator('#side-search').click();await page.locator('#search-query').fill('長篇新增驗收');await page.locator('#search-query').press('Enter');await page.locator('#search-results .search-hit').first().click();await page.waitForFunction(()=>getSelection().toString()==='長篇新增驗收');
 await page.locator('#check-format').click();await page.waitForFunction(()=>document.querySelector('#validation-result').textContent.includes('格式檢查通過'));let draft;for(let i=0;i<80;i++){draft=await readFile(join(profile,'recovery.frontbook'),'utf8');if(draft.includes('長篇新增驗收'))break;await new Promise(r=>setTimeout(r,100));}assert.ok(draft.includes('長篇新增驗收'));const parsed=JSON.parse(draft);const plain=n=>(n.text??'')+(n.content??[]).map(plain).join('');const count=parsed.chapters.map(c=>plain(c.document)).join('').match(/[一-鿿]/gu)?.length??0;assert.ok(count>=200000);await page.screenshot({path:`test-results/import-${name}.png`});console.log(name+'：原生載入、輸入、復原／重做、搜尋、自動復原與格式檢查通過，'+(Date.now()-started)+' ms');
}finally{await stop();if(monitor&&monitor.exitCode===null)await new Promise(resolve=>monitor.once('exit',resolve));console.log('MEMORY:'+await readFile(metrics,'utf8'));console.log('PROFILE:'+profile);}
