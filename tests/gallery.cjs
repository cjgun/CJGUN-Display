const {chromium}=require('playwright'),assert=require('node:assert/strict'),path=require('node:path');
(async()=>{
 const root=path.resolve(process.argv[2]||'checks');
 const browser=await chromium.launch();
 try{
 const p=await browser.newPage({viewport:{width:1380,height:910}});
 p.setDefaultTimeout(7500);
 const errors=[];
 p.on('pageerror',e=>{errors.push(e.message);console.error(e.message)});
 p.on('console',m=>{if(m.type()==='error')console.log(m.text().slice(0,200))});
 const shot=async label=>{await p.waitForTimeout(140);await p.screenshot({path:path.join(root,label+'.png')})};
 const current=()=>p.evaluate(()=>[project.name,side,layers().length]);
 const loaded=async (name,wide=false)=>{
  await p.waitForFunction(([n,w])=>{
   const img=document.getElementById('themeShot');
   return document.getElementById('chosenTheme').textContent===n&&img.complete&&img.naturalWidth===(w?960:240)&&!document.getElementById('applyTheme').disabled
  },[name,wide])
 };
 const pick=async (id,files)=>{
   const [chooser]=await Promise.all([p.waitForEvent('filechooser'),p.click('#'+id)]);
   await chooser.setFiles(files.map(f=>path.join(root,f)))
 };
 await p.goto(process.env.EDITOR_URL||'file://'+path.resolve(process.env.EDITOR||'constructor/index.html'));
 await p.waitForFunction(()=>project&&!busy);
 const prior=await current();
 await p.click('#browse');await loaded('Вектор');assert.equal(await p.locator('.tgCard').count(),6);
 assert(await p.isDisabled('#tgLandscape'));
 await p.click('[data-theme-key=spectrum]');await loaded('Спектр');await shot('gallery');
 await p.click('#tgLandscape');await loaded('Спектр',true);await shot('gallery-wide');
 await p.click('#zoomTheme');assert(await p.locator('#zoomTheme.tgZoom').count());
 await p.click('#cancelTheme');assert.deepEqual(await current(),prior);
 await pick('open',['Vector.cjtheme','North-Flow.cjtheme','Sample.cjtheme']);
 await loaded('Вектор');await p.waitForSelector('[data-theme-key=user3]');
 await p.fill('#findTheme','nosuchtheme');assert(await p.isDisabled('#applyTheme'));
 await p.fill('#findTheme','flow');assert.equal(await p.locator('.tgCard').count(),1);
 await p.click('.tgCard');await loaded('Север • Flow');
 assert.match(await p.textContent('#themeCaption'),/Видео/);
 await p.click('#tgLandscape');await loaded('Север • Flow',true);await p.click('#applyTheme');
 await p.waitForSelector('#themeGallery',{state:'hidden'});assert.deepEqual((await current()).slice(0,2),['Север • Flow','landscape']);
 await p.keyboard.press('Control+z');assert.deepEqual(await current(),prior);
 await p.click('#browse');await p.waitForSelector('#pickTheme:enabled');
 await pick('pickTheme',['Mint.cjtheme']);await loaded('Мята');
 await p.setViewportSize({width:390,height:815});await shot('gallery-mobile');
 assert(await p.evaluate(()=>document.getElementById('themeGallery').scrollWidth<=innerWidth));
 await p.keyboard.press('Escape');
 await p.setViewportSize({width:960,height:620});await p.click('#browse');await p.waitForSelector('#pickTheme:enabled');
 await p.click('[data-theme-key=magma]');await loaded('Магма');await shot('gallery-compact');
 await p.setInputFiles('#themeFiles','Cargo.toml');await p.waitForSelector('#themeMessage.tgError');
 assert.deepEqual(await current(),prior);await p.keyboard.press('Escape');
 assert.deepEqual(errors,[]);console.log('Gallery: paired layouts, file picker, batch, cancel, malformed file and undo passed')
 }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exit(1)})
