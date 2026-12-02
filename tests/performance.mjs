import { chromium } from 'playwright';
import { writeFile } from 'node:fs/promises';
const browser=await chromium.launch({headless:true});
try{
 const page=await browser.newPage({viewport:{width:1440,height:1000}});await page.goto('http://127.0.0.1:5173');const editor=page.getByRole('textbox',{name:'章節內容'});await editor.focus();await page.keyboard.press('Control+End');
 const results=[];
 for(const size of [10000,50000]){
  const text='中文排版測試。'.repeat(Math.ceil(size/7)).slice(0,size);const start=Date.now();await page.keyboard.insertText(text);await page.waitForFunction(n=>document.querySelector('.ProseMirror').textContent.length>=n,size);const elapsed=Date.now()-start;
  const undoStart=Date.now();await page.locator('#undo').click();const undo=Date.now()-undoStart;results.push({characters:size,insertMs:elapsed,undoMs:undo});
 }
 await writeFile('test-results/performance.json',JSON.stringify(results,null,2));console.log(JSON.stringify(results));
}finally{await browser.close();}
