import { Schema, type Node } from 'prosemirror-model';
import type { EditorState, Transaction } from 'prosemirror-state';

// 嵌入字型只用別名註冊，避免同名字型取代工具列與對話框的字型。
export function editorFamily(family:string){
  return family.split(',').map(value=>{
    const name=value.trim().replace(/^['"]|['"]$/g,'');
    return `"frontBook:${name}", ${value.trim()}`;
  }).join(', ');
}
const paragraphAttrs={indent:{default:null},font_size:{default:null},line_height:{default:null},spacing:{default:null},font_family:{default:null}};
function textStyle(attrs:Record<string,unknown>){
  const rules=[['indent','text-indent','em'],['font_size','font-size','px'],['line_height','line-height',''],['spacing','margin-block-end','em']].filter(([key])=>attrs[key]!==null&&attrs[key]!==undefined).map(([key,property,unit])=>`${property}:${attrs[key]}${unit}`);
  if(typeof attrs.font_family==='string')rules.push(`font-family:${editorFamily(attrs.font_family)}`);
  return rules.join(';');
}
export const schema = new Schema({
  nodes: {
    doc: { content: 'block+' },
    paragraph: {
      group: 'block', content: 'inline*',
      attrs:{id:{default:null},style:{default:'body'},...paragraphAttrs},
      parseDOM: [{ tag: 'p' }], toDOM: node => ['p', {id:node.attrs.id,class:node.attrs.style,style:textStyle(node.attrs)},0],
    },
    heading: {
      group: 'block', content: 'inline*', defining: true,
      attrs:{id:{default:null},level:{default:1},toc:{default:true},...paragraphAttrs},
      parseDOM: [1,2,3].map(level=>({tag:`h${level}`,attrs:{level}})), toDOM: node => [`h${node.attrs.level}`,{id:node.attrs.id,style:textStyle(node.attrs)},0],
    },
    blockquote:{group:'block',content:'block+',attrs:{id:{default:null}},parseDOM:[{tag:'blockquote'}],toDOM:node=>['blockquote',{id:node.attrs.id},0]},
    bullet_list:{group:'block',content:'list_item+',attrs:{id:{default:null}},parseDOM:[{tag:'ul'}],toDOM:node=>['ul',{id:node.attrs.id},0]},
    ordered_list:{group:'block',content:'list_item+',attrs:{id:{default:null}},parseDOM:[{tag:'ol'}],toDOM:node=>['ol',{id:node.attrs.id},0]},
    list_item:{content:'paragraph block*',attrs:{id:{default:null}},parseDOM:[{tag:'li'}],toDOM:node=>['li',{id:node.attrs.id},0]},
    table:{group:'block',content:'table_row+',isolating:true,attrs:{id:{default:null},border:{default:1},width:{default:100}},parseDOM:[{tag:'table'}],toDOM:node=>['table',{id:node.attrs.id,class:`b${node.attrs.border} w${node.attrs.width}`},['tbody',0]]},
    table_row:{content:'table_cell+',attrs:{id:{default:null}},parseDOM:[{tag:'tr'}],toDOM:node=>['tr',{id:node.attrs.id},0]},
    table_cell:{content:'paragraph+',isolating:true,attrs:{id:{default:null},header:{default:false}},parseDOM:[{tag:'td'},{tag:'th',attrs:{header:true}}],toDOM:node=>[node.attrs.header?'th':'td',{id:node.attrs.id,...(node.attrs.header?{scope:'col'}:{})},0]},
    anchor:{inline:true,group:'inline',atom:true,attrs:{id:{default:null}},toDOM:node=>['span',{id:node.attrs.id,'data-anchor':node.attrs.id,contenteditable:'false'}]},
    hard_break:{inline:true,group:'inline',selectable:false,parseDOM:[{tag:'br'}],toDOM:()=>['br']},
    image:{group:'block',atom:true,attrs:{id:{default:null},assetId:{default:''},alt:{default:''},caption:{default:''},width:{default:100}},toDOM:node=>['figure',{'data-asset':node.attrs.assetId,id:node.attrs.id},['span',node.attrs.alt||'圖片']]},
    footnote:{inline:true,group:'inline',atom:true,marks:'',attrs:{id:{default:null},text:{default:''}},toDOM:node=>['sup',{'data-note':node.attrs.id,title:node.attrs.text,contenteditable:'false'},'註']},
    tcy:{inline:true,group:'inline',content:'text*',atom:true,parseDOM:[{tag:'span.tcy'}],toDOM:()=>['span',{class:'tcy'},0]},
    text: { group: 'inline' },
    ruby: {
      inline: true, group: 'inline', content: 'text*', atom: true,
      attrs: { annotation: { default: '' } },
      parseDOM: [{ tag: 'ruby', getAttrs: dom => ({ annotation: dom.querySelector('rt')?.textContent ?? '' }), contentElement: 'rb' }],
      toDOM: node => ['ruby', ['rb', 0], ['rt', { contenteditable: 'false' }, node.attrs.annotation]],
    },
  },
  marks: {
    fontFamily:{attrs:{font_family:{}},toDOM:mark=>['span',{style:textStyle(mark.attrs)},0]},
    strong: { parseDOM: [{ tag: 'strong' }, { tag: 'b' }], toDOM: () => ['strong', 0] },
    em:{parseDOM:[{tag:'em'},{tag:'i'}],toDOM:()=>['em',0]},
    underline:{parseDOM:[{tag:'u'},{tag:'span.underline'}],toDOM:()=>['u',0]},
    link:{attrs:{href:{}},inclusive:false,parseDOM:[{tag:'a[href]',getAttrs:dom=>({href:dom.getAttribute('href')})}],toDOM:node=>['a',{href:node.attrs.href},0]},
  },
});

export function rubyTransaction(state: EditorState, annotation: string): Transaction {
  const { from, to, $from, $to } = state.selection;
  if (from === to || !$from.sameParent($to) || !$from.parent.isTextblock) {
    throw new Error('請選取同一段內的文字，再新增 Ruby。');
  }
  let onlyText = true;
  state.doc.nodesBetween(from, to, node => {
    if (node.isInline && !node.isText) onlyText = false;
  });
  if (!onlyText || !annotation.trim()) throw new Error('請選取純文字，並輸入註音。');
  return state.tr.replaceWith(from, to, schema.nodes.ruby.create(
    { annotation: annotation.trim() }, state.doc.slice(from, to).content,
  )).scrollIntoView();
}

export function sampleDocument(): Node {
  return schema.node('doc', null, [
    schema.node('heading', null, schema.text('島嶼的第一頁')),
    schema.node('paragraph', null, schema.text('午後的風穿過窗邊，書頁輕輕翻動。請在這裡試著輸入中文，選取文字後新增註音。')),
    schema.node('paragraph', null, [
      schema.text('我們用'),
      schema.node('ruby', { annotation: 'ㄨㄣˊ ㄗˋ' }, schema.text('文字')),
      schema.text('記下日常，也讓每一個字找到自己的位置。直排時，請試試方向鍵、跨欄選取，以及復原操作。'),
    ]),
    schema.node('paragraph', null, schema.text('混合文字測試：EPUB 3、2026 年、𠮷與😀。此處內容僅供原型操作，關閉視窗後不會保留。')),
  ]);
}
