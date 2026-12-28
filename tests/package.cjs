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
 const p=await browser.newPage({viewport:{width:1240,height:940},acceptDownloads:true});
 const errors=[];p.on('pageerror',err=>errors.push(err.message));
 await p.goto('file://'+path.resolve('constructor/index.html'));
 const select=async(id,file)=>{
 await p.setInputFiles('#'+id,file);
 await p.waitForFunction(()=>!busy);
 const status=await p.textContent('#status');
 if(await p.locator('#status.bad').count())throw Error(status)
 };
 const save=async file=>{const [dl]=await Promise.all([p.waitForEvent('download',{timeout:6000}),p.click('#save')]);await dl.saveAs(path.join(target,file))};
 assert(await p.isDisabled('#save'));
 await select('portraitFile','themes/north-portrait.cjtheme');
 await select('landscapeFile','themes/north.cjtheme');
 await p.fill('#name','Север • Flow');assert(await p.isChecked('#overlay'));
 await save('static.cjtheme');
 await select('landscapeMovie',path.join(target,'landscape.mp4'));
 await select('portraitMovie',path.join(target,'portrait.mp4'));
 await p.selectOption('#first','portrait');await save('North-Flow.cjtheme');
 await p.click('#reset');await select('landscapeFile',path.join(target,'North-Flow.cjtheme'));
 assert.equal(await p.inputValue('#name'),'Север • Flow');
 assert.equal(await p.inputValue('#first'),'portrait');
 await p.waitForFunction(()=>document.querySelector('#video').currentTime>.08&&!document.querySelector('#labels').hidden);
 await p.screenshot({path:path.join(target,'constructor.png'),fullPage:true});
 await p.selectOption('#first','landscape');await save('again.cjtheme');
 await p.click('#landscapeRemove');await p.click('#portraitRemove');
 await p.click('#portraitDelete');await save('one.cjtheme');
 await p.setViewportSize({width:390,height:820});assert(await p.evaluate(()=>document.body.scrollWidth<=390));
 await p.setInputFiles('#portraitFile','themes/north.cjtheme');await p.waitForFunction(()=>!busy);
 assert(await p.locator('#status.bad').count());
 if(fs.existsSync(path.join(target,'copy.cjtheme'))){
  await select('portraitFile',path.join(target,'copy.cjtheme'));
  assert.equal(await p.inputValue('#first'),'landscape');
  await save('from-windows.cjtheme')
 }
 assert.deepEqual(errors,[]);console.log('Constructor round trip OK')
 }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exit(1)})
