import {test} from 'node:test';
import assert from 'node:assert/strict';
import {EditorState,TextSelection} from 'prosemirror-state';
import {schema} from '../src/editor-model.ts';
import {paragraphIndentTransaction} from '../src/paragraph-indent.ts';
const doc=()=>schema.node('doc',null,[schema.node('heading',null,schema.text('title')),...['one','two','three'].map(text=>schema.node('paragraph',null,schema.text(text)))]);
function selected(from:number,to=from){const state=EditorState.create({doc:doc()});return state.apply(state.tr.setSelection(TextSelection.create(state.doc,from,to)));}
test('游標只修改目前段落，0 為明確取消縮排，null 改用全書',()=>{
 let state=selected(8);state=state.apply(paragraphIndentTransaction(state,2));assert.equal(state.doc.child(1).attrs.indent,2);assert.equal(state.doc.child(2).attrs.indent,null);
 state=state.apply(paragraphIndentTransaction(state,0));assert.equal(state.doc.child(1).attrs.indent,0);
 state=state.apply(paragraphIndentTransaction(state,null));assert.equal(state.doc.child(1).attrs.indent,null);
});
test('跨段選取排除終點恰在下一段開頭的段落，涵蓋標題並保留選取範圍',()=>{
 const state=selected(2,18);const tr=paragraphIndentTransaction(state,1.5);assert.equal(tr.doc.child(0).attrs.indent,1.5);assert.equal(tr.doc.child(1).attrs.indent,1.5);assert.equal(tr.doc.child(2).attrs.indent,1.5);assert.equal(tr.doc.child(3).attrs.indent,null);assert.equal(tr.selection.from,2);assert.equal(tr.selection.to,18);
});
test('拒絕非法縮排，支援僅選標題',()=>{for(const n of [-1,5,NaN,Infinity])assert.throws(()=>paragraphIndentTransaction(selected(8),n));assert.equal(paragraphIndentTransaction(selected(2),2).doc.firstChild!.attrs.indent,2);});
