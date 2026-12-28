'use strict';
// Entire function runs in a short-lived dedicated worker, including the neural pass.
function backgroundWorker(weights){
 const [a,b,c,d,e,f]=weights.map(v=>Float32Array.from(v));
 const first=new Float32Array(24);
 let cached;
 function fields(seed,scale,n){
  const key=[seed,scale,n].join('/');
  if(cached?.key===key)return cached;
  const stride=4*n+1,size=stride*(n+1),height=new Float32Array(size),light=new Float32Array(size);
  let state=seed+1;
  function random(){state=(Math.imul(state,1664525)+1013904223)>>>0;return state/4294967296}
  const angle=random()*6.28,z=random()*2-1,along=random()>.5?1:-1,across=random()>.5?1:-1;
  const shift=random()*.48-.24,offset=random()*.25-.125;
  for(let j=0;j<=n;j++){
   const v=(j/n-.5)*scale*across+offset;
   for(let i=0;i<stride;i++){
    const u=(i/n-2)*scale*along+shift;
    for(let k=0;k<24;k++)first[k]=Math.sin(a[k]*u+a[24+k]*v+a[48+k]*z+b[k]);
    let h=f[0],l=f[1];
    for(let k=0;k<24;k++){
     let s=d[k];
     for(let q=0;q<24;q++)s+=first[q]*c[q*24+k];
     const t=Math.sin(s);h+=t*e[2*k];l+=t*e[2*k+1]
    }
    const p=j*stride+i;height[p]=h;light[p]=l
   }
  }
  cached={key,stride,height,light,angle};return cached
 }
 const sat=x=>Math.min(1,Math.max(0,x)),fract=x=>x-Math.floor(x);
 function mix(grid,i,a,b,s){
  return (grid[i]*(1-a)+grid[i+1]*a)*(1-b)+(grid[i+s]*(1-a)+grid[i+s+1]*a)*b
 }
 function render({style,seed,colors,scale,power,shade,width,height}){
  const side=Math.min(width,height),wide=width>height,n=Math.min(112,Math.ceil(side*.5));
  const field=fields(seed,scale/100,n),s=field.stride,phase=field.angle;
  const [base,one,two]=colors,buf=new Uint8ClampedArray(width*height*4);
  const line=(t,sharp)=>1/(1+sharp*t*t);
  for(let y=0;y<height;y++)for(let x=0;x<width;x++){
   const u=((wide?x:y)+.5)/side,v=((wide?y:x)+.5)/side;
   const xx=u*n,yy=v*n,i=(yy|0)*s+(xx|0),tx=fract(xx),ty=fract(yy);
   const h=mix(field.height,i,tx,ty,s),l=mix(field.light,i,tx,ty,s);
   const edge=Math.abs(2*v-1),m=h*.58+l*.23;
   let a=.12,b=sat(.5+l*.5),white=0;
   let noise=(Math.imul(x+seed,374761393)+Math.imul(y,668265263))|0;
   noise=Math.imul(noise^(noise>>>13),1274126177);
   const r=((noise^(noise>>>16))>>>0)/4294967296;
   if(style==='silk'){
    const t=.95*h+.36*l+.32*Math.sin(3*u+phase);
    const ridge=fract(t*.88+.38);
    const fold=Math.pow(1-ridge,3.8);
    const thread=.5+.5*Math.cos(t*97+l*8);
    a=.07+.14*line(l,3)+fold*(.60+.25*thread)+.30*line(1-ridge,420);
    b=sat(.5+.43*Math.sin(u*2.7+l*2.1+phase)+.17*ridge);
    white=.32*line(ridge,4800)
   }else if(style==='contour'){
    const t=m*8+u*.36,major=Math.abs(fract(t/4+.5)-.5);
    const minor=Math.abs(fract(t+.5)-.5);
    a=.026+.09*sat(.5+h*.35)+.56*line(minor,520)+.40*line(major,2400);
    b=sat(.5+.4*Math.sin(u*1.6+v*3+phase));white=.1*line(major,3700)
   }else if(style==='nebula'){
    let mist=0,amp=.38,k=9;
    for(let j=0;j<5;j++){
     mist+=amp*Math.sin(k*(u+.23*h)+phase)*Math.cos(k*(v+.15*l)-phase);
     k*=1.83;amp*=.55
    }
    const density=sat(.6-.52*Math.abs(h+.48*l+mist*.6)+.32*mist+.24*l);
    a=.018+density*density*(.82+.13*r);b=sat(.5+.56*l+.36*mist);
    if(r>.997)white=.16+.72*(r-.997)/.003
   }else if(style==='ribbon'){
    const band=v-.5+.20*Math.sin(4*u+phase)+.13*l;
    const t=band*(13+5*Math.sin(3*u))+.9*h;
    const mask=Math.exp(-band*band*30);
    a=.042+mask*(.21+.84*line(fract(t)-.5,35))+.11*line(h,5);
    b=sat(.5+band*2+.28*l);white=mask*.20*line(fract(t)-.5,90)
   }else if(style==='prism'){
    const facet=(u+.27*v)*4+.46*l,cut=3*(v-u*.41)+.37*h;
    const q=fract(facet),t=fract(cut),inside=q+t<1;
    const depth=fract(Math.floor(cut)*.23+Math.floor(facet)*.37+seed*.127);
    a=.055+.52*depth*(inside?.25+.7*t:.3+.68*q)+.48*line(q+t-1,3000)*depth;
    b=sat(.34+.36*h+.25*depth+.18*q)
   }else{
    const t=u*20+.7*l,g=(v+.12*h)*20;
    const dx=fract(t)-.5,dy=fract(g)-.5;
    const pulse=.5+.5*Math.sin(7*m+u*3);
    const dot=sat((.14+pulse*.13-Math.hypot(dx,dy))*14);
    a=.017+.08*pulse+dot*(.22+.83*pulse);b=sat(.5+.45*l)
   }
   const gain=(power/100)*(1-shade/100*(1-edge*edge));
   const pos=(y*width+x)*4;
   for(let k=0;k<3;k++){
    const hue=one[k]*(1-b)+two[k]*b;
    buf[pos+k]=base[k]+(a*hue+white*228)*gain+(r-.5)*1.6
   }
   buf[pos+3]=255
  }
  return buf
 }
 self.onmessage=({data})=>{
  try{
   const begin=performance.now(),pixels=render(data);
   self.postMessage({id:data.id,width:data.width,height:data.height,pixels,ms:performance.now()-begin},[pixels.buffer])
  }catch(error){self.postMessage({id:data.id,error:String(error)})}
 }
}

