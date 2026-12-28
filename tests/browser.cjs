// Playwright. The UI gets Rust frames from --render, the USB channel is a fixture.
const {chromium}=require('playwright'),assert=require('node:assert/strict'),fs=require('fs'),path=require('path');
const out=path.resolve(process.argv[2]);
(async()=>{
 const browser=await chromium.launch({headless:true,args:['--disable-dev-shm-usage']});
 try{
 const p=await browser.newPage({viewport:{width:1220,height:800}});
 p.setDefaultTimeout(4500);p.on('console',m=>{if(m.type()==='error')console.log(m.text().slice(0,100))});
 const errors=[];p.on('pageerror',e=>errors.push(String(e)));
 const app='http://display.localhost/';
 let state={seq:1,scene:2,w:480,h:1920,name:'Пульсар',ms:1000,brightness:40,flip:false,count:0,live:false,sent:0,note:'',format:'PNG',bytes:fs.statSync(out+"/pulsar-wire.png").size,us:Math.round(Number(process.env.FRAME_US||9000)),transfer:null,data:{cpu:61,memory:[37.5,96],gpu:{name:'RTX 5090',load:80,memory:[20,32],watts:376,temp:61,fan:47},down:133,up:34,time:'12:42:18'}};
 state.sampleUs=360;state.data.processor='AMD Ryzen 9 9950X';state.data.uptime=69265;
 state.slots=['CPULOAD','GPULOAD','GPUTEMP','GPUPWR','RAM_GB','GPURAM','DOWNDSPEED','UPSPEED'];
 state.data.metrics=Object.fromEntries([...state.slots,'GPUCLOCK'].map((id,i)=>[id,{name:['Загрузка CPU','Загрузка GPU','Температура GPU','Мощность GPU','Занято ОЗУ','Занято VRAM','Приём','Передача','Частота GPU'][i],formatted:['61%','80%','61°C','376 Вт','37,5 ГБ','20 ГБ','133 Мбит/с','34 Мбит/с','2600 МГц'][i],value:1,group:['CPU','GPU','GPU','GPU','Память','Память','Сеть','Сеть','GPU'][i]}]));
 let sent=[],motionFrames=0,clipSave,clipDraft,clipId=0;
 const themes=JSON.parse(require('node:child_process').execFileSync('python3',['-c',`import glob,json,zipfile,pathlib
print(json.dumps({pathlib.Path(p).stem:json.loads(zipfile.ZipFile(p).read("theme.json"))["widgets"] for p in glob.glob("themes/*.cjtheme")}))`]));
 const edits={};
 let revision=0;

 const files=['magma','north','pulsar','telemetry'];
 const framePath=()=>state.scene===4?path.join(out,'north-portrait-wire.png'):path.join(out,files[state.scene]+((state.scene<2)===(state.w>state.h)?'':state.w>state.h?'-landscape':'-portrait')+'-wire.png');
 await p.exposeFunction('requestNative',async arg=>{
  const m=JSON.parse(arg);sent.push(m.cmd);
  switch(m.cmd){
   case 'editing':{
    const key=path.basename(framePath(),'-wire.png');
    state.editor=m.enabled?{key,base:{background:100,layers:themes[key].map(widget=>({widget,opacity:100,font:'russo',plot:'line',weight:3,span:60}))},design:edits[key],revision}:null;
    break;
   }
   case 'saveDesign':assert.equal(m.key,state.editor.key);state.editor.design=edits[m.key]=m.design;state.editor.revision=++revision;break;
   case 'cycle':state.cycle=m.cycle;break;

   case 'pin':{
    assert.equal(m.id,4);
    state.favorites??=[0,1,2,3].map(builtin=>({builtin}));
    state.favorites[m.position]={id:4,name:'Север • Flow',video:true,images:{landscape:'/cover/north/1',portrait:'/cover/north/0'}};
    state.activeFavorite=state.scene<4?state.scene:null;
    state.pinEvent=[1,''];break
   }
   case 'favorite':
    if(state.favorites?.[m.position]?.video){
     Object.assign(state,{activeFavorite:m.position,scene:4,name:'Север • Flow',seq:state.seq+1});break
    }
    m.id=m.position;
   case 'scene': Object.assign(state,{scene:m.id,name:['Магма','Север','Пульсар','Телеметрия'][m.id],seq:state.seq+1}); break;
   case 'layout':Object.assign(state,{scene:3,slots:m.slots,name:'Телеметрия',seq:state.seq+1});break;
   case 'black':state.black=m.enabled;state.seq++;break;
   case 'brightness':state.brightness=m.value;break;
   case 'rate':state.ms=m.ms;break;
   case 'orientation': Object.assign(state,{w:m.landscape?1920:480,h:m.landscape?480:1920,seq:state.seq+1});break;
   case 'compact':state.compact=m.enabled;state.seq++;break;
   case 'clipPick':
     state.editor.clip={id:++clipId,name:'City 1080p.mp4',info:{width:1920,height:1080,duration:16000,turn:0}};
     state.editor.event=[clipId,'Готово'];break;
   case 'clipPreview':clipDraft=m.edit;break;
   case 'clipSave':clipSave=m;state.editor.progress=28;state.editor.event=[++clipId,'Обработка видео'];break;
   case 'clipCancel':state.editor.progress=null;state.editor.event=[++clipId,'Обработка отменена'];break;
   case 'chooseMovie':state.hasMovie=true;break;
   case 'video':state.video=m.options;break;
   case 'startup':state.startup=m.enabled;break;
   case 'reconnect':state.canReconnect=false;break;
   case 'scan':state.count=1;break;
   case 'start':state.live=true;break;
   case 'stop':state.live=false;break;
   case 'flip':state.flip=!state.flip;break;
   case 'import':assert(!m.file);state.picked=[1,4,''];break;
   case 'useTheme':assert.equal(m.id,4);assert(m.landscape);break;
   case 'export':assert(!m.file);break;
  }
 });
 await p.addInitScript(()=>{window.ipc={postMessage:s=>window.requestNative(s).then(()=>window.refresh())}});
 await p.route(app+'**',async r=>{
    const f=new URL(r.request().url()).pathname.slice(1);
    if(f==='state')return r.fulfill({json:{...state,bytes:fs.statSync(framePath()).size}});
    if(f==='motion'){motionFrames++;return r.fulfill({path:framePath()})}
    if(f==='preview'||f==='frame')return r.fulfill({path:framePath()});
    if(f==='gallery')return r.fulfill({json:{cards:[...files,'north'].map((file,id)=>({
     name:['Магма','Север','Пульсар','Телеметрия','Север • Flow'][id],id,file:id===4?'North-Flow.cjtheme':null,first:'portrait',
     video:id===4,images:{portrait:'/cover/'+file+'/0',landscape:'/cover/'+file+'/1'}
    }))}});
    if(f.startsWith('cover/')){
     const [,name,wide]=f.split('/'),suffix=(files.indexOf(name)<2)===(wide==='1')?'':wide==='1'?'-landscape':'-portrait';
     return r.fulfill({path:path.join(out,name+suffix+'-cover.png')})
    }
    if(['','ui.css','app.js','RussoOne.ttf','gallery.js','gallery.css'].includes(f))return r.fulfill({path:'ui/'+(f||'index.html')});
    return r.fulfill({status:404});
 });
 await p.goto(app);
 await p.waitForFunction(()=>document.querySelector('#frame').naturalWidth===480);
 await p.evaluate(()=>document.fonts.ready);
 assert(await p.isDisabled('#start'));assert.deepEqual(sent,[]);
 assert(await p.isVisible('#screen.vertical'));
 assert(await p.isVisible('[data-id="2"].active'));
 await p.evaluate(()=>{trail.length=0;for(let i=0;i<60;i++)trail.push([92+32*Math.sin(i/7)+18*Math.cos(i/2)+27*Math.sin(i*1.65),25+10*Math.cos(i*.9)+9*Math.sin(i*3)]);dashboard(view)});
 await p.waitForTimeout(330);
 await p.screenshot({path:out+'/display.png'});
 await p.click('[data-tab=info]');
 assert(await p.isHidden('#deviceChoice'));assert(await p.isHidden('.cadence'));
 await p.click('[data-output=auto]');await p.click('[data-fps="15"]');
 assert.deepEqual(state.video,{mode:'auto',fps:15});
 for(const mode of ['nvidia','amd','intel','cpu','auto']){
  await p.selectOption('#encoderChoice',mode);assert.equal(state.video.mode,mode);
 }
 await p.selectOption('#encoderChoice','cpu');
 await p.click('[data-output=auto]');assert.equal(state.video.mode,'cpu');
 await p.click('[data-output=still]');await p.waitForSelector('#deviceChoice',{state:'hidden'});
 await p.click('[data-output=auto]');await p.click('[data-fps="30"]');
 await p.waitForSelector('[data-fps="30"][aria-pressed=true]');
 await p.mouse.move(0,0);await p.screenshot({path:out+'/output.png'});
 await p.selectOption('#backdrop','contour');assert.equal(state.video.background,'contour');
 await p.selectOption('#backdrop','aurora');assert.equal(state.video.background,'aurora');
 await p.click('#pickMovie');await p.waitForFunction(()=>!document.querySelector('#movieOption').disabled);
 await p.selectOption('#backdrop','movie');assert.equal(state.video.background,'movie');
 await p.selectOption('#backdrop','theme');
 await p.selectOption('#model','small');await p.waitForSelector('#smallHint');assert(await p.isHidden('#videoControls'));
 await p.selectOption('#model','large');await p.waitForSelector('#videoControls');
 await p.check('#startup');assert(state.startup);
 await p.uncheck('#startup');assert(!state.startup);
 await p.click('[data-tab=screen]');
 await p.click('#black');assert.equal(state.black,true);
 await p.waitForSelector('#black[aria-pressed=true]');
 await p.click('#black');assert.equal(state.black,false);
 await p.click('#zoom');await p.waitForSelector('#large[open]');await p.click('#close');
 await p.click('#edit');await p.screenshot({path:out+'/sensors.png'}); await p.click('#slots button:nth-child(2)');await p.fill('#search','GPUCLOCK');await p.click('[data-key="GPUCLOCK"]');
 await p.click('#apply');await p.waitForSelector('[data-id="3"].active');assert.equal(state.slots[1],'GPUCLOCK');
 await p.click('[data-id="2"]');await p.waitForSelector('[data-id="2"].active');
 for(const tab of ['sensors','info','screen']){await p.click('[data-tab='+tab+']');assert(await p.isVisible('#'+tab))}
 for (const [orientation,base] of [['landscape',90],['portrait',0]]){
   await p.selectOption('#orientation',orientation);
   for(const id of [0,1,2,3]){
     await p.click('[data-id="'+id+'"]');await p.waitForSelector('[data-id="'+id+'"].active');
     for(const a of [base,base+180]){
       await p.waitForFunction(deg=>document.querySelector('#angle').textContent===deg+'°',a);
       assert.equal(await p.inputValue('#orientation'),orientation);
       assert.equal(await p.isVisible('#screen.vertical'),base===0);
       await p.click('#flip');
     }
     await p.waitForFunction(deg=>document.querySelector('#angle').textContent===deg+'°',base);
   }
   if(base===90){
     await p.waitForTimeout(240);
     await p.screenshot({path:out+'/landscape.png'});
     await p.click('#zoom');await p.waitForSelector('#large.landscape[open]');
     await p.locator('#bigFrame').evaluate(el=>el.decode());const r=await p.locator('#bigFrame').boundingBox();console.log('zoom',r);assert(Math.abs(r.width/r.height-4)<.02);
     await p.click('#close');
   }
 }
 await p.click('[data-id="2"]');await p.waitForSelector('.vertical');
 await p.screenshot({path:out+'/vertical.png'});
 await p.click('[data-id="1"]'); await p.waitForSelector('[data-id="1"].active');
 await p.click('#flip');await p.waitForFunction(()=>document.querySelector('#angle').textContent==='180°');
 await p.selectOption('#rate','2000');
 await p.click('#load');await p.waitForSelector('#applyTheme:enabled');
 const menu=selector=>p.locator(selector).evaluate(el=>el.dispatchEvent(new MouseEvent('contextmenu',{bubbles:true,cancelable:true})));
 assert.equal(await menu('[data-theme-key="0"]'),false);assert.equal(await menu('#findTheme'),true);
 await p.click('#galleryCycle');await p.waitForSelector('#rotation img');
 assert.equal(await p.locator('#rotation img').count(),4);
 await p.check('#cycleEnabled');
 for(const id of [1,2,3])await p.uncheck('#rotation input[value="'+id+'"]');
 assert(await p.isDisabled('#cycleApply'));
 await p.click('#rotation label:nth-child(3) img');
 await p.fill('#seconds','3601');assert(await p.isDisabled('#cycleApply'));
 await p.fill('#seconds','15');assert(await p.isEnabled('#cycleApply'));
 await p.mouse.move(0,0);await p.screenshot({path:out+'/cycle.png'});
 await p.setViewportSize({width:780,height:540});
 assert(await p.locator('#cycleDialog').evaluate(el=>el.scrollHeight<=el.clientHeight+1&&el.scrollWidth<=el.clientWidth+1));
 await p.click('#cycleDialog button[value=cancel]');
 await p.setViewportSize({width:1220,height:800});
 assert(!sent.includes('cycle'));assert(await p.isVisible('#themeGallery'));
 await p.click('[data-theme-key="0"]');assert.equal(state.scene,1);await p.click('#cancelTheme');
 assert(!sent.includes('useTheme'));
 await p.click('#load');await p.waitForSelector('#pickTheme:enabled');await p.click('#pickTheme');
 await p.waitForSelector('[data-theme-key="4"][aria-pressed=true]');await p.click('#tgLandscape');
 await p.waitForSelector('#applyTheme:enabled');await p.waitForFunction(()=>document.querySelector('#themeShot').naturalWidth===1920);await p.screenshot({path:out+'/gallery.png'});
 await p.click('#applyTheme');await p.waitForSelector('#themeGallery',{state:'hidden'});
 assert(sent.includes('useTheme'));await p.click('#export');
 await p.click('#scan');await p.waitForFunction(()=>!document.querySelector('#start').disabled);
 await p.click('#once');await p.click('button[value=cancel]');assert(!sent.includes('once'));
 await p.click('#start');await p.click('button[value=send]');await p.waitForSelector('.stop');
 Object.assign(state,{canReconnect:true,stream:{fps:30,encoder:'Test GPU',depth:1,encode_us:2200},actual:29.8});
 await p.evaluate(()=>window.refresh());
 await p.click('#transport');assert(await p.isDisabled('[data-output=still]'));assert(await p.isDisabled('#model'));assert(await p.isDisabled('#encoderChoice'));assert(await p.isDisabled('#backdrop'));
 assert(await p.isVisible('#stopOutput'));assert(await p.isHidden('#reconnect'));
 await p.mouse.move(0,0);await p.screenshot({path:out+'/settings.png'});
 await p.setViewportSize({width:960,height:620});await p.screenshot({path:out+'/settings-small.png'});
 assert(await p.evaluate(()=>[...document.querySelectorAll('#info .box')].every(el=>el.scrollHeight<=el.clientHeight+1)));
 await p.setViewportSize({width:1220,height:800});
 await p.click('#diagnostics summary');
 await p.waitForFunction(()=>document.querySelector('#actualRate').textContent.includes('29,8'));
 await p.click('#reconnect');assert(sent.includes('reconnect'));await p.waitForSelector('#reconnect',{state:'hidden'});
 await p.click('#showPanel');
 Object.assign(state,{stream:{fps:0,fallback:'Возврат к кадрам'},actual:0});
 await p.evaluate(()=>window.refresh());await p.waitForFunction(()=>document.querySelector('#note').textContent==='Возврат к кадрам');
 Object.assign(state,{waiting:true,count:0,stream:null});
 await p.evaluate(()=>window.refresh());
 assert.equal(await p.textContent('#mode'),'Переподключение USB');
 assert(await p.isDisabled('#once'));assert(await p.isEnabled('#start'));
 await p.click('#start');Object.assign(state,{waiting:false,count:1});
 await p.waitForFunction(()=>!document.querySelector('#start').classList.contains('stop'));
 for (const [width,height] of [[780,540],[960,620],[1360,768],[1600,900]]){
   await p.setViewportSize({width,height});
   for (const id of [0,2]){
    await p.selectOption('#orientation',id===0?'landscape':'portrait');
    await p.click('[data-id="'+id+'"]');await p.waitForSelector('[data-id="'+id+'"].active');
    assert(await p.evaluate(()=>document.body.scrollWidth<=innerWidth));
    if(width===780 && id===2)await p.screenshot({path:out+'/compact.png'});
    const overflow=await p.evaluate(()=>document.body.scrollHeight-innerHeight); console.log(width,height,id,overflow);assert(overflow<=1);
   }
 }
 await p.setViewportSize({width:1220,height:800});
 await p.click('#cycle');await p.check('#cycleEnabled');await p.fill('#seconds','10');
 await p.uncheck('#rotation input[value="1"]');await p.click('#cycleApply');
 await p.waitForFunction(()=>view.cycle?.seconds===10);assert.deepEqual(state.cycle.scenes,[0,2,3]);
 await p.click('#load');await p.waitForSelector('#applyTheme:enabled');
 await p.click('#galleryCycle');await p.fill('#seconds','20');await p.click('#cycleApply');
 await p.waitForSelector('#themeGallery',{state:'hidden'});
 await p.waitForFunction(()=>view.cycle?.seconds===20);
 assert.deepEqual(state.cycle,{enabled:true,seconds:20,scenes:[0,2,3]});
 assert.equal(sent.filter(cmd=>cmd==='useTheme').length,1);
 await p.click('#motion');await p.waitForFunction(()=>frameCounter>2);assert(motionFrames>=2);
 await p.click('#zoom');await p.waitForFunction(()=>document.querySelector('#bigFrame').src.includes('full=1'));
 await p.click('#close');await p.click('#motion');
 await p.click('#studio');await p.waitForSelector('#layerList .current');
 await p.click('#clipTab');assert(await p.isEnabled('#clipOpen'));assert(await p.isDisabled('[data-clip=mp4]'));
 await p.click('#clipOpen');await p.waitForSelector('#clipMeta');
 assert.equal(await p.inputValue('#clipEnd'),'16');
 await p.fill('#clipStart','2');await p.fill('#clipEnd','1');assert(await p.isDisabled('[data-clip=apply]'));
 await p.fill('#clipEnd','14');await p.selectOption('#clipSpeed','1.5');
 assert((await p.textContent('#clipLength')).includes('8 с'));
 for(const fit of ['contain','stretch','blur','cover'])await p.click('[data-fit='+fit+']');
 await p.selectOption('#clipTurn','1');
 const rect=await p.locator('#bezel').boundingBox();
 const cx=rect.x+rect.width/2,cy=rect.y+rect.height/2;
 await p.mouse.move(cx,cy);await p.mouse.wheel(0,-120);await p.waitForFunction(()=>clip.edit.zoom>1);
 await p.mouse.down();await p.mouse.move(cx+19,cy+6,{steps:4});await p.mouse.up();
 await p.waitForFunction(()=>clip.edit.x!==0);assert(await p.isHidden('#large'));
 await p.waitForTimeout(100);assert(clipDraft.x!==0&&clipDraft.turn===1&&clipDraft.zoom>1);
 await p.mouse.move(0,0);await p.screenshot({path:out+'/clip.png'});
 await p.setViewportSize({width:780,height:540});await p.screenshot({path:out+'/clip-small.png'});
 assert(await p.evaluate(()=>['clipSource','clipControls','clipActions'].every(id=>$(id).scrollWidth<=$(id).clientWidth+1)));
 await p.setViewportSize({width:1220,height:800});
 for(const action of ['mp4','theme','apply']){
   await p.click('[data-clip='+action+']');await p.waitForSelector('#clipCancel');
   assert.equal(clipSave.action,action);assert.deepEqual(clipSave.edit,clipDraft);
   assert.equal(clipSave.key,state.editor.key);assert(await p.isDisabled('#layersTab'));
   await p.click('#clipCancel');await p.waitForSelector('#clipButtons');
 }
 await p.click('#clipReset');assert.equal(await p.inputValue('#clipZoom'),'100');
 await p.click('#clipClear');await p.click('#layersTab');
 const original=await p.locator('#layerList>div').count();
 await p.click('#addLayer');await p.selectOption('#kind','chart');await p.click('#insertLayer');
 await p.selectOption('#plot','area');await p.selectOption('#span','30');await p.fill('#weight','6');await p.press('#weight','Tab');
 await p.selectOption('#source','GPULOAD');
 await p.focus('#alpha');await p.keyboard.press('ArrowLeft');
 await p.waitForFunction(()=>unsaved);
 const beforeDrag=await p.evaluate(()=>currentLayer().widget.y);
 const selectionRect=await p.locator('#outline').boundingBox();
 const origin=[selectionRect.x+selectionRect.width/2,selectionRect.y+selectionRect.height/2];
 await p.mouse.move(...origin);await p.mouse.down();await p.mouse.move(origin[0]+5,origin[1]-22,{steps:5});await p.mouse.up();
 await p.waitForFunction(y=>currentLayer().widget.y!==y,beforeDrag);
 assert(!await p.isVisible('#large'));
 await p.screenshot({path:out+'/layers.png'});
 await p.click('#below');await p.click('#above');await p.click('#copyLayer');await p.click('#removeLayer');
 assert.equal(await p.locator('#layerList>div').count(),original+1);
 await p.click('#saveDesign');await p.waitForFunction(()=>!unsaved&&!saving);
 const chart=state.editor.design.layers.at(-1);assert.equal(chart.opacity,99);assert.equal(chart.plot,'area');assert.equal(chart.weight,6);
 await p.click('#addLayer');await p.selectOption('#kind','text');await p.click('#insertLayer');
 await p.selectOption('#font','mono');await p.fill('#size','41');await p.press('#size','Tab');
 await p.waitForFunction(()=>currentLayer().widget.kind.text.size===41);
 await p.setViewportSize({width:780,height:540});await p.screenshot({path:out+'/layers-small.png'});
 await p.click('#revert');await p.click('#studio');
 await p.selectOption('#orientation','landscape');await p.waitForFunction(()=>view.w>view.h);
 await p.setViewportSize({width:1360,height:768});await p.click('#studio');await p.waitForSelector('#layerList .current');
 await p.click('#addLayer');await p.selectOption('#kind','text');await p.click('#insertLayer');
 await p.screenshot({path:out+'/layers-wide.png'});
 await p.click('[data-tab=screen]');await p.click('#discard button[value=leave]');
 await p.waitForFunction(()=>!editing);
 const samples=await p.evaluate(async()=>{
  const results=[];for(let i=0;i<30;i++){
   await new Promise(requestAnimationFrame);const t=performance.now();
   document.querySelectorAll('nav [data-tab]')[i%3].click();await new Promise(requestAnimationFrame);results.push(performance.now()-t);
  }return results.sort((a,b)=>a-b)
 });
 console.log('tab click to next RAF ms', samples[15],samples[28],samples[29]);
 assert(sent.includes('export')&&sent.includes('import')&&sent.includes('rate')&&sent.includes('stop'));
 await p.click('[data-tab=screen]');
 const framesBefore=motionFrames;
 Object.assign(state,{seq:state.seq+1,w:480,h:1920,scene:4,generation:1,paired:true,bundled:true,video:{mode:'auto',background:'bundle',fps:30}});
 await p.evaluate(()=>window.refresh());
 await p.waitForFunction(()=>view.scene===4&&playing);
 await p.waitForTimeout(300);
 assert(motionFrames>framesBefore);assert(!await p.isDisabled('#orientation'));
 await p.click('[data-tab=info]');assert.equal(await p.inputValue('#backdrop'),'bundle');
 await p.click('[data-tab=screen]');await p.click('#motion');
 Object.assign(state,{seq:state.seq+1,paired:false,live:true});await p.evaluate(()=>window.refresh());
 assert(await p.isDisabled('#orientation'));assert(await p.isDisabled('#export'));assert(!await p.isDisabled('#load'));
 await p.click('#load');await p.waitForSelector('#themeShot');assert(await p.isDisabled('#applyTheme'));assert(await p.isDisabled('#pickTheme'));
 await p.click('#galleryCycle');assert((await p.textContent('#cycleNote')).includes('В избранное'));assert(await p.isDisabled('#pinTheme'));
 assert.equal(await p.locator('#rotation input:checked').count(),3);
 await p.keyboard.press('Escape');await p.click('#cancelTheme');
 await p.click('[data-tab=info]');await p.click('#stopOutput');
 await p.waitForSelector('[data-output=still]:enabled');assert(!state.live);
 await p.click('[data-tab=screen]');await p.click('#load');
 await p.click('[data-theme-key="4"]');await p.click('#pinTheme');
 assert.equal(await p.locator('#pinPlaces button').count(),4);
 await p.screenshot({path:out+'/pin.png'});
 await p.click('#pinPlaces button:nth-child(3)');
 await p.waitForFunction(()=>view.pinEvent?.[0]===1);
 await p.click('#cancelTheme');
 assert((await p.textContent('[data-id="2"]')).includes('Север • Flow'));
 await p.click('[data-id="2"]');await p.waitForSelector('[data-id="2"].active');
 await p.screenshot({path:out+'/favorites.png'});
 await p.click('#cycle');assert((await p.textContent('#rotation')).includes('Север • Flow'));
 await p.keyboard.press('Escape');
 assert.deepEqual(errors,[]);
 console.log('app OK',sent.join(' '));
 if(process.env.SITE){
  const site=await browser.newPage({acceptDownloads:true});
  site.on('pageerror',e=>errors.push(String(e)));
  await site.route('**/*',r=>r.request().url().startsWith('http://127.0.0.1:19481/')?r.continue():r.abort());
  await site.goto('http://127.0.0.1:19481/turzx/konstruktor/');
  await site.fill('#k-imya','Проба CJGUN');
  const [dl]=await Promise.all([site.waitForEvent('download',{timeout:15000}),site.click('#k-display')]);
  await dl.saveAs(out+'/browser.cjtheme');
  console.log('site OK',dl.suggestedFilename(),fs.statSync(out+'/browser.cjtheme').size);
  assert.deepEqual(errors,[]);
 }
 } finally {await browser.close()}
})().catch(e=>{console.error(e);process.exit(1)});
