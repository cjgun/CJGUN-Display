'use strict';
// The same picker is used by the desktop webview and the standalone constructor.
window.ThemeGallery=class {
 constructor(options){
  this.options=options;
  const dialog=this.dialog=document.createElement('dialog');
  dialog.id='themeGallery';
  dialog.setAttribute('aria-labelledby','galleryTitle');
  dialog.innerHTML=`
   <div class="tgHeader">
    <strong id="galleryTitle">Галерея тем</strong>
    <button id="pickTheme"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8"><path d="M3 19V5H10L13 8H21V19ZM3 12H21"/></svg>Открыть файл .cjtheme</button>
    <button id="closeThemes" aria-label="Закрыть галерею">×</button>
   </div>
   <div class="tgBody">
    <div class="tgList">
     <input id="findTheme" type="search" placeholder="Поиск по названию или файлу" aria-label="Поиск темы">
     <div id="themeCards"></div>
    </div>
    <div class="tgRight">
     <div class="tgTop">
      <div><strong id="chosenTheme">Выберите тему</strong><small id="themeOrigin"></small></div>
      <div class="tgSides"><button id="tgPortrait">Вертикаль</button><button id="tgLandscape">Горизонталь</button></div>
     </div>
     <button id="zoomTheme" aria-label="Увеличить макет"><img id="themeShot" alt="Предпросмотр темы" hidden></button>
     <div id="themeCaption"></div>
    </div>
   </div>
   <div class="tgActions">
    <span id="themeMessage" role="status"></span>
    <button id="cancelTheme">Отмена</button><button id="applyTheme"></button>
   </div>`;
  document.body.append(dialog);
  const el=this.el=id=>dialog.querySelector('#'+id);
  this.cards=[];this.side='portrait';
  el('applyTheme').textContent=options.action;
  el('closeThemes').onclick=el('cancelTheme').onclick=()=>dialog.close();
  el('pickTheme').onclick=()=>options.pick();
  el('findTheme').oninput=()=>{
   this.drawList();
   const list=el('themeCards');
   if(!list.children.length){
    this.card=null;this.loaded=false;el('themeShot').hidden=true;
    el('chosenTheme').textContent='Нет совпадений';
    el('themeOrigin').textContent=el('themeCaption').textContent='';
    this.buttons();return
   }
   if(!list.querySelector('[aria-pressed=true]'))list.firstElementChild.click()
  };
  el('tgPortrait').onclick=()=>this.select(this.card,'portrait');
  el('tgLandscape').onclick=()=>this.select(this.card,'landscape');
  el('zoomTheme').onclick=()=>el('zoomTheme').classList.toggle('tgZoom');
  el('themeShot').onload=()=>{this.loaded=true;this.buttons()};
  el('themeShot').onerror=()=>{if(!dialog.open)return;this.loaded=false;this.buttons();this.message('Не удалось показать макет',true)};
  el('applyTheme').onclick=async()=>{
   if(!this.card||this.locked||!this.loaded)return;
   this.setBusy(true,'Открываю тему…');
   try{
    await options.apply(this.card,this.side);dialog.close()
   }catch(e){this.message(e.message,true)}
   finally{this.setBusy(false)}
  };
  dialog.onclose=()=>{
   this.card=null;this.cards=[];this.loaded=false;
   el('themeCards').replaceChildren();el('themeShot').removeAttribute('src');el('themeShot').hidden=true;
   options.close?.()
  }
 }
 message(text,error=false){
  const n=this.el('themeMessage');n.textContent=text;n.classList.toggle('tgError',error)
 }
 buttons(){
  this.el('applyTheme').disabled=this.locked||!this.card||!this.loaded||!!this.options.blocked?.();
  this.el('pickTheme').disabled=!!this.locked||!!this.options.blocked?.();
  this.dialog.querySelector('.tgBody').inert=!!this.locked
 }
 setBusy(value,text){
  this.locked=value;if(text)this.message(text);this.buttons()
 }
 open(side){
  if(this.dialog.open)return;
  this.side=side;this.el('findTheme').value='';
  this.el('chosenTheme').textContent='Выберите тему';
  for(const id of ['themeOrigin','themeCaption'])this.el(id).textContent='';
  this.setBusy(true,'Готовлю миниатюры…');
  this.dialog.showModal()
 }
 show(cards,id,preferred=this.side){
  if(!this.dialog.open)return;
  this.cards=cards;this.el('findTheme').value='';this.setBusy(false);
  this.drawList();this.select(cards.find(c=>c.id===id)||cards[0],preferred);
  this.el('themeCards').querySelector('[aria-pressed=true]')?.scrollIntoView({block:'nearest'})
 }
 drawList(){
  const el=this.el,term=el('findTheme').value.toLowerCase().trim(),box=el('themeCards');
  box.replaceChildren();
  for(const c of this.cards){
   if(![c.name,c.file].join(' ').toLowerCase().includes(term))continue;
   const b=document.createElement('button');b.className='tgCard';b.dataset.themeKey=String(c.id);
   b.setAttribute('aria-pressed',String(c===this.card));
   const img=new Image();img.src=c.images.landscape||c.images.portrait;img.alt='';img.loading='lazy';
   const thumb=document.createElement('span');thumb.className='tgThumb';thumb.append(img);
   if(!c.images.landscape)thumb.classList.add('tgTall');
   const label=document.createElement('span');label.className='tgName';label.textContent=c.name;
   const desc=document.createElement('small');
   desc.textContent=(c.video?'Видео · ':'')+(c.images.portrait&&c.images.landscape?'Обе ориентации':c.images.portrait?'Вертикаль':'Горизонталь');
   b.title=c.file||c.name;label.append(desc);b.append(thumb,label);
   b.onclick=()=>this.select(c);box.append(b)
  }
  if(!box.children.length)box.textContent='Такой темы в списке нет.'
 }
 select(card,preferred=this.side){
  if(!card)return;
  const el=this.el;
  this.card=card;
  this.side=card.images[preferred]?preferred:card.first;
  for(const b of el('themeCards').children)b.setAttribute('aria-pressed',String(b.dataset.themeKey===String(card.id)));
  for(const [key,id] of [['portrait','tgPortrait'],['landscape','tgLandscape']]){
   const btn=el(id);btn.disabled=!card.images[key];btn.setAttribute('aria-pressed',String(this.side===key));
   btn.title=btn.disabled?'В теме нет этого макета':''
  }
  el('chosenTheme').textContent=card.name;el('themeOrigin').textContent=card.file||'Встроенная тема';
  const img=el('themeShot'),wide=this.side==='landscape';
  el('zoomTheme').scrollTo(0,0);el('zoomTheme').classList.remove('tgZoom');el('zoomTheme').classList.toggle('tgWide',wide);
  const src=card.images[this.side];
  img.hidden=false;
  if(img.getAttribute('src')!==src){this.loaded=false;img.src=src}
  else this.loaded=img.complete&&img.naturalWidth>0
  el('themeCaption').textContent=(wide?'1920 × 480':'480 × 1920')+(card.video?'  ·  Видео в файле, показан статичный макет':'  ·  Демо-данные')+'  ·  Нажмите для увеличения';
  this.message(this.options.blocked?.()||this.options.hint);this.buttons()
 }
}
