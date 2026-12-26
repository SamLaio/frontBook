import {chromium,webkit} from 'playwright';import assert from 'node:assert/strict';
for(const engine of [chromium,webkit]){const browser=await engine.launch();try{const page=await browser.newPage({viewport:{width:1440,height:1000}});await page.goto('http://127.0.0.1:5173');const editor=page.locator('.ProseMirror');await editor.focus();await page.keyboard.press('Control+End');await page.keyboard.insertText('第一章專屬文字');await page.locator('#add-chapter').click();await page.getByRole('button',{name:'新增',exact:true}).click();await editor.focus();await page.keyboard.press('Control+End');await page.keyboard.insertText('第二章專屬文字');
 const before=await page.evaluate(()=>window.__frontbook.snapshot().book);await page.evaluate(()=>{window.isTauri=true;window.__FRONTBOOK_TEST_API__={invoke:async(cmd,args)=>{if(cmd!=='preview_chapter')return null;const c=args.book.chapters[args.index];const text=n=>n.text??(n.content??[]).map(text).join('');return{xhtml:`<html><head><title>${c.title}</title></head><body><p>${text(c.document)}</p></body></html>`,css:'/* 測試 CSS */ body { text-indent: 2em; }'};}};});
 await page.locator('#style-files summary').click();await page.locator('#open-css').click();await page.waitForFunction(()=>!document.body.classList.contains('busy'));assert.equal(await page.locator('#source-type').inputValue(),'css');assert.ok((await page.locator('#source-code').inputValue()).includes('測試 CSS'));
 await page.locator('#chapters button').first().click();await page.waitForFunction(()=>!document.body.classList.contains('busy'));assert.equal(await page.locator('#code').getAttribute('aria-pressed'),'true','點章節檔案保留原始碼頁');assert.equal(await page.locator('#source-type').inputValue(),'xhtml');assert.ok((await page.locator('#source-code').inputValue()).includes('第一章專屬文字'));
 await page.locator('#chapters button').nth(1).click();await page.waitForFunction(()=>!document.body.classList.contains('busy'));assert.ok((await page.locator('#source-code').inputValue()).includes('第二章專屬文字'));assert.ok(!(await page.locator('#source-code').inputValue()).includes('第一章專屬文字'));
 await page.selectOption('#source-type','original-css');await page.locator('#chapters button').nth(1).click();await page.waitForFunction(()=>!document.body.classList.contains('busy'));assert.equal(await page.locator('#source-type').inputValue(),'xhtml');assert.ok((await page.locator('#source-code').inputValue()).includes('第二章專屬文字'));
 await page.locator('#preview').click();await page.locator('#chapters button').first().click();await page.waitForFunction(()=>!document.body.classList.contains('busy'));assert.equal(await page.locator('#preview').getAttribute('aria-pressed'),'true');await page.locator('#code').click();await page.waitForFunction(()=>!document.body.classList.contains('busy'));assert.ok((await page.locator('#source-code').inputValue()).includes('第一章專屬文字'));assert.deepEqual(await page.evaluate(()=>window.__frontbook.snapshot().book),before,'檔案切換不應修改書籍');
 const code=page.locator('#source-code'),type=page.locator('#source-type');
 await page.evaluate(()=>{
   const api=window.__FRONTBOOK_TEST_API__,previous=api.invoke;
   api.invoke=async(cmd,args)=>{
     if(cmd==='validate_css'){
       if(!args.css.endsWith('}'))throw new Error('CSS 不完整');
       return;
     }
     if(cmd==='parse_chapter'){
       if(!args.source.endsWith('</p>'))throw new Error('段落未結束');
       const document=structuredClone(args.book.chapters[args.index].document);
       document.content.at(-1).content=[{type:'text',text:args.source.slice(3,-4)}];return document;
     }
     const result=await previous(cmd,args);
     if(cmd==='preview_chapter'&&args.book.custom_css)result.css=args.book.custom_css;
     return result;
   };
 });
 await type.selectOption('original-css');await page.waitForFunction(()=>document.querySelector('#source-code').readOnly);
 await type.selectOption('css');await page.waitForFunction(()=>!document.body.classList.contains('busy'));
 const css='body {color: rgb(12, 34, 56)}';
 await code.fill(css);
 await page.waitForFunction(()=>window.__frontbook.snapshot().book.custom_css);
 assert.equal(await editor.evaluate(el=>getComputedStyle(el).color),'rgb(12, 34, 56)');
 const preview=await (await page.locator('#preview-frame').elementHandle()).contentFrame();
 await preview.waitForFunction(()=>getComputedStyle(document.body).color==='rgb(12, 34, 56)');
 await code.press('Control+z');await page.waitForFunction(()=>!document.body.classList.contains('busy'));
 assert.deepEqual(await page.evaluate(()=>window.__frontbook.snapshot().book),before);
 await code.press('Control+y');await page.waitForFunction(()=>!document.body.classList.contains('busy'));
 assert.equal(await page.evaluate(()=>window.__frontbook.snapshot().book.custom_css),css);
 await code.fill('p {');await page.locator('#design').click();await page.locator('#revert-source').waitFor();
 assert.equal(await code.inputValue(),'p {');assert.equal(await page.evaluate(()=>window.__frontbook.snapshot().book.custom_css),css);
 await page.locator('#revert-source').click();assert.match(await code.inputValue(),/rgb\(12, 34, 56\)/);
 await page.locator('#reset-css').click();await page.waitForFunction(()=>!document.body.classList.contains('busy'));
 assert.deepEqual(await page.evaluate(()=>window.__frontbook.snapshot().book),before);
 await type.selectOption('xhtml');await page.waitForFunction(()=>!document.body.classList.contains('busy'));
 await code.fill('<p>未完成');await page.locator('#chapters button').nth(1).click();
 await page.locator('#revert-source').waitFor();assert.equal(await code.inputValue(),'<p>未完成');
 const xhtml=`<p>改寫正文\n  ${'a'.repeat(500)}</p>`;
 await code.fill(xhtml);
 const split=page.locator('#source-splitter'),frame=page.locator('#preview-frame');
 const bar=await split.boundingBox(),left=await code.boundingBox(),right=await frame.boundingBox();
 await page.mouse.move(bar.x+3,bar.y+40);await page.mouse.down();
 await page.mouse.move(bar.x+83,bar.y+40);await page.mouse.up();
 assert.ok((await code.boundingBox()).width>left.width+70);
 assert.ok((await frame.boundingBox()).width<right.width-70);
 assert.equal(await frame.evaluate(el=>getComputedStyle(el).pointerEvents),'auto');
 await split.press('Home');assert.equal(await split.getAttribute('aria-valuenow'),'25');
 await split.press('ArrowRight');assert.ok(Number(await split.getAttribute('aria-valuenow'))>25);
 assert.ok(await code.evaluate(el=>el.scrollWidth<=el.clientWidth),'長字串應在原始碼欄內折行');
 assert.equal(await code.inputValue(),xhtml,'折行應保留縮排與原有換行');
 await split.press('End');assert.equal(await split.getAttribute('aria-valuenow'),'75');
 await split.dblclick();assert.equal(await split.getAttribute('aria-valuenow'),'50');
 await page.locator('#design').click();await editor.waitFor();
 assert.equal(await split.isVisible(),false);
 assert.match(await editor.textContent(),/改寫正文/);
 await page.locator('#undo').click();assert.deepEqual(await page.evaluate(()=>window.__frontbook.snapshot().book),before);
 await page.evaluate(()=>{
   const api=window.__FRONTBOOK_TEST_API__,previous=api.invoke;
   api.invoke=async(cmd,args)=>{
     if(cmd!=='preview_chapter')return previous(cmd,args);
     const paragraphs=Array.from({length:160},(_,i)=>`<p id="段.${i}">${'文'.repeat(i<30?100:8)}</p>`);
     return {xhtml:`<html><body><h1>章${args.index}</h1>${paragraphs.join('')}</body></html>`,
       css:`body{writing-mode:${args.index?'vertical-rl':'horizontal-tb'}}p{min-block-size:60px;margin:0}`};
   };
 });
 await page.locator('#code').click();
 for(const chapter of [0,1]){
   await page.locator('#chapters button').nth(chapter).click();
   await preview.getByText(`章${chapter}`,{exact:true}).waitFor();
   assert.equal(await frame.getAttribute('sandbox'),'');
   // 跨片段導覽時，由測試端重新讀取沙箱內座標。
   const aligned=async i=>{
     for(let attempt=0;attempt<50;attempt++){
       if(await preview.evaluate(({chapter,i})=>{
         if(i===0)return Math.abs(scrollX)<2&&Math.abs(scrollY)<2;
         const rect=document.getElementById(`段.${i}`).getBoundingClientRect();
         if(i===159)return rect.left>=0&&rect.bottom<=innerHeight;
         return Math.abs(chapter?rect.right-innerWidth:rect.top)<2;
       },{chapter,i}))return;
       await new Promise(resolve=>setTimeout(resolve,50));
     }
     assert.fail(`${engine.name()} 章 ${chapter} 未對準第 ${i} 段`);
   };
   const scrollToParagraph=i=>code.evaluate((source,i)=>{
     // 用原生 textarea 量測段首前的實際折行，不依賴預覽的捲動比例。
     const probe=source.cloneNode();
     Object.assign(probe.style,{visibility:'hidden',position:'fixed',width:source.clientWidth+'px',height:'0',overflow:'hidden'});
     probe.value='';
     document.body.append(probe);
     const line=probe.scrollHeight;
     probe.value=source.value.slice(0,source.value.indexOf(`<p id="段.${i}">`));
     source.scrollTop=probe.scrollHeight-line+16;
     probe.remove();
   },i);
   await code.focus();
   await code.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve))));
   await scrollToParagraph(66);await aligned(66);
   assert.ok(await code.evaluate(e=>e===document.activeElement));
   const top=await code.evaluate(e=>e.scrollTop);
   await preview.evaluate(()=>scrollTo(0,0));
   assert.equal(await code.evaluate(e=>e.scrollTop),top);
   await split.press(chapter?'End':'Home');
   await scrollToParagraph(48);await aligned(48);
   await code.evaluate(e=>{e.scrollTop=e.scrollHeight;});
   await aligned(159);
   await code.evaluate(e=>{e.scrollTop=0;});
   await aligned(0);
 }
 assert.deepEqual(await page.evaluate(()=>window.__frontbook.snapshot().book),before);
 }finally{await browser.close();}}
console.log('兩引擎：原始碼導覽、橫排及直排同步捲動、分隔線拖曳與折行、CSS 即時套用與還原、來源唯讀、錯誤保留、章節編輯及復原通過。');
