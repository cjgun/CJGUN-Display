// Playwright. The UI gets Rust frames from --render, the USB channel is a fixture.
const {chromium}=require('playwright'),assert=require('node:assert/strict'),fs=require('fs'),path=require('path');
const out=path.resolve(process.argv[2]);
(async()=>{
 const browser=await chromium.launch({headless:true,args:['--disable-dev-shm-usage']});
 try{
 const p=await browser.newPage({viewport:{width:1220,height:800}});
 const errors=[];p.on('pageerror',e=>errors.push(String(e)));
 const app='http://display.localhost/';
 let state={seq:1,scene:2,w:480,h:1920,name:'Пульсар',ms:1000,brightness:40,flip:false,count:0,live:false,sent:0,note:'',format:'PNG',bytes:fs.statSync(out+"/pulsar-wire.png").size,us:Math.round(Number(process.env.FRAME_US||9000)),transfer:null,data:{cpu:61,memory:[37.5,96],gpu:{name:'RTX 5090',load:80,memory:[20,32],watts:376,temp:61,fan:47},down:133,up:34,time:'12:42:18'}};
 let sent=[];
 const files=['magma','north','pulsar'];
 await p.exposeFunction('requestNative',async arg=>{
  const m=JSON.parse(arg);sent.push(m.cmd);
  switch(m.cmd){
   case 'scene': Object.assign(state,{scene:m.id,name:['Магма','Север','Пульсар'][m.id],w:m.id===2?480:1920,h:m.id===2?1920:480,seq:state.seq+1}); break;
   case 'brightness':state.brightness=m.value;break;
   case 'rate':state.ms=m.ms;break;
   case 'scan':state.count=1;break;
   case 'start':state.live=true;break;
   case 'stop':state.live=false;break;
   case 'flip':state.flip=!state.flip;break;
   case 'import':assert.equal(m.file,fs.readFileSync('themes/north.cjtheme').toString('base64'));break;
  }
 });
 await p.addInitScript(()=>{window.ipc={postMessage:s=>window.requestNative(s).then(()=>window.refresh())}});
 await p.route(app+'**',async r=>{
    const f=new URL(r.request().url()).pathname.slice(1);
    if(f==='state')return r.fulfill({json:state});
    if(f==='frame')return r.fulfill({path:path.join(out,files[state.scene]+'-wire.png')});
    if(['','ui.css','app.js','RussoOne.ttf'].includes(f))return r.fulfill({path:'ui/'+(f||'index.html')});
    return r.fulfill({status:404});
 });
 await p.goto(app);
 await p.waitForFunction(()=>document.querySelector('#frame').naturalWidth===480);
 await p.evaluate(()=>document.fonts.ready);
 assert(await p.isDisabled('#start'));assert.deepEqual(sent,[]);
 assert(await p.isVisible('#screen.vertical'));
 assert(await p.isVisible('[data-id="2"].active'));
 await p.screenshot({path:out+'/display.png'});
 for(const tab of ['sensors','info','screen']){await p.click('[data-tab='+tab+']');assert(await p.isVisible('#'+tab))}
 await p.click('[data-id="0"]');await p.waitForSelector('#screen:not(.vertical)');
 await p.click('[data-id="2"]');await p.waitForSelector('.vertical');
 await p.screenshot({path:out+'/vertical.png'});
 await p.click('[data-id="1"]'); await p.waitForSelector('[data-id="1"].active');
 await p.click('#flip');await p.waitForFunction(()=>document.querySelector('#angle').textContent==='180°');
 await p.selectOption('#rate','2000');
 await p.setInputFiles('#file','themes/north.cjtheme');
 await p.click('#scan');await p.waitForFunction(()=>!document.querySelector('#start').disabled);
 await p.click('#once');await p.click('button[value=cancel]');assert(!sent.includes('once'));
 await p.click('#start');await p.click('button[value=send]');await p.waitForSelector('.stop');await p.click('#start');
 await p.waitForFunction(()=>!document.querySelector('#start').classList.contains('stop'));
 for (const [width,height] of [[780,540],[960,620],[1360,768],[1600,900]]){
   await p.setViewportSize({width,height});
   for (const id of [0,2]){
    await p.click('[data-id="'+id+'"]');await p.waitForSelector('[data-id="'+id+'"].active');
    assert(await p.evaluate(()=>document.body.scrollWidth<=innerWidth));
    const overflow=await p.evaluate(()=>document.body.scrollHeight-innerHeight); console.log(width,height,id,overflow);assert(overflow<=1);
   }
 }
 assert(sent.includes('import')&&sent.includes('rate')&&sent.includes('stop'));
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
