import type { Book } from './book-state';

export function defaultChapterTitle(number: number): string {
  const digits = '零一二三四五六七八九';
  const units = ['', '十', '百', '千'];
  let text = '', zero = false;
  for (let place = 3; place >= 0; place--) {
    const digit = Math.floor(number / 10 ** place) % 10;
    if (digit) {
      if (zero) text += '零';
      text += digits[digit] + units[place]; zero = false;
    } else if (text) zero = true;
  }
  return `第${text.replace(/^一十/, '十')}章`;
}

export function unifyChapterNames(book: Book): Book {
  let changed = false;
  const chapters = book.chapters.map(chapter => {
    const match = chapter.title.match(/^第\s*(\d+)\s*章$/);
    if (!match || Number(match[1]) < 1 || Number(match[1]) > 1000) return chapter;
    const title = defaultChapterTitle(Number(match[1])); changed = true;
    const content = chapter.document.content?.map((node, index) => index === 0 && node.type === 'heading'
      && node.content?.length === 1 && node.content[0].type === 'text' && node.content[0].text === chapter.title
      ? { ...node, content: [{ ...node.content[0], text: title }] } : node);
    return { ...chapter, title, document: { ...chapter.document, content } };
  });
  return changed ? { ...book, chapters } : book;
}

export function renameChapter(book:Book,id:string,title:string):Book {
  return {...book,chapters:book.chapters.map(chapter=>{
    if(chapter.id!==id)return chapter;
    const content=chapter.document.content?.map((node,index)=>index===0&&node.type==='heading'&&node.content?.length===1&&node.content[0].type==='text'&&node.content[0].text===chapter.title
      ? {...node,content:[{...node.content[0],text:title}]}:node);
    return {...chapter,title,document:{...chapter.document,content}};
  })};
}
