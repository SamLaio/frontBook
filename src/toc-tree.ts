import type {Book,TocEntry} from './book-state';
import {chapterToc} from './toc';
export type TocAction='up'|'down'|'left'|'right'|'delete';
export function headingsToc(book:Book,all=false):TocEntry[]{
 const tree:TocEntry[]=[];const stack:{level:number;entry:TocEntry}[]=[];
 for(const chapter of book.chapters)for(const h of chapterToc(chapter)){
  if(!all&&(chapter.include_in_toc===false||!h.included))continue;
  const entry:TocEntry={label:h.label,chapter_id:chapter.id,anchor:h.id,children:[]};
  while(stack.length&&stack.at(-1)!.level>=h.level)stack.pop();
  (stack.at(-1)?.entry.children??tree).push(entry);stack.push({level:h.level,entry});
 }
 return tree;
}
export function tocList(tree:TocEntry[],parents:number[]):TocEntry[]{let list=tree;for(const i of parents)list=list[i].children;return list;}
export function moveToc(tree:TocEntry[],path:number[],action:TocAction):TocEntry[]{
 const next=structuredClone(tree);if(!path.length)return next;
 const parent=path.slice(0,-1),i=path.at(-1)!;const list=tocList(next,parent);if(!list[i])return next;
 if(action==='up'&&i>0)[list[i-1],list[i]]=[list[i],list[i-1]];
 if(action==='down'&&i+1<list.length)[list[i+1],list[i]]=[list[i],list[i+1]];
 if(action==='right'&&i>0)list[i-1].children.push(...list.splice(i,1));
 if(action==='left'&&parent.length){const p=parent.at(-1)!;tocList(next,parent.slice(0,-1)).splice(p+1,0,...list.splice(i,1));}
 if(action==='delete')list.splice(i,1,...list[i].children);
 return next;
}
