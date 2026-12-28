const {chromium}=require('playwright'),assert=require('node:assert/strict'),fs=require('fs'),path=require('path');
(async()=>{
 const root=path.resolve(process.argv[2]||'checks');fs.mkdirSync(root,{recursive:true});
 const browser=await chromium.launch({args:['--disable-gpu']});
 try{
  const p=await browser.newPage({viewport:{width:1380,height:910},acceptDownloads:true});
  p.setDefaultTimeout(9000);
  const errors=[];
  p.on('pageerror',err=>{errors.push(err.message);console.error(err.message)});
  p.on('console',m=>{if(m.type()==='error')console.log(m.text().slice(0,200))});
  p.on('request',req=>{
   const u=new URL(req.url());
   if(['http:','https:'].includes(u.protocol)&&u.href!==process.env.EDITOR_URL)errors.push('Unexpected request '+u.origin)
  });
  const ready=async()=>p.waitForFunction(()=>project&&!busy);
  const wait=async()=>p.waitForFunction(()=>!document.getElementById('saveWall').disabled);
  const download=async(id,file)=>{
   const [dl]=await Promise.all([p.waitForEvent('download'),p.click('#'+id)]);
   const dest=path.join(root,file);await dl.saveAs(dest);return fs.readFileSync(dest)
  };
  const png=async(file,w,h)=>{
   const b=await download('saveWall',file);
   assert.equal(b.readUInt32BE(16),w);assert.equal(b.readUInt32BE(20),h);return b
  };
  const shot=async label=>{await p.waitForTimeout(140);await p.screenshot({path:path.join(root,label+'.png')})};
  const apply=async()=>{await p.click('#useWall');await p.waitForSelector('#generator',{state:'hidden'});await ready()};
  const open=async()=>{await p.click('#generate');await wait()};
  const choose=async key=>{await p.click('[data-style="'+key+'"]');await wait()};
  await p.goto(process.env.EDITOR_URL||'file://'+path.resolve(process.env.EDITOR||'constructor/index.html'));
  await ready();
  const rename=async value=>{await p.fill('#name',value);await p.locator('#name').blur()};
  await rename('Лёд');await open();await shot('generator');
  const results={},files=[];
  for(const key of ['silk','nebula','prism','contour','dots','ribbon']){
   await choose(key);results[key]=await p.innerText('#job');
   const b=await png(key+'.png',480,1920);
   assert(!files.some(last=>last.equals(b)));files.push(b)
  }
  console.log('CPU render',results);
  await choose('silk');await p.check('#withHUD');
  assert(files[0].equals(await png('repeat.png',480,1920)));
  await shot('generator-hud');
  await p.click('#roll');await wait();
  assert(!files[0].equals(await png('random.png',480,1920)));
  await p.fill('#seed','413');await p.locator('#seed').blur();await wait();
  await apply();await download('save','Ice.cjtheme');
  await p.keyboard.press('Control+z');
  await download('save','original.cjtheme');
  await p.keyboard.press('Control+y');
  assert.deepEqual(await download('save','redo.cjtheme'),fs.readFileSync(path.join(root,'Ice.cjtheme')));
  await p.click('#page');await p.click('#spectrum');await p.click('#applyTheme');await ready();
  await rename('Мята');
  await p.click('#landscape');await ready();await open();await choose('ribbon');
  assert(await p.isChecked('#hideBase'));
  await p.click('#palettes button:nth-child(2)');await wait();await shot('generator-wide');
  await png('mint.png',1920,480);await apply();
  assert.equal(await p.evaluate(()=>layers()[0].opacity),0);
  await p.click('#portrait');await ready();await open();await wait();await apply();
  await download('save','Mint.cjtheme');await shot('mint-theme');
  await p.setInputFiles('#file',path.join(root,'Mint.cjtheme'));await ready();
  assert(await p.evaluate(()=>!document.querySelector('#status.bad')&&layers()[0].opacity===0));
  await p.setViewportSize({width:390,height:815});await open();await shot('mobile');
  assert(await p.evaluate(()=>{const d=document.querySelector('#generator');return d.scrollWidth<=d.clientWidth+1}));
  await p.keyboard.press('Escape');
  await p.setViewportSize({width:1080,height:720});await open();await shot('compact');
  await p.keyboard.press('Escape');
  await p.waitForSelector('#generator',{state:'hidden'});
  const video=path.join(root,'North-Flow.cjtheme');
  if(fs.existsSync(video)){
   await p.setInputFiles('#file',video);await ready();await open();
   assert(await p.isDisabled('#useWall'));await p.keyboard.press('Escape');
   const count=()=>p.evaluate(()=>Object.keys(project.videos).length);
   assert.equal(await count(),2);await open();await p.check('#staticMode');await apply();
   assert.equal(await count(),0);
   await p.keyboard.press('Control+z');assert.equal(await count(),2);
   console.log('Protected video replacement and undo OK')
  }
  assert.deepEqual(errors,[]);console.log('Background editor OK')
 }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exit(1)})
