import {newId} from './book-state';

// 用純文字套用與 textarea 相同的折行規則，不把左欄內容當成 HTML。
function blockOffsets(text:string,width:number,fontSize:string){
  const mirror=document.createElement('div');
  mirror.className='source-measure';
  mirror.style.width=`${width}px`;
  mirror.style.fontSize=fontSize;
  // 直接寫在清單項目、儲存格或引言內的行內文字，核心會自動補一段 p。
  const blocks=/<!--[\s\S]*?-->|<!\[CDATA\[[\s\S]*?\]\]>|<(?:p|h[1-3]|figure)\b|<(?:li|td|th|blockquote)\b[^>]*>(?!\s*<(?:p|h[1-3]|figure|ul|ol|blockquote|table)\b)/g;
  let start=0;
  for(const match of text.matchAll(blocks)){
    if(match[0].startsWith('<!'))continue;
    const mark=document.createElement('span');
    mark.textContent='<';
    mirror.append(text.slice(start,match.index),mark);
    start=match.index+1;
  }
  mirror.append(text.slice(start));
  document.body.append(mirror);
  const offsets=Array.from(mirror.querySelectorAll('span'),mark=>mark.offsetTop);
  mirror.remove();
  return offsets;
}

export function connectSourceScroll(source:HTMLTextAreaElement,frame:HTMLIFrameElement,activeText:()=>string){
  let targets:string[]=[],offsets:number[]=[];
  let measured='',width=0,fontSize='',pending=false,ready=false;
  let last='',resizeTimer:number;
  function prepare(doc:Document){
    ready=false;
    targets=Array.from(doc.body.querySelectorAll<HTMLElement>('p,h1,h2,h3,figure'),(block,i)=>{
      if(!block.id)block.id=newId();
      if(!i)block.style.scrollMarginBlockStart='100vmax';
      return block.id;
    });
  }
  function sync(){
    if(pending)return;
    pending=true;
    requestAnimationFrame(()=>{
      pending=false;
      const text=activeText();
      if(!ready||!text||!targets.length||!source.clientWidth)return;
      const top=source.scrollTop,max=source.scrollHeight-source.clientHeight;
      let index=0;
      if(top>0&&top>=max-1)index=targets.length-1;
      else if(top>0){
        if(text!==measured||source.clientWidth!==width||source.style.fontSize!==fontSize){
          measured=text;width=source.clientWidth;fontSize=source.style.fontSize;
          offsets=blockOffsets(text,width,fontSize);
        }
        const line=top+parseFloat(getComputedStyle(source).lineHeight)/2;
        let end=offsets.length;
        while(index+1<end){
          const mid=Math.floor((index+end)/2);
          if(offsets[mid]<=line)index=mid;else end=mid;
        }
      }
      // 只切換同一份 srcdoc 的錨點，保留沙箱隔離，也不增加瀏覽歷程。
      const id=targets[index];
      if(!id||id===last)return;
      last=id;
      frame.contentWindow?.location.replace(`about:srcdoc#${encodeURIComponent(id)}`);
    });
  }
  frame.addEventListener('load',()=>{ready=true;last='';sync();});
  frame.addEventListener('pointerenter',()=>{last='';});
  source.addEventListener('scroll',sync);
  const resize=new ResizeObserver(()=>{
    clearTimeout(resizeTimer);
    resizeTimer=window.setTimeout(()=>{last='';sync();},80);
  });
  resize.observe(source);
  resize.observe(frame);
  return {prepare,sync};
}
