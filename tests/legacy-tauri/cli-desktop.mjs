import {spawn} from 'node:child_process';
import {chromium} from 'playwright';
import {mkdtemp,copyFile,readFile} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import {join,resolve} from 'node:path';
import {createServer} from 'node:net';
import {createHash} from 'node:crypto';
import assert from 'node:assert/strict';
const executable=resolve('src-tauri/target/debug/frontbook.exe');
const root=await mkdtemp(join(tmpdir(),'frontbook-cli-'));
const project=resolve('test-results/fixture.frontbook');
const epub=resolve(process.env.FRONTBOOK_CLI_EPUB??'test-results/import-fixtures/EPUB3-原目錄.epub');
const expected=JSON.parse(await readFile(project,'utf8'));
await copyFile(project,join(root,'中文 專案.frontbook'));
await copyFile(epub,join(root,'中文 書籍.epub'));
const hash=async p=>createHash('sha256').update(await readFile(p)).digest('hex');
const original=await hash(epub);
async function launch(args,test){
 const probe=createServer();await new Promise(r=>probe.listen(0,'127.0.0.1',r));const port=probe.address().port;await new Promise(r=>probe.close(r));
 const profile=await mkdtemp(join(root,'case-'));
 const child=spawn(executable,args,{cwd:root,windowsHide:true,stdio:'ignore',env:{...process.env,FRONTBOOK_TEST_DATA_DIR:join(profile,'data'),WEBVIEW2_USER_DATA_FOLDER:join(profile,'webview'),WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:`--remote-debugging-port=${port}`}});
 let browser,failure;child.on('error',e=>failure=e);
 try{
  for(let i=0;i<150;i++){if(failure)throw failure;if(child.exitCode!==null)throw new Error('程式提前結束');try{browser=await chromium.connectOverCDP(`http://127.0.0.1:${port}`);break;}catch{await new Promise(r=>setTimeout(r,100));}}
  assert.ok(browser);const page=browser.contexts()[0].pages().find(p=>!p.url().startsWith('devtools:'));await page.waitForSelector('.ProseMirror');await test(page);
 }finally{if(browser)await browser.close();if(child.exitCode===null){child.kill();await new Promise(r=>child.once('exit',r));}}
}
await launch(['中文 專案.frontbook'],async page=>{
 await page.waitForFunction(title=>document.querySelector('#title').value===title,expected.metadata.title);
 assert.equal(await page.locator('#save-status').textContent().then(s=>s.includes('有未儲存變更')),false);
 assert.equal(await page.evaluate(()=>window.__FRONTBOOK_TEST_API__.invoke('take_startup_file')),null);
});
await launch([join(root,'中文 書籍.epub')],async page=>{
 await page.locator('#import-accept:not([disabled])').waitFor({timeout:120000});
 await page.locator('#import-cancel').click();await page.waitForFunction(()=>!document.body.classList.contains('busy'));
 assert.equal(await page.locator('#title').inputValue(),'未命名書籍');
});
await launch([join(root,'中文 書籍.epub')],async page=>{
 await page.locator('#import-accept:not([disabled])').waitFor({timeout:120000});
 await page.locator('#import-accept').click();await page.waitForFunction(()=>document.querySelector('#message').textContent.includes('EPUB 已匯入'),null,{timeout:120000});
 assert.ok(await page.locator('#chapters button').count()>1);
 await page.locator('#check-format').click();await page.waitForFunction(()=>document.querySelector('#validation-result').textContent.includes('格式檢查通過'),null,{timeout:120000});
});
await launch(['不存在.epub'],page=>page.waitForFunction(()=>document.querySelector('#message').textContent.includes('os error 2')));
await launch(['a.epub','b.epub'],page=>page.waitForFunction(()=>document.querySelector('#message').textContent.includes('一次只能')));
assert.equal(await hash(epub),original);assert.equal(await hash(join(root,'中文 書籍.epub')),original);
console.log('Windows 命令列：中文／空白／相對及絕對路徑、專案開啟、EPUB 取消與匯入、格式檢查及無效參數通過；來源檔未改變。');
