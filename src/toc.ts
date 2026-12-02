import type { Chapter, DocNode } from './book-state';
export interface Heading { id:string; label:string; level:number; included:boolean }
const text = (node:DocNode):string => node.text ?? node.content?.map(text).join('') ?? '';
export function chapterHeadings(chapter:Chapter):Heading[] {
  const headings:Heading[]=[];
  const visit=(node:DocNode)=>{if(node.type==='heading')headings.push({id:String(node.attrs?.id),label:text(node),level:Number(node.attrs?.level??1),included:node.attrs?.toc!==false});node.content?.forEach(visit);};
  visit(chapter.document);return headings;
}
export function chapterToc(chapter:Chapter):Heading[] {
  return chapterHeadings(chapter).filter(heading=>heading.level>=1&&heading.level<=3);
}
export const chapterFilename = (index:number) => `chapter-${String(index+1).padStart(3,'0')}.xhtml`;
