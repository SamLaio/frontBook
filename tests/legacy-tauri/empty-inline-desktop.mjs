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

const fixture={schema_version:1,id:'empty-inline-book',metadata:{title:'空行內標記回歸',author:'測試作者',translator:'',language:'zh-TW',publisher:'',isbn:''},vertical:false,styles:{font_size:20,line_height:1.9,paragraph_spacing:1,paragraph_indent:0},chapters:[{id:'chapter-one',title:'第一章',include_in_toc:true,document:{type:'doc',content:[{type:'heading',attrs:{id:'heading-one',level:1,toc:true},content:[{type:'text',text:'第一章'}]},{type:'paragraph',attrs:{id:'paragraph-one',style:'body',indent:null},content:[{type:'tcy'},{type:'ruby',attrs:{annotation:''}},{type:'text',text:'原有正文'}]},{type:'paragraph',attrs:{id:'blank-paragraph',style:'body',indent:null}}]}}],assets:[],cover_id:null};
await writeFile(join(profile,'recovery.frontbook'),JSON.stringify(fixture));
try{
 const page=await start();await page.getByRole('button',{name:'復原',exact:true}).last().click();await page.waitForFunction(()=>document.querySelector('#title').value==='空行內標記回歸');
 const editor=page.locator('.ProseMirror');await editor.focus();await page.keyboard.press('Control+End');await page.keyboard.insertText('繼續編輯');
 let draft;for(let i=0;i<80;i++){draft=await readFile(join(profile,'recovery.frontbook'),'utf8');if(draft.includes('繼續編輯'))break;await new Promise(r=>setTimeout(r,100));}assert.ok(draft.includes('繼續編輯'));assert.ok(!(await page.locator('#save-status').textContent()).includes('失敗'));
 await page.locator('#preview').click();const content=page.locator('#preview-frame').contentFrame();await content.locator('p').first().waitFor();assert.ok((await content.locator('body').textContent()).includes('原有正文'));assert.equal(await content.locator('ruby,.tcy').count(),0);
 console.log('Windows：含空白 Ruby／直排內橫排／段落的草稿成功復原、繼續編輯、自動復原寫入及預覽。');
}finally{await stop();}
