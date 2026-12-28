// npm Playwright and ffmpeg on the build host. No video or font downloads.
const {chromium}=require('playwright'),assert=require('node:assert/strict'),fs=require('fs'),path=require('path');
const {spawn}=require('node:child_process'),{once}=require('node:events');
const target=path.resolve(process.argv[2]||'checks');
fs.mkdirSync(target,{recursive:true});
async function clip(wide){
 const width=wide?1920:480,height=wide?480:1920;
 const name=path.join(target,wide?'landscape.mp4':'portrait.mp4');
 const app=spawn('ffmpeg',['-nostdin','-v','error','-y','-f','rawvideo','-pix_fmt','rgb24','-s',width+'x'+height,'-r','30','-i','pipe:0','-an','-c:v','libx264','-preset','veryfast','-crf','16','-pix_fmt','yuv420p','-bf','0','-g','60','-movflags','+faststart',name],{stdio:['pipe','ignore','inherit']});
 const pixels=Buffer.alloc(width*height*3);
 for(let i=0;i<180;i++){
  const t=Math.PI*2*i/180;
  pixels.fill(0);
  for(let u=0;u<1920;u++){
   const a=u/1920*2*Math.PI;
   for(let edge=0;edge<2;edge++){
    const shift=edge*Math.PI+t;
    const power=.53+.45*Math.cos(2*a-shift);
    for(let n=0;n<12;n++){
     let v=3+n*3+(1+n*.7)*(Math.sin(a*3+shift)+Math.sin(n*.13+a*6-shift)*.7);
     for(let k=-2;k<=2;k++){
      const vv=Math.round(v)+k;if(vv<0)continue;
      let y=edge?479-vv:vv;
      const p=3*(wide?y*width+u:u*width+y);
      const q=power*(1-n/13)*Math.max(0,1-Math.abs(Math.round(v)+k-v)*.55);
      pixels[p]=Math.max(pixels[p],q*46);
      pixels[p+1]=Math.max(pixels[p+1],q*222);
      pixels[p+2]=Math.max(pixels[p+2],q*255);
     }
    }
   }
  }
  if(!app.stdin.write(pixels))await once(app.stdin,'drain')
 }
 app.stdin.end();assert.equal((await once(app,'exit'))[0],0);
}
(async()=>{
 if(!process.env.REUSE_MP4){await clip(false);await clip(true)}
 const browser=await chromium.launch();
 try{
 const p=await browser.newPage({viewport:{width:1380,height:910},acceptDownloads:true});
 const errors=[];p.setDefaultTimeout(10000);
 p.on('request',req=>{
  const u=new URL(req.url());
  if(['http:','https:'].includes(u.protocol)&&u.href!==process.env.EDITOR_URL)errors.push('Unexpected request '+u.origin)
 });
 p.on('pageerror',err=>{errors.push(err.message);console.error(err.message)});
 p.on('console',m=>{if(m.type()==='error')console.log(m.text().slice(0,125))});
 await p.goto(process.env.EDITOR_URL||'file://'+path.resolve(process.env.EDITOR||'constructor/index.html'));
 const state=()=>p.evaluate(()=>({side,items:layers(),selected,busy,first:project.first}));
 const idle=async()=>{await p.waitForFunction(()=>project&&!busy);assert.equal(await p.locator('#status.bad').count(),0,await p.textContent('#status'))};
 const select=async(id,file)=>{await p.setInputFiles('#'+id,file);await idle()};
 const save=async (file,key=false)=>{const [dl]=await Promise.all([p.waitForEvent('download'),key?p.keyboard.press('Control+s'):p.click('#save')]);await dl.saveAs(path.join(target,file));await idle()};
 const shot=async label=>{await p.waitForTimeout(330);await p.screenshot({path:path.join(target,label+'.png')})};
 const put=async(id,v)=>{await p.fill('#'+id,String(v));await p.locator('#'+id).blur()};
 const add=t=>p.click('[data-add="'+t+'"]');
 const drag=async(selector,x,y)=>{
 const r=await p.locator(selector).boundingBox(),a=r.x+r.width/2,b=r.y+r.height/2;
 await p.mouse.move(a,b);await p.mouse.down();await p.mouse.move(a+x,b+y,{steps:9});await p.mouse.up()
 };
 await idle();await p.click('#play');await shot('constructor');
 assert.equal((await state()).items.length,16);await save('Vector.cjtheme');
 await p.click('#page');await p.click('#spectrum');await p.click('#applyTheme');await idle();await save('Spectrum.cjtheme');
 await p.click('#landscape');await idle();await shot('spectrum-wide');
 await p.click('#library');assert.equal(await p.locator('#cards button').count(),8);await shot('library');
 await p.click('[data-preset=temp]');assert.equal((await state()).selected.length,5);
 await p.keyboard.press('Control+Shift+g');assert.equal((await state()).items.at(-1).group,undefined);
 await p.click('#portrait');await idle();await select('file',path.join(target,'Spectrum.cjtheme'));
 await p.click('#library');await p.click('[data-preset=cpu]');
 assert.equal((await state()).selected.length,3);await p.keyboard.press('Control+z');
 assert.deepEqual(await p.evaluate(()=>slots(project)),[1]);
 await p.click('[data-index="4"] .item');await shot('spectrum');
 await p.click('#new');await idle();assert.equal((await state()).items.length,0);
 await add('chart');
 const w0=(await state()).items[0].widget;
 await drag('[data-handle=se]',12,20);
 const w1=(await state()).items[0].widget;
 assert(w1.kind.chart.height>w0.kind.chart.height&&w1.kind.chart.width>w0.kind.chart.width);
 await drag('.outline',-6,-37);
 const w2=(await state()).items[0].widget;
 assert(w2.y<w1.y&&w2.x<w1.x);
 await p.keyboard.press('Control+z');assert.deepEqual((await state()).items[0].widget,w1);
 await p.keyboard.press('Control+y');assert.deepEqual((await state()).items[0].widget,w2);
 await p.selectOption('#prop-plot','area');await p.selectOption('#prop-span','30');
 await add('caption');await put('prop-caption','CJGUN / ТЕСТ');await put('prop-y',126);
 await p.click('[data-index="0"] .item',{modifiers:['Control']});assert.equal((await state()).selected.length,2);
 await p.keyboard.press('Control+g');assert((await state()).items.every(l=>l.group===1));
 await p.keyboard.press('ArrowDown');assert.equal((await state()).items[1].widget.y,127);
 await p.keyboard.press('Control+d');assert.equal((await state()).items.length,4);
 await p.keyboard.press('Delete');assert.equal((await state()).items.length,2);
 await p.click('#stack [data-index="0"] .lock');await p.click('[data-index="1"] .item');
 assert(await p.isDisabled('#remove'));
 await add('bar');await p.click('#down');assert((await state()).items[1].widget.kind.bar);
 await p.click('#up');await p.click('#grid');await p.click('#snap');
 await p.click('#in');await p.click('#fit');await p.click('#landscape');await idle();
 await add('ring');await put('prop-radius',176);await add('text');await p.selectOption('#prop-sensor','GPULOAD');
 await p.click('#portrait');await idle();assert.equal((await state()).items.length,3);
 await p.click('#page');await p.click('#portrait');await idle();
 await select('movieFile',path.join(target,'portrait.mp4'));
 await p.click('#landscape');await idle();await select('movieFile',path.join(target,'landscape.mp4'));
 await p.click('#portrait');await idle();await put('name','Тест подписи');
 await add('frame');await p.click('#gradient');await put('prop-weight',8);
 await p.selectOption('#motion','pulse');await put('prop-period',1450);
 assert.equal((await state()).items.at(-1).animation.period,1450);
 await add('ellipse');await p.selectOption('#motion','blink');await put('prop-width',50);
 await add('line');await put('prop-height',56);await p.check('#prop-reverse');
 await add('caption');await put('prop-caption','Шрифт 12');await put('prop-y',356);
 await p.setInputFiles('#typeFile','Cargo.toml');await p.waitForFunction(()=>!busy);assert.equal(await p.locator('#status.bad').count(),1);
 await select('typeFile',process.env.TEST_FONT||'ui/RussoOne.ttf');
 assert.equal(await p.inputValue('#prop-font'),'custom');
 const png=await p.evaluate(async()=>{
  const c=document.createElement('canvas');c.width=80;c.height=64;const g=c.getContext('2d');
  g.fillStyle='#ff8055';g.fillRect(8,8,64,48);return c.toDataURL().split(',')[1]
 });
 await select('logoFile',{name:'mark.png',mimeType:'image/png',buffer:Buffer.from(png,'base64')});
 await put('prop-x',72);await put('prop-y',210);
 await p.keyboard.press('Control+d');assert.deepEqual(await p.evaluate(()=>slots(project)),[0,1]);
 await p.keyboard.press('Control+z');await save('Sample.cjtheme');
 await p.waitForTimeout(700);assert.equal(await p.textContent('#draft'),'Сохранено локально');
 const original=await state();
 await p.reload();await idle();assert.deepEqual((await state()).items,original.items);
 await p.click('#new');await idle();await select('file',path.join(target,'Sample.cjtheme'));
 assert.deepEqual((await state()).items,original.items);assert(await p.evaluate(()=>document.fonts.has(activeFace)));
 await save('Sample2.cjtheme',true);
 assert.deepEqual(fs.readFileSync(path.join(target,'Sample2.cjtheme')),fs.readFileSync(path.join(target,'Sample.cjtheme')));

 console.log('Blank, drag, resize, group, undo, autosave, video, reopen OK');
 await select('file','themes/north-portrait.cjtheme');await p.click('#page');
 const chooser=p.waitForEvent('filechooser');await p.click('#merge');await (await chooser).setFiles('themes/north.cjtheme');await idle();
 await put('name','Север • Flow');assert(await p.isChecked('#overlay'));
 await save('static.cjtheme');
 await select('movieFile',path.join(target,'landscape.mp4'));
 await p.click('#portrait');await idle();await select('movieFile',path.join(target,'portrait.mp4'));
 await p.selectOption('#first','portrait');await save('North-Flow.cjtheme');
 await select('file',path.join(target,'North-Flow.cjtheme'));
 assert.equal(await p.inputValue('#name'),'Север • Flow');assert.equal(await p.inputValue('#first'),'portrait');
 await p.waitForFunction(()=>document.querySelector('#video').currentTime>.08);
 await p.click('#page');await p.selectOption('#first','landscape');await save('again.cjtheme');
 await p.click('#clearMovie');await p.click('#landscape');await idle();await p.click('#clearMovie');await p.click('#dropPage');
 await save('one.cjtheme');
 await select('file',path.join(target,'North-Flow.cjtheme'));await p.click('#page');
 await p.click('#clearMovie');await p.click('#landscape');await idle();await p.click('#dropPage');
 await save('without-video.cjtheme');await select('file',path.join(target,'without-video.cjtheme'));
 assert.equal(await p.inputValue('#effect'),'theme');
 await select('file',path.join(target,'Vector.cjtheme'));await p.click('[data-index="15"] .item');
 for(const [width,height] of [[1080,720],[820,590],[390,820]]){
  await p.setViewportSize({width,height});await shot('screen-'+width);
  assert(await p.evaluate(()=>document.body.scrollWidth<=innerWidth))
 }
 await p.setInputFiles('#file','Cargo.toml');await p.waitForFunction(()=>!busy);assert(await p.locator('#status.bad').count());
 if(fs.existsSync(path.join(target,'copy.cjtheme'))){
  await select('file',path.join(target,'copy.cjtheme'));
  assert.equal(await p.inputValue('#first'),'landscape');
  assert.deepEqual(await p.evaluate(()=>slots(project)),[0,1]);
  await p.click('#portrait');await idle();
  assert.deepEqual((await state()).items,original.items);
  await save('from-windows.cjtheme')
 }
 assert.deepEqual(errors,[]);console.log('Constructor round trip OK')
 }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exit(1)})
