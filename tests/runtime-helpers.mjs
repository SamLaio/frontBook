import {spawn} from 'node:child_process';
import {mkdtemp,writeFile,mkdir} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import {join,resolve} from 'node:path';
import assert from 'node:assert/strict';
export async function startRuntime({profile,dialogs,startup,executable='src-tauri/target/debug/frontbook.exe',idleSeconds=45,args,cwd}={}){
 profile??=await mkdtemp(join(tmpdir(),'frontbook-runtime-'));await mkdir(profile,{recursive:true});
 const env={...process.env,FRONTBOOK_TEST_DATA_DIR:profile,FRONTBOOK_DATA_DIR:profile,FRONTBOOK_TEST_IDLE_SECONDS:String(idleSeconds)};
 if(dialogs){const file=join(profile,'dialogs.json');await writeFile(file,JSON.stringify(dialogs));env.FRONTBOOK_TEST_DIALOGS=file;}
 const child=spawn(resolve(executable),['--no-browser',...(args??(startup?[resolve(startup)]:[]))],{cwd,windowsHide:true,stdio:['ignore','pipe','pipe'],env});
 let output='',errors='';child.stdout.on('data',b=>output+=b);child.stderr.on('data',b=>errors+=b);let failure;child.on('error',e=>failure=e);
 let url;for(let i=0;i<300;i++){if(failure)throw failure;if(child.exitCode!==null)throw new Error(`服務提前結束：${errors}`);url=output.match(/FRONTBOOK_URL=(\S+)/)?.[1];if(url)break;await new Promise(r=>setTimeout(r,100));}
 assert.ok(url,'未取得本機服務網址');const parsed=new URL(url),token=new URLSearchParams(parsed.hash.slice(1)).get('session');
 async function rpc(command,args={}){const response=await fetch(parsed.origin+'/api',{method:'POST',headers:{'Content-Type':'application/json',Authorization:`Bearer ${token}`,Origin:parsed.origin},body:JSON.stringify({command,args})});assert.equal(response.status,200);const result=await response.json();if(!result.ok)throw new Error(result.error);return result.value;}
 async function exited(timeout=10000){if(child.exitCode!==null)return child.exitCode;return Promise.race([new Promise(r=>child.once('exit',r)),new Promise((_,reject)=>{const t=setTimeout(()=>reject(new Error('服務未按預期結束')),timeout);t.unref();})]);}
 async function stop(){if(child.exitCode===null){await rpc('shutdown').catch(()=>{});try{await exited();}catch{child.kill();await new Promise(r=>child.once('exit',r));}}}
 return{url,origin:parsed.origin,token,profile,child,rpc,exited,stop};
}
export async function ready(page){await page.waitForSelector('.ProseMirror',{state:'attached'});await page.waitForFunction(()=>!document.body.classList.contains('busy'));}
