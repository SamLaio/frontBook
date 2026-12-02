import {EditorState} from 'prosemirror-state';
import {schema} from './editor-model';
import {preservesTargets,type Book} from './book-state';
import {searchBook,type SearchHit} from './search';
export const hitKey=(h:SearchHit)=>[h.chapterId,h.from,h.to,h.attribute??'',h.offset??''].join(':');
export function replaceBook(book:Book,query:string,replacement:string,selected?:string){
 const found=searchBook(book,query,selected?500:Infinity).hits;
 const hits=found.filter(h=>(!selected||hitKey(h)===selected)&&h.match!==replacement);
 if(!hits.length)return{book,count:0};
 if(hits.some(h=>h.contiguous===false))throw new Error('取代範圍跨越註音或錨點，請分段取代；內容未修改。');
 const bytes=(s:string)=>new TextEncoder().encode(s).length;
 const escaped=(s:string)=>bytes(JSON.stringify(s).slice(1,-1));
 if(bytes(JSON.stringify(book))+hits.reduce((n,h)=>n+escaped(replacement)-escaped(h.match),0)>80_000_000)throw new Error('取代後將超過 80 MB 專案上限，內容未修改。');
 const chapters=book.chapters.map(chapter=>{
  const changes=hits.filter(h=>h.chapterId===chapter.id);if(!changes.length)return chapter;
  const tr=EditorState.create({doc:schema.nodeFromJSON(chapter.document)}).tr;
  for(const h of changes.sort((a,b)=>b.from-a.from||(b.offset??0)-(a.offset??0))){
   if(h.attribute){const node=tr.doc.nodeAt(h.from);if(!node)throw new Error('搜尋位置已變更，請重新搜尋。');const text=String(node.attrs[h.attribute]??'');const offset=h.offset??0;const value=text.slice(0,offset)+replacement+text.slice(offset+h.match.length);if(node.type.name==='footnote'&&!value.trim())tr.delete(h.from,h.from+node.nodeSize);else tr.setNodeMarkup(h.from,undefined,{...node.attrs,[h.attribute]:value});}
   else tr.insertText(replacement,h.from,h.to);
  }
  return{...chapter,document:tr.doc.toJSON()};
 });
 const next={...book,chapters};for(const chapter of chapters)if(!preservesTargets(next,chapter.id,chapter.document))throw new Error('取代會移除仍被引用的錨點，內容未修改。');
 if(bytes(JSON.stringify(next))>80_000_000)throw new Error('取代後將超過 80 MB 專案上限，內容未修改。');
 return{book:next,count:hits.length};
}
