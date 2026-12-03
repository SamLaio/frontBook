import {invoke,localService} from './transport';
let values:Record<string,string>={};
if(localService){try{values=await invoke<Record<string,string>>('get_preferences');}catch{ /* 偏好損毀時仍可開書。 */ }}
let pending=Promise.resolve();
export const preferences={
  getItem(key:string):string|null { if(localService)return values[key]??null;return localStorage.getItem(key); },
  setItem(key:string,value:string){
    if(!localService){localStorage.setItem(key,value);return;}
    values[key]=value;const snapshot={...values};
    pending=pending.then(()=>invoke('set_preferences',{preferences:snapshot})).then(()=>{}).catch(()=>{window.dispatchEvent(new Event('frontbook-preference-error'));});
  },
};
export async function flushPreferences(){await pending;}
