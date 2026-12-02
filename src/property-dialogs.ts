export function initializePropertyDialogs(){
  const book=document.querySelector<HTMLElement>('.inspector > details')!;
  const metadata=document.createElement('section');metadata.id='book-properties';metadata.setAttribute('aria-label','書籍資料');
  for(const id of ['title','author','translator','language','publisher','isbn']){
    const field=document.createElement('div');field.className='metadata-field';field.append(book.querySelector(`label[for="${id}"]`)!,document.getElementById(id)!);metadata.append(field);
  }
  document.querySelector('.project-bar')!.prepend(metadata);book.remove();
  for(const id of ['table-properties','image-properties']){
    const panel=document.getElementById(id)!;const title=panel.querySelector('summary')!.textContent!;
    panel.querySelector('summary')!.remove();
    const dialog=document.createElement('dialog');dialog.id=id;dialog.className='property-dialog';dialog.setAttribute('aria-labelledby',`${id}-title`);
    const heading=document.createElement('h2');heading.id=`${id}-title`;heading.textContent=title;dialog.append(heading);
    dialog.append(...panel.childNodes);
    const close=document.createElement('button');close.type='button';close.textContent='×';close.className='dialog-close';close.setAttribute('aria-label','關閉');close.addEventListener('click',()=>dialog.close());dialog.prepend(close);
    panel.remove();document.body.append(dialog);
  }
}
