import {chromium,webkit} from 'playwright';import {readFile} from 'node:fs/promises';import assert from 'node:assert/strict';
const source=JSON.parse(await readFile('test-results/import-fixtures/EPUB3-原目錄.epub.frontbook','utf8'));
for(const engine of [chromium,webkit]){const browser=await engine.launch();try{
 const page=await browser.newPage({viewport:{width:1440,height:1000}});await page.goto('http://127.0.0.1:5173');
 await page.locator('#image-files + #font-files').getByText('字型',{exact:true}).click();
 const empty=page.getByText('無嵌入字型',{exact:true}),fonts=page.locator('#fonts > li');
 assert.ok(await empty.isVisible());assert.equal(await fonts.count(),0);
 await page.evaluate(()=>{
   const book={...window.__frontbook.snapshot().book,font_family:'serif',fonts:[
     {family:'書體 TC',weight:'normal',style:'normal',mime:'font/ttf',data:'AA=='},
     {family:'書體 TC',weight:'700',style:'italic',mime:'font/woff2',data:'AA=='},
   ]};
   window.isTauri=true;window.__FRONTBOOK_TEST_API__={invoke:async cmd=>cmd==='open_book'?{book,path:'fonts.frontbook',project_id:'fonts'}:null};
 });
 await page.locator('#open-book').click();await fonts.first().waitFor();
 assert.deepEqual(await fonts.allInnerTexts(),['書體 TC\n字重 400 · 直立體 · TTF','書體 TC\n字重 700 · 斜體 · WOFF2']);
 assert.ok(!await empty.isVisible());
 await page.evaluate(book=>{const first=book.toc[0];const target=book.chapters.find(c=>JSON.stringify(c.document).includes('"type":"image"'));first.chapter_id=target.id;let image;const scan=n=>{if(n.type==='image')image=n;for(const child of n.content??[])scan(child);};scan(target.document);if(!image)throw Error('缺少圖片樣書');first.anchor=image.attrs.id;book.toc=Array.from({length:150},(_,i)=>({...book.toc[0],label:'目錄項目'+i,children:[]}));window.isTauri=true;window.__FRONTBOOK_TEST_API__={invoke:async cmd=>cmd==='open_book'?{book,path:'sample.frontbook',project_id:'test'}:null};},source);
 await page.locator('#open-book').click();await page.waitForFunction(()=>document.querySelector('#title').value==='匯入測試');
 assert.equal(await fonts.count(),0,'切換書籍後不保留嵌入字型');assert.ok(await empty.isVisible());
 assert.equal(await page.locator('#chapter-files').evaluate(e=>e.open),true,'檔案清單保留展開');assert.equal(await page.locator('#outline').count(),0,'不應重複顯示章內大綱');
 assert.equal(await page.locator('.book-panel #book-toc').count(),0);await page.locator('#side-toc').click();await page.locator('#side-edit-toc').click();const toc=page.locator('#book-toc');assert.ok(await toc.evaluate(e=>e.scrollHeight>e.clientHeight&&e.clientHeight<400),'長目錄應有獨立捲動區');assert.equal(await page.locator('#toc-anchor').inputValue(),await page.evaluate(()=>window.__frontbook.snapshot().book.toc[0].anchor),'既有圖片錨點必須保留');await page.locator('#toc-apply').click();await page.waitForFunction(()=>!document.body.classList.contains('busy'));
 await page.locator('#side-files').click();const before=await page.evaluate(()=>window.__frontbook.snapshot().book);
 if(!await page.locator('#image-files').evaluate(e=>e.open))await page.locator('#image-files summary').click();await page.locator('#assets .asset-preview').first().click();await page.locator('#asset-preview-dialog img').evaluate(img=>new Promise((resolve,reject)=>{if(img.complete)return img.naturalWidth?resolve(true):reject(Error('圖片未載入'));img.onload=()=>resolve(true);img.onerror=()=>reject(Error('圖片未載入'));}));
 await page.screenshot({path:`test-results/image-preview-${engine.name()}.png`});assert.deepEqual(await page.evaluate(()=>window.__frontbook.snapshot().book),before,'查看圖片不能修改書籍');await page.keyboard.press('Escape');await page.waitForFunction(()=>!document.body.classList.contains('busy'));
 if(!await page.locator('#image-files').evaluate(e=>e.open))await page.locator('#image-files summary').click();await page.locator('#assets .asset-preview').first().click();await page.getByRole('button',{name:'關閉圖片預覽',exact:true}).click();await page.waitForFunction(()=>!document.body.classList.contains('busy'));
 if(!await page.locator('#image-files').evaluate(e=>e.open))await page.locator('#image-files summary').click();await page.locator('#assets .asset-preview').first().click();await page.locator('#asset-preview-dialog img').click();assert.equal(await page.locator('#asset-preview-dialog').evaluate(d=>d.open),true,'點圖片不關閉');await page.mouse.click(10,10);await page.locator('#asset-preview-dialog').waitFor({state:'detached',timeout:2000});await page.waitForFunction(()=>!document.body.classList.contains('busy'));
 if(!await page.locator('#image-files').evaluate(e=>e.open))await page.locator('#image-files summary').click();await page.locator('#assets .asset-preview').first().click();const bounds=await page.locator('#asset-preview-dialog').boundingBox();await page.mouse.click(bounds.x+12,bounds.y+100);await page.locator('#asset-preview-dialog').waitFor({state:'detached',timeout:2000});await page.waitForFunction(()=>!document.body.classList.contains('busy'));assert.deepEqual(await page.evaluate(()=>window.__frontbook.snapshot().book),before,'點外圍關閉不能修改書籍');
 const images=await page.locator('.ProseMirror figure').count();await page.locator('#assets .asset-insert').first().click();assert.equal(await page.locator('.ProseMirror figure').count(),images+1);await page.locator('#undo').click();assert.equal(await page.locator('.ProseMirror figure').count(),images);
 await page.screenshot({path:`test-results/sidebar-${engine.name()}.png`});
 }finally{await browser.close();}}
console.log('兩引擎：字型清單與切書、單一目錄與長清單捲動、圖片預覽不修改內容、關閉／Esc、獨立插入及復原通過。');
