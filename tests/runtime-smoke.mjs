import {chromium,webkit} from 'playwright';import assert from 'node:assert/strict';import {startRuntime,ready} from './runtime-helpers.mjs';
for(const engine of [chromium,webkit]){
 const runtime=await startRuntime();const browser=await engine.launch();
 try{const page=await browser.newPage();const errors=[];page.on('pageerror',e=>errors.push(e.message));await page.goto(runtime.url);await ready(page);assert.equal(await page.locator('#quit-app').isVisible(),true);console.log(engine.name(),'本機服務與介面已連線');await page.locator('#quit-app').click();await runtime.exited();assert.match(await page.locator('body').textContent(),/已結束/);assert.deepEqual(errors,[]);}
 finally{await browser.close();await runtime.stop();}
}
