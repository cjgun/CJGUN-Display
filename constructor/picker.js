'use strict';
// Gallery thumbnails use the same layer renderer as the live canvas, without changing its project.
async function previewCard(p,id,file=null){
 const images={};
 for(const [key,pg] of Object.entries(p.pages)){
  const [W,H]=dimensions[key],canvas=document.createElement('canvas');
  canvas.width=W/2;canvas.height=H/2;
  const g=canvas.getContext('2d',{alpha:false}),picture=await createImageBitmap(pg.png);
  g.scale(.5,.5);g.globalAlpha=pg.layout.design.background/100;g.drawImage(picture,0,0);picture.close();
  g.globalAlpha=1;
  try{
   activateFont(p.assets?.[0]);
   drawLayers(g,pg.layout.design.layers,p.assets,0,readings(1,pg.layout.seconds))
  }finally{activateFont(project.assets?.[0])}
  images[key]=canvas.toDataURL('image/jpeg',.91)
 }
 return {id,name:p.name,images,video:!!Object.keys(p.videos).length,file:file?.name,first:p.first,source:file}
}
async function themeExamples(){
 const base=await example(),alt=await spectrum(),set=[];
 for(const [id,p] of [['vector',base],['spectrum',alt]]){
  set.push({...await previewCard(p,id),template:p})
 }
 const embedded=JSON.parse($('libraryData').textContent);
 const read=k=>loadProject(new Blob([Uint8Array.from(atob(embedded[k]),c=>c.charCodeAt(0))]));
 for(const id of ['pulsar','north','magma','telemetry']){
  if(!embedded[id])continue;
  const p=await read(id),other=await read(id+(p.first==='portrait'?'-landscape':'-portrait'));
  Object.assign(p.pages,other.pages);
  set.push({...await previewCard(p,id),template:p})
 }
 return set
}
const themeFiles=document.createElement('input');
themeFiles.type='file';themeFiles.accept='.cjtheme';themeFiles.multiple=true;themeFiles.hidden=true;themeFiles.id='themeFiles';
let recentThemes=[],examplePromise,showTicket=0,sequenceId=0;
const picker=new ThemeGallery({
 action:'Открыть в редакторе',
 hint:'Предпросмотр. Текущий проект изменится только после открытия. Отмена правки через Ctrl+Z.',
 pick:()=>themeFiles.click(),
 async apply(card,s){
  const ticket=showTicket;
  const p=card.source?await loadProject(card.source):clone(card.template);
  if(!picker.dialog.open||ticket!==showTicket)return;
  ensure(p.pages[s],'Макет изменился. Откройте файл заново.');
  if(card.template)p.assets={...card.template.assets};
  p.first=s;
  change(()=>replace(p,s),true);
  message('Открыта тема «'+p.name+'» · Для сохранения нажмите «Экспорт»')
 },
 close(){showTicket++;if(playing&&!video.hidden)video.play().catch(()=>{})}
});
async function openThemes(files=[],selectId){
 if(!project||busy||drag)return;
 const ticket=++showTicket;
 if(!picker.dialog.open){
  picker.open(side);
  if(!video.hidden)video.pause()
 }
 picker.setBusy(true,files.length?'Читаю файлы…':'Готовлю миниатюры…');
 const added=[],failed=[];
 try{
  const catalog=await (examplePromise??=themeExamples());
  for(const file of files.slice(0,12)){
   if(!picker.dialog.open||ticket!==showTicket)return;
   try{
    const p=await loadProject(file);
    added.push(await previewCard(p,'user'+(++sequenceId),file))
   }catch{failed.push(file.name)}
  }
  if(!picker.dialog.open||ticket!==showTicket)return;
  const same=(a,b)=>a.file===b.file&&a.source.lastModified===b.source.lastModified&&a.source.size===b.source.size;
  recentThemes=[...added,...recentThemes.filter(c=>!added.some(a=>same(a,c)))].slice(0,12);
  const all=[...recentThemes,...catalog];
  picker.show(all,added[0]?.id||selectId||all.find(c=>c.name===project.name)?.id,files.length?added[0]?.first:side);
  if(failed.length)picker.message('Не удалось открыть: '+failed.join(', ').slice(0,135),true);
  else if(files.length>12)picker.message('За один раз можно открыть 12 файлов. Показаны первые 12.');
  else if(added.length)picker.message('Файлы доступны до закрытия страницы. Выберите тему для редактирования.')
 }catch(err){
  examplePromise=null;picker.setBusy(false);picker.message(err.message,true)
 }
}
themeFiles.onchange=()=>{
 const files=[...themeFiles.files];themeFiles.value='';
 if(files.length)openThemes(files)
};
$('browse').onclick=()=>openThemes();
$('open').onclick=()=>themeFiles.click();
$('template').onclick=()=>openThemes([],'vector');
$('spectrum').onclick=()=>openThemes([],'spectrum');
picker.dialog.ondragover=e=>e.preventDefault();
picker.dialog.ondrop=e=>{e.preventDefault();if(e.dataTransfer.files.length)openThemes([...e.dataTransfer.files])};
document.body.append(themeFiles);
