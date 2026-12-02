import {Selection,type EditorState} from 'prosemirror-state';
export function paragraphIndentTransaction(state:EditorState,indent:number|null){
  if(indent!==null&&(!Number.isFinite(indent)||indent<0||indent>4))throw new Error('首行縮排限 0–4 字。');
  const {from,to,empty,$from}=state.selection;let tr=state.tr;let count=0;
  const apply=(node:typeof state.doc,pos:number)=>{if(['paragraph','heading'].includes(node.type.name)){tr=tr.setNodeMarkup(pos,undefined,{...node.attrs,indent});count++;}};
  if(empty){if(['paragraph','heading'].includes($from.parent.type.name))apply($from.parent,$from.before());}
  else state.doc.nodesBetween(from,to,(node,pos)=>{if(pos+1<to)apply(node,pos);});
  if(!count)throw new Error('請將游標放在段落或標題，或選取要設定的段落。');
  return tr.setSelection(Selection.fromJSON(tr.doc,state.selection.toJSON())).scrollIntoView();
}
