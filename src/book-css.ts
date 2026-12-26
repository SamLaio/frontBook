import type { Book } from './book-state';
import { editorFamily } from './editor-model';

// 預覽與編輯器只讀取專案內的資源，匯出保留 EPUB 相對路徑。
export function previewCss(css:string,book:Book){
  return css.replace(/url\(\s*(['"]?)\.\.\/(fonts|images)\/([^'"\s)]+)\1\s*\)/gi,(_,quote,folder,file)=>{
    const resource=folder==='fonts'
      ?book.fonts?.find((font,i)=>file===`font-${i}.${font.mime.slice(5)}`)
      :book.assets.find(asset=>file===`${asset.id}.${asset.mime==='image/png'?'png':'jpg'}`);
    return resource?`url("data:${resource.mime};base64,${resource.data}")`:'none';
  });
}

// 交由瀏覽器拆解規則，再把書籍的根元素對應到編輯區，避免規則影響工具列。
function editorRules(rules:CSSRuleList,book:Book):string{
  const result:string[]=[];
  for(const rule of rules){
    if(rule instanceof CSSStyleRule){
      const selector=rule.selectorText.replace(/(^|,\s*)(?:html\s+)?(?:body|html|:root)(?![\w-])/gi,'$1&');
      const family=rule.style.fontFamily;
      if(book.fonts?.length && family && !family.includes('(')){
        rule.style.setProperty('font-family',editorFamily(family),rule.style.getPropertyPriority('font-family'));
      }
      result.push(`${selector}{${rule.style.cssText}}`);
    }else if(rule instanceof CSSMediaRule || rule instanceof CSSSupportsRule){
      const at=rule instanceof CSSMediaRule?'media':'supports';
      result.push(`@${at} ${rule.conditionText}{${editorRules(rule.cssRules,book)}}`);
    }
  }
  return result.join('\n');
}

const sheet=new CSSStyleSheet();
let fontFiles:Book['fonts'],fontRules:string|undefined;
let faces:FontFace[]=[];
function applyFonts(book:Book,source?:CSSStyleSheet){
  const rules=source && Array.from(source.cssRules).filter((r):r is CSSFontFaceRule=>r instanceof CSSFontFaceRule);
  const key=rules?.map(r=>r.cssText).join('\n');
  if(fontFiles===book.fonts && key===fontRules)return;
  // 只有字型檔或 @font-face 改變才重新載入，避免每次鍵入都解碼整本書的字型。
  const next=rules?rules.map(({style})=>new FontFace(
    `frontBook:${style.fontFamily.replace(/^['"]|['"]$/g,'')}`,
    previewCss(style.getPropertyValue('src'),book),
    {weight:style.fontWeight||'normal',style:style.fontStyle||'normal'}
  )):(book.fonts??[]).map(f=>new FontFace(`frontBook:${f.family}`,`url(data:${f.mime};base64,${f.data})`,{weight:f.weight,style:f.style}));
  for(const face of faces)document.fonts.delete(face);
  for(const face of next)document.fonts.add(face);
  faces=next;
  fontFiles=book.fonts;
  fontRules=key;
}
export function applyBookCss(root:HTMLElement,book:Book){
  const canvas=root.closest<HTMLElement>('.canvas-wrap')!;
  if(book.custom_css==null){
    applyFonts(book);
    document.adoptedStyleSheets=document.adoptedStyleSheets.filter(s=>s!==sheet);
    canvas.style.removeProperty('contain');
    return;
  }
  const source=new CSSStyleSheet();
  source.replaceSync(book.custom_css);
  applyFonts(book,source);
  const styles=previewCss(editorRules(source.cssRules,book),book);
  sheet.replaceSync(`@scope (#editor) { :scope#editor > .ProseMirror { ${styles} } }`);
  if(!document.adoptedStyleSheets.includes(sheet))document.adoptedStyleSheets.push(sheet);
  canvas.style.contain='paint';
  root.style.removeProperty('font-size');
  root.style.removeProperty('line-height');
  root.style.removeProperty('font-family');
  root.parentElement!.classList.toggle('vertical',getComputedStyle(root).writingMode.startsWith('vertical'));
}
