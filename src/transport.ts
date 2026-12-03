declare global {
  interface Window { __FRONTBOOK_TEST_API__?: { invoke:<T>(command:string,args?:Record<string,unknown>)=>Promise<T> } }
}
let token='';
if(location.hostname==='127.0.0.1'){
  const initial=new URLSearchParams(location.hash.slice(1)).get('session');
  try { token=initial??sessionStorage.getItem('frontbook.session')??'';if(initial)sessionStorage.setItem('frontbook.session',initial); } catch { token=initial??''; }
  if(initial)history.replaceState(null,'',location.pathname+location.search);
}
export const localService=/^[a-f0-9]{64}$/.test(token);
let socket:WebSocket|undefined;
let connected=false;
if(localService){
  for(let attempt=0;attempt<6&&!connected;attempt++){
    try { await new Promise<void>((resolve,reject)=>{
      const connection=new WebSocket(`ws://${location.host}/session`,['frontbook',token]);
      connection.onopen=()=>{socket=connection;connected=true;resolve();};
      connection.onerror=()=>reject(new Error('本機服務無法連線，或已有其他編輯分頁。請回到原分頁，或重新執行 frontbook.exe。'));
    }); } catch(error){
      if(attempt===5){document.body.textContent=String(error);throw error;}
      await new Promise(resolve=>setTimeout(resolve,500));
    }
  }
  if(socket)socket.onclose=()=>{connected=false;window.dispatchEvent(new Event('frontbook-disconnected'));};
}
export function hasBackend(){return localService || !!(import.meta.env.DEV&&window.__FRONTBOOK_TEST_API__);}
export async function invoke<T>(command:string,args:Record<string,unknown>={}):Promise<T>{
  if(import.meta.env.DEV&&window.__FRONTBOOK_TEST_API__)return window.__FRONTBOOK_TEST_API__.invoke<T>(command,args);
  if(!localService||!connected)throw new Error('請先執行 frontbook.exe，再使用本機檔案功能。');
  const response=await fetch('/api',{method:'POST',headers:{'Content-Type':'application/json',Authorization:`Bearer ${token}`},body:JSON.stringify({command,args})});
  if(!response.ok)throw new Error(`本機服務請求失敗（${response.status}）。請確認服務仍在執行。`);
  const result=await response.json() as {ok:boolean;value:T;error?:string};
  if(!result.ok)throw new Error(result.error??'本機操作失敗。');
  return result.value;
}
