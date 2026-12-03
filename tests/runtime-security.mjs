import {chromium} from 'playwright';import assert from 'node:assert/strict';import http from 'node:http';import {startRuntime,ready} from './runtime-helpers.mjs';
const runtime=await startRuntime({idleSeconds:2});const browser=await chromium.launch();
try{
 const page=await browser.newPage();await page.goto(runtime.url);await ready(page);assert.ok(!page.url().includes('session='));
 const headers={'Content-Type':'application/json',Authorization:`Bearer ${runtime.token}`,Origin:runtime.origin};const body=JSON.stringify({command:'get_recovery',args:{}});
 assert.equal((await fetch(runtime.origin+'/api',{method:'POST',headers:{'Content-Type':'application/json'},body})).status,401);
 assert.equal((await fetch(runtime.origin+'/api',{method:'POST',headers:{...headers,Origin:'https://evil.example'},body})).status,403);
 assert.equal((await fetch(runtime.origin+'/api',{method:'POST',headers:{...headers,Origin:'null'},body})).status,403);
 const wrongHost=await new Promise((resolve,reject)=>{const request=http.request(runtime.origin+'/api',{method:'POST',headers:{...headers,Host:'evil.example'}},response=>{response.resume();resolve(response.statusCode);});request.on('error',reject);request.end(body);});assert.equal(wrongHost,403);
 assert.equal((await fetch(runtime.origin+'/..%2f..%2fCargo.toml')).status,404);
 assert.equal((await fetch(runtime.origin+'/api',{method:'POST',headers,body:'{'})).status,400);
 const oversized=await new Promise((resolve,reject)=>{const request=http.request(runtime.origin+'/api',{method:'POST',headers:{...headers,'Content-Length':'100000001'}},response=>{response.resume();resolve(response.statusCode);});request.on('error',reject);request.end();});assert.equal(oversized,413);
 const index=await fetch(runtime.origin);assert.match(index.headers.get('content-security-policy'),/frame-ancestors 'none'/);assert.equal(index.headers.get('x-content-type-options'),'nosniff');
 await assert.rejects(runtime.rpc('unknown'),/不支援/);
 const duplicate=await browser.newPage();await duplicate.goto(runtime.url);await duplicate.waitForFunction(()=>document.body.textContent.includes('其他編輯分頁'),null,{timeout:10000});await duplicate.close();
 await page.waitForTimeout(2500);assert.equal(runtime.child.exitCode,null,'有效編輯連線不應因閒置自動結束');await page.close();await runtime.exited(10000);
 console.log('安全與生命週期：未授權／跨來源／錯誤 Host／超大請求／路徑穿越拒絕，單一分頁與離開後退出通過。');
}finally{await browser.close();await runtime.stop();}
