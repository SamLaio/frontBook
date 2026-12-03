import {setMetadata} from './ui-helpers.mjs';
import {chromium,webkit} from 'playwright';import assert from 'node:assert/strict';
for(const engine of [chromium,webkit]){const browser=await engine.launch();try{
 const page=await browser.newPage();await page.goto('http://127.0.0.1:5173');
 await page.evaluate(()=>{window.isTauri=true;const book=window.__frontbook.snapshot().book;window.__FRONTBOOK_TEST_API__={invoke:async(cmd)=>cmd==='open_book'?{book:structuredClone(book),path:'saved.frontbook',project_id:'test'}:cmd==='new_book'?structuredClone(book):cmd==='save_book'?'saved.frontbook':null};});
 const openClean=async()=>{await page.locator('#open-book').click();await page.waitForFunction(()=>!document.body.classList.contains('busy')||document.querySelector('#dialog').open);assert.equal(await page.locator('#dialog').evaluate(d=>d.open),false,'未變更內容不應要求儲存');};
 await openClean();await openClean();await setMetadata(page,{author:'暫時修改'});await setMetadata(page,{author:''});await openClean();
 await setMetadata(page,{author:'修改'});await page.locator('#open-book').click();await page.getByRole('button',{name:'取消',exact:true}).click();await page.waitForFunction(()=>!document.body.classList.contains('busy'));
 await page.locator('#undo').click();await openClean();
 await setMetadata(page,{author:'已存內容'});await page.locator('#save-book').click();await page.waitForFunction(()=>!document.body.classList.contains('busy'));await openClean();
 await page.locator('#new-book').click();await page.waitForFunction(()=>!document.body.classList.contains('busy'));await openClean();
 }finally{await browser.close();}}
console.log('兩引擎：初始範本、未修改專案、復原回原內容不提示；真正修改仍提示。');
