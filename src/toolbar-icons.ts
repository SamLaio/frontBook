const icons:Record<string,string>={
  'apply-paragraph-indent':'M3 5h18 M9 10h12 M3 15h18 M3 20h18 M3 8l3 2-3 2',
  'reset-paragraph-indent':'M3 5h18 M9 10h12 M3 15h18 M3 20h18 M6 8l-3 2 3 2',
  'apply-book-indent':'M3 3h8v18H3z M13 3h8v18h-8 M5 7h4 M15 7h4 M5 11h4 M15 11h4',
  undo:'M9 5 3 11l6 6 M3 11h11a6 6 0 0 1 6 6',
  redo:'m15 5 6 6-6 6 M21 11H10a6 6 0 0 0-6 6',
  bullets:'M9 6h12 M9 12h12 M9 18h12 M3 6h1 M3 12h1 M3 18h1',
  numbering:'M10 6h11 M10 12h11 M10 18h11 M3 3h1v5 M2 11h3l-3 4h3 M2 18h3l-2 2h2v2H2',
  link:'m10 13 4-4 M8 15l-2 2a3 3 0 0 1-4-4l5-5a3 3 0 0 1 4 0 M16 9l2-2a3 3 0 0 0-4-4l-5 5a3 3 0 0 0 0 4',
  'insert-image':'M3 4h18v16H3z M3 17l6-6 5 5 3-3 4 4 M16 8h.1',
  'image-settings':'M3 4h14v14H3z M3 15l5-5 5 5 M19 14v8 M15 18h8 M12 7h.1',
  'insert-table':'M3 3h18v18H3z M3 9h18 M9 3v18 M15 3v18 M3 15h18',
  'table-settings':'M3 3h15v15H3z M3 8h15 M8 3v15 M15 19h8 M19 15v8',
  tcy:'M3 3h18v18H3z M7 8v8 M5 8h4 M12 8v8 M10 16h4 M17 8v8 M15 8h4',
  horizontal:'M3 6h18 M3 12h18 M3 18h18',
  vertical:'M6 3v18 M12 3v18 M18 3v18',
};
export function initializeToolbarIcons(){
  for(const id of ['undo','redo','bold','italic','underline','bullets','numbering','link','tcy','insert-image','image-settings','insert-table','table-settings','horizontal','vertical','apply-paragraph-indent','reset-paragraph-indent','apply-book-indent']){
    const button=document.getElementById(id)!;const label=button.textContent!.trim();button.title=label;button.setAttribute('aria-label',label);button.classList.add('icon-button');
    const svg=document.createElementNS('http://www.w3.org/2000/svg','svg');svg.setAttribute('viewBox','0 0 24 24');svg.setAttribute('aria-hidden','true');
    if(icons[id]){const path=document.createElementNS(svg.namespaceURI,'path');path.setAttribute('d',icons[id]);path.setAttribute('fill','none');path.setAttribute('stroke','currentColor');path.setAttribute('stroke-width','1.7');path.setAttribute('stroke-linecap','round');path.setAttribute('stroke-linejoin','round');svg.append(path);}
    else{const text=document.createElementNS(svg.namespaceURI,'text');text.setAttribute('x','12');text.setAttribute('y','18');text.setAttribute('text-anchor','middle');text.setAttribute('fill','currentColor');text.setAttribute('font-size','21');text.setAttribute('font-weight','bold');if(id==='italic')text.setAttribute('font-style','italic');if(id==='underline')text.setAttribute('text-decoration','underline');text.textContent=({bold:'B',italic:'I',underline:'U'} as Record<string,string>)[id]??id.slice(-2).toUpperCase();svg.append(text);}
    button.replaceChildren(svg);
  }
}