(function setupGenerator(){
 const dialog=$('generator'),wall=$('wall'),ctx=wall.getContext('2d',{alpha:false});
 const output=document.createElement('canvas'),out=output.getContext('2d',{alpha:false});
 const names={silk:'Шёлк',nebula:'Туманность',ribbon:'Ленты',contour:'Рельеф',prism:'Грани',dots:'Матрица'};
 const schemes=[
  ['Волна','#040911','#00e6ff','#7055ff'],['Полюс','#020f13','#61ffc0','#0881ff'],
  ['Искра','#100708','#ff492d','#ffbf56'],['Пион','#100615','#fc55ae','#7974ff'],
  ['Олива','#070c09','#b2f157','#219e89'],['Сталь','#070b12','#bbe0ff','#526584']
 ];
 const inks=[$('baseInk'),$('inkA'),$('inkB')];
 let style='silk',worker,serial=0,rendering=false,queued=false,timer,ready=false,applying=false,cover=[],moving=false,config;
 function state(){
  const [width,height]=dims();
  return {style,seed:clamp(round(+$('seed').value),0,999999),colors:inks.map(el=>rgb(el.value)),
    scale:+$('fieldScale').value,power:+$('power').value,shade:+$('shade').value,width,height}
 }
 function buttons(){
  $('saveWall').disabled=applying||!ready;
  $('useWall').disabled=applying||!ready||(moving&&!$('staticMode').checked);
  $('leaveGen').disabled=applying
 }
 function notify(text,error=false){
  $('job').textContent=text;$('job').classList.toggle('bad',error)
 }
 function preview(){
  if(!ready)return;
  ctx.fillStyle='#000';ctx.fillRect(0,0,wall.width,wall.height);
  ctx.globalAlpha=$('withHUD').checked?design().background/100:1;
  ctx.drawImage(output,0,0);ctx.globalAlpha=1;
  if($('withHUD').checked){
   if($('hideBase').checked)paint(cover);
   ctx.drawImage(canvas,0,0);
   if($('hideBase').checked)paint()
  }
 }
 function render(){
  if(!dialog.open||!worker||rendering||!queued)return;
  queued=false;rendering=true;config=state();
  worker.postMessage({...config,id:++serial})
 }
 function request(delay=0){
  if(!dialog.open)return;
  ready=false;queued=true;buttons();notify('Расчёт на CPU…');
  clearTimeout(timer);
  if(delay)timer=setTimeout(render,delay);else render()
 }
 function fail(error){
  if(!dialog.open)return;
  clearTimeout(timer);worker?.terminate();worker=null;ready=rendering=queued=false;
  notify(error||'Ошибка генератора. Откройте его заново.',true);buttons()
 }
 function receive({data}){
  if(!dialog.open)return;
  if(data.error)return fail(data.error);
  const target=typeof data.id==='string'?$('tile-'+data.id):output;
  if(target===output){
   rendering=false;
   if(queued){clearTimeout(timer);render();return}
   if(data.id!==serial)return
  }
  target.width=data.width;target.height=data.height;
  target.getContext('2d').putImageData(new ImageData(data.pixels,data.width,data.height),0,0);
  if(target===output){
   ready=true;preview();buttons();notify('Готово · '+round(data.ms)+' мс')
  }
 }
 function selectStyle(key){
  style=key;
  for(const el of $('genStyles').children)el.setAttribute('aria-pressed',String(el.dataset.style===style));
  request()
 }
 for(const [key,name] of Object.entries(names)){
  const el=document.createElement('button'),tile=document.createElement('canvas');
  tile.id='tile-'+key;tile.width=320;tile.height=80;el.dataset.style=key;
  el.append(tile,name);el.onclick=()=>selectStyle(key);$('genStyles').append(el)
 }
 function paletteState(){
  for(const [i,el] of [...$('palettes').children].entries()){
   el.setAttribute('aria-pressed',String(inks.every((c,k)=>c.value===schemes[i][k+1])))
  }
 }
 function choose(i){
  inks.forEach((c,k)=>c.value=schemes[i][k+1]);paletteState();request()
 }
 schemes.forEach(([name,base,a,b],i)=>{
  const el=document.createElement('button');el.title=name;el.setAttribute('aria-label',name);
  const chip=document.createElement('i');chip.style.background='linear-gradient(112deg,'+base+','+a+' 52%,'+b+')';
  el.append(chip);el.onclick=()=>choose(i);$('palettes').append(el)
 });
 choose(0);
 for(const ink of inks)ink.oninput=()=>{paletteState();request(105)};
 for(const id of ['fieldScale','power','shade']){
  const el=$(id);el.oninput=()=>{el.nextElementSibling.textContent=el.value+'%';request(130)};el.oninput()
 }
 $('roll').onclick=()=>{$('seed').value=Math.floor(Math.random()*1000000);request()};
 $('seed').onchange=()=>{$('seed').value=state().seed;request()};
 $('withHUD').onchange=$('hideBase').onchange=preview;$('staticMode').onchange=buttons;
 function open(){
  if(!project||busy||drag||dialog.open)return;
  const [W,H]=dims();wall.width=W;wall.height=H;
  dialog.scrollTop=0;dialog.classList.toggle('wide',W>H);$('wallSize').textContent=W+' × '+H;
  cover=layers().filter(l=>l.opacity===100&&['box','image'].includes(props(l).shape)&&props(l).width===W&&props(l).height===H&&!l.animation);
  $('hideBaseRow').hidden=!cover.length;$('hideBase').checked=!!cover.length;
  moving=Object.keys(project.videos).length>0||project.effect!=='theme';
  $('staticRow').hidden=!moving;$('staticMode').checked=false;
  ready=applying=rendering=queued=false;buttons();dialog.showModal();
  if(!video.hidden)video.pause();
  try{
   const source='('+backgroundWorker.toString()+')('+JSON.stringify(fieldWeights)+')';
   const url=URL.createObjectURL(new Blob([source],{type:'text/javascript'}));
   try{worker=new Worker(url)}finally{URL.revokeObjectURL(url)}
   worker.onmessage=receive;worker.onerror=()=>fail();
   for(const key of Object.keys(names))worker.postMessage({...state(),id:key,style:key,width:320,height:80,colors:schemes[0].slice(1).map(rgb),seed:413,power:112,shade:0,scale:92});
   selectStyle(style)
  }catch{fail()}
 }
 $('makeBackground').onclick=$('generate').onclick=open;
 $('leaveGen').onclick=()=>dialog.close();
 dialog.oncancel=ev=>{if(applying)ev.preventDefault()};
 dialog.onclose=()=>{
  clearTimeout(timer);worker?.terminate();worker=null;serial++;
  output.width=wall.width=1;ready=rendering=queued=false;cover=[];
  if(playing&&!video.hidden)video.play().catch(()=>{})
 };
 async function finish(apply){
  if(!ready||applying||(apply&&moving&&!$('staticMode').checked))return;
  applying=true;$('genOptions').inert=true;buttons();
  try{
   const blob=await new Promise(ok=>output.toBlob(ok,'image/png'));
   ensure(blob&&blob.size<=5*units,'Не удалось сохранить PNG');
   if(apply){
    const hide=$('hideBase').checked;
    change(()=>{
     page().png=blob;
     if(hide)for(const l of cover)l.opacity=0;
     if(moving){project.videos={};project.effect='theme'}
    },true);
    dialog.close();message('Фон применён · '+names[style]+' · '+config.seed+' · Ctrl+Z для отмены')
   }else{
    const a=document.createElement('a');a.href=URL.createObjectURL(blob);
    a.download='CJGUN-'+style+'-'+config.seed+'-'+side+'.png';a.click();setTimeout(()=>URL.revokeObjectURL(a.href),60000)
   }
  }catch(error){notify(error.message,true)}
  finally{applying=false;$('genOptions').inert=false;buttons()}
 }
 $('saveWall').onclick=()=>finish(false);$('useWall').onclick=()=>finish(true)
})();
