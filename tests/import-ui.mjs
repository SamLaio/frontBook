import {setMetadata} from './ui-helpers.mjs';
import {chromium,webkit} from 'playwright';import {readFile} from 'node:fs/promises';import assert from 'node:assert/strict';
const imported=JSON.parse(await readFile('test-results/import-fixtures/EPUB3-原目錄.epub.frontbook','utf8'));
for(const engine of [chromium,webkit]){const browser=await engine.launch();try{const page=await browser.newPage({viewport:{width:1440,height:1000}});await page.goto('http://127.0.0.1:5173');await setMetadata(page,{title:'原工作書'});const before=await page.evaluate(()=>window.__frontbook.snapshot().book);
 await page.evaluate(book=>{
  const warning={path:'第一章.xhtml',line:null,message:'未完整還原樣式：padding: 0',blocking:false};
  const reports=[
   {state:'choose',phase:'請查看分析結果',roots:['a.opf','b.opf'],issues:[]},
   {state:'blocked',phase:'請查看分析結果',issues:[...Array(1997).fill(warning),{...warning,path:'第二章.xhtml'},
    {path:'b.opf',line:17,message:'缺少圖片',blocking:true},{path:'第三章.xhtml',line:null,message:'缺少必要內容',blocking:true}]},
   {state:'error',phase:'封裝損毀',issues:[]},
  ];
  window.isTauri=true;window.__mockCalls=[];window.__FRONTBOOK_TEST_API__={invoke:async(cmd,args)=>{window.__mockCalls.push([cmd,args]);if(cmd==='open_book')return{book:null,path:null,import_id:'fixture-job'};if(cmd==='import_status')return reports.shift()??{id:'fixture-job',state:'ready',phase:'分析完成',source_name:'fixture.epub',roots:[],issues:book.import_info.issues,title:book.metadata.title,author:book.metadata.author,version:'3.0',chapters:book.chapters.length,images:book.assets.length,toc_items:3,preview:`<html><head><style>body{background:rgb(240,230,210)}</style></head><body><p>轉換預覽</p><img src="data:${book.assets[0].mime};base64,${book.assets[0].data}" /></body></html>`};if(cmd==='commit_epub_import')return book;return null;}};},imported);
 await page.locator('#open-book').click();await page.locator('#import-root').selectOption('1');await page.locator('#import-analyze').click();
 const issues=page.locator('#import-issues li');await issues.first().waitFor();
 assert.equal(await issues.first().textContent(),'無法匯入｜b.opf 第 17 行：缺少圖片');
 assert.equal(await issues.nth(1).textContent(),'無法匯入｜第三章.xhtml：缺少必要內容');
 assert.match(await page.locator('#import-progress').textContent(),/無法匯入.*2 項/);
 assert.equal(await issues.count(),4);assert.match(await issues.nth(2).textContent(),/第一章.*1997 次/);assert.match(await issues.nth(3).textContent(),/第二章/);
 assert.ok(await page.locator('#import-accept').isDisabled());await page.locator('#import-cancel').click();
 await page.locator('#open-book').click();await page.getByText('封裝損毀').waitFor();
 assert.ok(await page.locator('#import-accept').isDisabled());await page.locator('#import-cancel').click();
 await page.locator('#open-book').click();await page.locator('#import-accept:not([disabled])').waitFor();await page.locator('#import-cancel').click();await page.waitForFunction(()=>!document.body.classList.contains('busy'));assert.deepEqual(await page.evaluate(()=>window.__frontbook.snapshot().book),before);
 await page.locator('#open-book').click();await page.locator('#import-accept:not([disabled])').waitFor();await page.locator('#import-preview-box summary').click();assert.ok(await page.locator('#import-preview').isVisible());await page.frameLocator('#import-preview').locator('img').evaluate(img=>new Promise((resolve,reject)=>{if(img.complete)return img.naturalWidth>0?resolve(true):reject(Error('封面載入失敗'));img.onload=()=>resolve(true);img.onerror=()=>reject(Error('封面載入失敗'));}));assert.equal(await page.frameLocator('#import-preview').locator('body').evaluate(node=>getComputedStyle(node).backgroundColor),'rgb(240, 230, 210)');await page.locator('#import-accept').click();await page.getByRole('button',{name:'放棄',exact:true}).click();await page.waitForFunction(()=>document.querySelector('#title').value==='匯入測試');assert.ok(!(await page.locator('#save-status').textContent()).includes('有未儲存變更'),'未修改的匯入書不應有儲存提示');assert.equal(await page.evaluate(()=>window.__frontbook.snapshot().book.toc_mode),'original');assert.ok(JSON.stringify(await page.evaluate(()=>window.__frontbook.snapshot().book.toc)).includes('原書第一節'));assert.equal(await page.locator('#chapters button').count(),3);
 await page.locator('#open-book').click();await page.locator('#import-accept:not([disabled])').waitFor();await page.locator('#import-accept').click();await page.waitForFunction(()=>!document.body.classList.contains('busy')||document.querySelector('#dialog').open);assert.equal(await page.locator('#dialog').evaluate(d=>d.open),false,'未編輯 EPUB 直接切換不提示');
 await page.screenshot({path:`test-results/import-ui-${engine.name()}.png`});
 }finally{await browser.close();}}
console.log('兩引擎的版本選擇、阻擋原因排序、重複差異合併、分析失敗、匯入摘要／預覽、取消保留原書、接受及未儲存保護、原目錄、圖片與模式復原通過。');
