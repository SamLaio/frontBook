export async function setMetadata(page,values){
 await page.waitForFunction(()=>!document.body.classList.contains('busy'));
 if(!await page.locator('#book-info-dialog').evaluate(d=>d.open)){await page.locator('#side-settings').click();await page.locator('#book-info').click();}
 for(const [key,value]of Object.entries(values))await page.locator('#'+key).fill(value);
 await page.getByRole('button',{name:'關閉書籍資料',exact:true}).click();await page.locator('#side-files').click();
}

export async function setTheme(page,value){
 const previous=await page.locator('[data-side-tab][aria-pressed="true"]').getAttribute('data-side-tab');
 await page.locator('#side-settings').click();await page.selectOption('#theme',value);if(previous!=='settings')await page.locator('#side-'+previous).click();
}
