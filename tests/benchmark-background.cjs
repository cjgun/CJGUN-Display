// Only run on the trusted source tree. No DOM, disk writes, web requests or GPU.
const fs=require('node:fs'),path=require('node:path'),os=require('node:os');
const src=name=>fs.readFileSync(path.join(__dirname,'..','constructor',name+'.js'),'utf8');
const run=new Function('self',src('field')+src('generator').split('(function setupGenerator()')[0]+';backgroundWorker(fieldWeights)');
let result;
const worker={postMessage:r=>{result=r}};
run(worker);
console.log(os.cpus()[0].model,process.version);
for(const style of ['silk','nebula','prism','contour','dots','ribbon']){
 const log=[];
 for(let i=0;i<4;i++){
  const data={style,seed:413+i,scale:92,power:91,shade:56,colors:[[4,9,17],[0,230,255],[112,85,255]],width:480,height:1920};
  worker.onmessage({data});
  if(result.error||result.pixels.length!==480*1920*4)throw Error('wrong output');
  log.push(Math.round(result.ms))
 }
 console.log(style,log.join(','),'ms')
}
