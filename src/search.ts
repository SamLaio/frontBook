import type { Book } from './book-state';
import { schema } from './editor-model';

export interface SearchHit {chapterId:string;chapterTitle:string;from:number;to:number;atom:boolean;kind:string;before:string;match:string;after:string;attribute?:'text'|'alt'|'caption';offset?:number;contiguous?:boolean}
export function searchBook(book:Book,query:string,limit=500){
  const hits:SearchHit[]=[];let total=0;
  if(!query)return {hits,total};
  const pattern=new RegExp(query.replace(/[.*+?^${}()|[\]\\]/g,'\\$&'),'giu');
  for(const chapter of book.chapters){
    const doc=schema.nodeFromJSON(chapter.document);
    const collect=(text:string,positions:number[],kind:string,atom=false,atomTo=0,attribute?:SearchHit['attribute'])=>{
      pattern.lastIndex=0;
      for(const match of text.matchAll(pattern)){
        total++;if(hits.length>=limit)continue;const start=match.index!,end=start+match[0].length;
        hits.push({attribute,offset:atom?start:undefined,contiguous:atom||positions.slice(start,end).every((p,i)=>i===0||p===positions[start+i-1]+1),chapterId:chapter.id,chapterTitle:chapter.title,from:positions[start],to:atom?atomTo:positions[end-1]+1,atom,kind,
          before:Array.from(text.slice(Math.max(0,start-60),start)).slice(-30).join(''),match:match[0],after:Array.from(text.slice(end,end+80)).slice(0,40).join('')});
      }
    };
    doc.descendants((node,pos)=>{
      if(node.isTextblock){
        let text='';const positions:number[]=[];
        node.descendants((child,offset)=>{if(child.isText){const value=child.text!;text+=value;for(let i=0;i<value.length;i++)positions.push(pos+1+offset+i);}else if(child.type.name==='footnote'){collect(text,positions,node.type.name==='heading'?'標題':'內文');text='';positions.length=0;}else if(child.type.name==='hard_break'){text+='\n';positions.push(pos+1+offset);}});
        collect(text,positions,node.type.name==='heading'?'標題':'內文');
      }
      if(node.type.name==='footnote')collect(node.attrs.text,Array(node.attrs.text.length).fill(pos),'註腳',true,pos+node.nodeSize,'text');
      if(node.type.name==='image'){
        for(const attribute of ['alt','caption'] as const){const text=String(node.attrs[attribute]??'');collect(text,Array(text.length).fill(pos),attribute==='alt'?'圖片替代文字':'圖說',true,pos+node.nodeSize,attribute);}
      }
    });
  }
  return {hits,total};
}
