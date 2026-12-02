import { schema } from './editor-model';
import { newId } from './book-state';

export function createTable(rows:number,columns:number,header:boolean,border:number,width:number){
  if(!Number.isInteger(rows)||rows<1||rows>20||!Number.isInteger(columns)||columns<1||columns>10)throw new Error('表格限 1–20 列、1–10 欄。');
  if(![0,1,2,3].includes(border)||![60,80,100].includes(width))throw new Error('表格框線或寬度無效。');
  const content=Array.from({length:rows},(_,row)=>{
    const cells=Array.from({length:columns},()=>schema.nodes.table_cell.create(
      {id:newId(),header:header&&row===0},schema.nodes.paragraph.create({id:newId(),style:'body'})));
    return schema.nodes.table_row.create({id:newId()},cells);
  });
  return schema.nodes.table.create({id:newId(),border,width},content);
}
