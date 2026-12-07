// Private playback/rendering checks on the authorized staged real-media sample.
import {launchBeta,qaRoot,expect,delay} from './beta-native-utils.mjs';
import {readFileSync,writeFileSync} from 'node:fs';
import {resolve,join,extname} from 'node:path';
import {createHash} from 'node:crypto';
import assert from 'node:assert/strict';
const privateRoot=qaRoot('artifacts/beta-private-validation');const latest=JSON.parse(readFileSync(join(privateRoot,'latest.private.json'),'utf8'));const old=JSON.parse(readFileSync(latest.result,'utf8'));const errors=[];let native;
try{
 const exe=resolve(process.env.LUMINA_TEST_EXE||'artifacts/beta-0.30.0-beta.2/installed-nsis/lumina.exe');native=await launchBeta({exe,profile:old.profile,webview:join(latest.root,'webview'),errors});const{page,invoke}=native;
 await page.getByRole('button',{name:'Inventário de arquivos',exact:true}).click();const contents=(await invoke('list_global_contents',{sourceId:null,after:0,duplicatesOnly:false})).items;
 const chosen=[];for(const ext of ['.jpg','.png','.tif','.cr2','.dng']){const item=contents.find(c=>extname(c.filename).toLowerCase()===ext);if(item)chosen.push(item);}chosen.push(...contents.filter(c=>c.family==='video'));
 const checked=[];
 for(const item of chosen){await page.locator('button.global-content').filter({hasText:item.filename}).first().click();const panel=page.getByRole('region',{name:'Prévia e metadados'});
  if(item.family==='video'){
   const video=panel.getByLabel(`Reproduzir ${item.filename}`);await expect(video).toBeVisible();await expect.poll(()=>video.evaluate(v=>v.readyState>=2&&v.videoWidth>0),{timeout:30000}).toBe(true);await video.evaluate(async v=>{v.muted=true;await v.play();});await expect.poll(()=>video.evaluate(v=>v.currentTime),{timeout:10000}).toBeGreaterThan(.15);await video.evaluate(v=>v.pause());const seek=await video.evaluate(v=>Math.min(2,v.duration/2));await video.evaluate((v,t)=>v.currentTime=t,seek);await expect.poll(()=>video.evaluate(v=>!v.seeking&&v.readyState>=2),{timeout:15000}).toBe(true);await video.evaluate(async v=>{await v.play();});await expect.poll(()=>video.evaluate(v=>v.currentTime),{timeout:10000}).toBeGreaterThan(seek+.15);await video.evaluate(v=>v.pause());checked.push({extension:extname(item.filename).toLowerCase(),family:item.family,decoded:true,play:true,seek:true});
  }else{
   const image=panel.getByRole('img',{name:`Prévia de ${item.filename}`});await expect(image).toBeVisible();await expect.poll(()=>image.evaluate(i=>i.complete&&i.naturalWidth>0),{timeout:20000}).toBe(true);checked.push({extension:extname(item.filename).toLowerCase(),family:item.family,decoded:true});
  }
 }
 assert(checked.some(c=>c.family==='raw'));assert(checked.some(c=>c.family==='video'));await native.quit();native=undefined;
 const manifest=JSON.parse(readFileSync(join(privateRoot,'sample-manifest.private.json'),'utf8'));for(const file of manifest.files){assert.equal(createHash('sha256').update(readFileSync(file.path)).digest('hex'),file.sha256);}
 assert.deepEqual(errors,[]);const result={passed:true,checked:checked.length,checks:checked,originalsUnchanged:true,javascriptErrors:0};writeFileSync(resolve('artifacts/beta-0.30.0-beta.2/real-viewers-summary.json'),JSON.stringify(result,null,2));console.log(JSON.stringify(result));
}catch(error){writeFileSync(join(latest.root,'viewers-failure.private.json'),JSON.stringify({error:String(error),errors},null,2));throw error;}finally{await native?.kill();}
