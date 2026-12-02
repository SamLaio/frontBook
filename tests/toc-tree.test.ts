import {test} from 'node:test';import assert from 'node:assert/strict';import {moveToc,headingsToc} from '../src/toc-tree';import {newBook,type TocEntry} from '../src/book-state';
const node=(label:string,children:TocEntry[]=[]):TocEntry=>({label,chapter_id:'c',anchor:null,children});
test('目錄上下排序、左右層級與刪除保留子項，來源不變',()=>{
 const tree=[node('甲'),node('乙',[node('子')]),node('丙')];
 assert.equal(moveToc(tree,[1],'up')[0].label,'乙');assert.equal(moveToc(tree,[1],'down')[2].label,'乙');
 const nested=moveToc(tree,[1],'right');assert.equal(nested[0].children[0].label,'乙');assert.equal(nested[0].children[0].children[0].label,'子');
 assert.deepEqual(moveToc(nested,[0,0],'left'),tree);assert.deepEqual(moveToc(tree,[1],'delete').map(n=>n.label),['甲','子','丙']);assert.equal(tree[1].children.length,1);
 assert.deepEqual(moveToc(tree,[0],'left'),tree);assert.deepEqual(moveToc(tree,[0],'right'),tree);
});
test('自動產生保留標題錨點與層級，可重新納入排除標題',()=>{const book=newBook();book.chapters[0].document.content!.push({type:'heading',attrs:{id:'sub',level:2,toc:false},content:[{type:'text',text:'小節'}]});assert.equal(headingsToc(book)[0].children.length,0);assert.equal(headingsToc(book,true)[0].children[0].anchor,'sub');});
