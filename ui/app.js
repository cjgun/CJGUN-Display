'use strict';
const $=id=>document.getElementById(id);
const all=s=>Array.from(document.querySelectorAll(s));
const icons={
 screen:'M3 4H21V17H3ZM12 17V21M8 21H16',
 signal:'M2 12H7L10 3L14 21L17 12H22',
 usb:'M12 22V3M9 6L12 3L15 6M12 17L6 13V9M12 14L18 10V7M5 8H7V10H5ZM17 6H19V8H17Z',
 refresh:'M20 5V11H14M20 11A8 8 0 1 0 18 18',
 leaf:'M20 3C18 6 6 2 4 12C2 22 17 23 19 13Q21 8 20 3ZM3 22L14 11',
 flip:'M3 9A9 9 0 1 1 4 17M3 3V9H9',
 sun:'M16 12A4 4 0 1 1 8 12A4 4 0 1 1 16 12M12 1V4M12 20V23M1 12H4M20 12H23M4 4L6 6M18 18L20 20M4 20L6 18M18 6L20 4',
 import:'M12 16V3M7 8L12 3L17 8M3 14V21H21V14',
 play:'M6 4L19 12L6 20Z',stop:'M5 5H19V19H5Z',
 send:'M2 5H22V18H2ZM8 21H16M9 12L11 14L16 9',
 check:'M4 12L9 17L20 6'
};
const icon=k=>'<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="'+icons[k]+'"/></svg>';
all('[data-icon]').forEach(i=>i.innerHTML=icon(i.dataset.icon));
all('.check').forEach(i=>i.innerHTML=icon('check'));
all('.art').forEach((el,k)=>{
 let s='<svg viewBox="0 0 100 48" preserveAspectRatio="none" fill="none">';
 for(let j=0;j<20;j++){
   let d='M';
   for(let x=0;x<=100;x+=2){
    let u=j/20, y=18+j*1.6+(10*Math.sin(x/(11+2*k)+u*3+k)+5*Math.cos(x/6+k*2)+4*Math.sin(x/4+u*2))*(1-u);
    d+=x+' '+y.toFixed(1)+' ';
   }
   s+='<path stroke="currentColor" stroke-opacity="'+(1-j/23)+'" stroke-width=".85" d="'+d+'"/>';
 }
 el.innerHTML=s+'</svg>';
});
let view={}, busy=false, again=false, sending=false;
function post(cmd,options={}){window.ipc.postMessage(JSON.stringify({cmd,...options}))}
function list(id,rows){
 const out=$(id);
 if(!out.children.length){
   rows.forEach(([key])=>{let a=document.createElement('article');a.append(key,document.createElement('b'));out.append(a)});
 }
 rows.forEach(([,v],i)=>{out.children[i].lastChild.textContent=v});
}
const fmt=(n,u='',p=0)=>Number.isFinite(n)?n.toFixed(p).replace('.',',')+u:'-';
function update(s){
 if(!s.seq)return;
 const d=s.data,g=d.gpu||{},live=s.live;
 if(view.seq!==s.seq){
   $('screen').classList.toggle('vertical',s.w<s.h);
   $('frame').src='/frame?seq='+s.seq;
 }
 view=s;
 $('time').textContent=d.time||'';
 $('mode').textContent=live?'Вывод на панель':s.vendor?'Запущена TURZX':s.count===1?'Панель найдена':'Предпросмотр';
 $('led').classList.toggle('on',live||s.count===1&&!s.vendor);
 $('dim').textContent=s.w+' × '+s.h;
 $('angle').textContent=s.flip?'180°':'0°';
 $('rate').value=String(s.ms);
 if(document.activeElement!==$('brightness')){
  $('brightness').value=s.brightness;
  $('level').textContent=s.brightness+'%';
 }
 all('[data-id]').forEach(b=>b.classList.toggle('active',Number(b.dataset.id)===s.scene));
 $('custom').hidden=s.scene!==3;
 $('custom').textContent='Выбрана тема «'+s.name+'»';
 $('startLabel').textContent=live?'Остановить':'Запустить';
 $('start').firstElementChild.innerHTML=icon(live?'stop':'play');
 $('start').classList.toggle('stop',live);
 const unavailable=s.vendor||s.count!==1;
 $('once').disabled=live||unavailable||sending;
 $('start').disabled=!live&&(unavailable||sending);
 $('load').disabled=live;
 $('note').textContent=s.note||(live?'Кадры отправляются по USB. Для освобождения панели нажмите «Остановить».':
    s.vendor?'Закройте TURZX в трее и обновите подключение кнопкой справа вверху.':
    s.count===null?'Не удалось проверить USB. Обновите подключение.':s.count===0?'Панель не найдена. Предпросмотр работает без USB.':
    s.count>1?'Для теста оставьте подключённой одну панель.':'Панель готова. Для проверки отправьте один кадр.');
 $('note').classList.toggle('warn',!!s.note||s.vendor);
 $('summary').textContent=s.name+'   /   '+s.format+'   ·   '+Math.round(s.bytes/1024)+' КиБ';
 $('timing').textContent='Кадр '+fmt(s.us/1000,' мс',1)+'   ·   USB '+fmt(s.transfer,' мс')+'   ·   Отправлено '+s.sent;
 $('hardware').textContent=[d.processor,g.name].filter(Boolean).join('   /   ');
 list('values',[['Процессор',fmt(d.cpu,' %')],['Видеокарта',fmt(g.load,' %')],['Температура ГП',fmt(g.temp,' °C')],['Занято ОЗУ',fmt(d.memory?.[0],' ГБ',1)],['Занято VRAM',fmt(g.memory?.[0],' ГБ',1)],['Мощность ГП',fmt(g.watts,' Вт')],['Приём',fmt(d.down,' Мбит/с',1)],['Передача',fmt(d.up,' Мбит/с',1)],['Вентилятор ГП',fmt(g.fan,' %')]]);
 list('details',[['USB VID / PID','1CBE / 0088'],['Найдено панелей',s.count??'-'],['Подтверждено кадров',s.sent],['Подготовка кадра',fmt(s.us/1000,' мс',1)],['Последний обмен',fmt(s.transfer,' мс')],['Размер кадра',fmt(s.bytes/1024,' КиБ')]]);
}
window.refresh=async()=>{
 if(busy){again=true;return}
 busy=true;
 try{const r=await fetch('/state',{cache:'no-store'});update(await r.json())}
 catch(e){$('note').textContent='Нет связи с приложением.'}
 finally{busy=false;if(again){again=false;window.refresh()}}
};
all('[data-tab]').forEach(el=>el.onclick=()=>{
 all('[data-tab]').forEach(b=>{b.classList.toggle('selected',el===b);$(b.dataset.tab).hidden=el!==b});
});
all('[data-id]').forEach(el=>el.onclick=()=>post('scene',{id:Number(el.dataset.id)}));
$('rate').onchange=e=>post('rate',{ms:+e.target.value});
$('brightness').oninput=e=>$('level').textContent=e.target.value+'%';
$('brightness').onchange=e=>post('brightness',{value:+e.target.value});
$('scan').onclick=()=>post('scan');
$('flip').onclick=()=>post('flip');
$('eco').onclick=()=>post('minimize');
$('load').onclick=()=>$('file').click();
$('file').onchange=()=>{
 const file=$('file').files[0];$('file').value='';
 if(!file)return;
 if(file.size>6291456||!file.name.toLowerCase().endsWith('.cjtheme')){
  $('note').textContent='Выберите .cjtheme размером до 6 МиБ.';return
 }
 const r=new FileReader();
 r.onload=()=>post('import',{file:r.result.split(',')[1]});
 r.onerror=()=>$('note').textContent='Не удалось прочитать файл.';
 r.readAsDataURL(file);
};
function ask(cmd){
 const modal=$('confirm');modal.returnValue='';
 $('question').textContent=cmd==='once'?'Отправить один кадр?':'Включить вывод по USB?';
 $('explain').textContent='Тема «'+view.name+'», яркость '+view.brightness+'%, поворот '+$('angle').textContent+'. Изображение на панели изменится. '+(cmd==='once'?'После ответа USB освободится.':'Для завершения нажмите «Остановить».');
 modal.onclose=()=>{if(modal.returnValue==='send'){
   sending=true;$('start').disabled=true;$('once').disabled=true;post(cmd);
   setTimeout(()=>{sending=false;window.refresh()},1000);
 }};
 modal.showModal();
}
$('once').onclick=()=>ask('once');
$('start').onclick=()=>view.live?post('stop'):ask('start');
window.refresh();
