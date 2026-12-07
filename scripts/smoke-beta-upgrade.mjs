// Actual installed beta. Profiles and source media are exclusively owned by QA.
import {launchBeta,qaRoot,expect,delay} from './beta-native-utils.mjs';
import {mkdirSync,readFileSync,writeFileSync,copyFileSync,existsSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {resolve,join} from 'node:path';
import {deflateSync} from 'node:zlib';
import assert from 'node:assert/strict';
const phase=process.argv[2];assert(['baseline','updated','reinstalled','msi'].includes(phase));
const root=qaRoot(process.env.LUMINA_BETA_QA_ROOT||'artifacts/beta-0.30.0-beta.2'),profile=join(root,'profile-upgrade'),source=join(root,'upgrade-source');
const exe=resolve(process.env.LUMINA_TEST_EXE||join(root,phase==='msi'?'installed-msi':'installed-nsis','lumina.exe'));
const errors=[];let native;
function crc(bytes){let v=0xffffffff;for(const b of bytes){v^=b;for(let k=0;k<8;k++)v=(v>>>1)^((v&1)?0xedb88320:0);}return(v^0xffffffff)>>>0;}
function chunk(name,data){const body=Buffer.concat([Buffer.from(name),data]),out=Buffer.alloc(body.length+8);out.writeUInt32BE(data.length);body.copy(out,4);out.writeUInt32BE(crc(body),out.length-4);return out;}
function png(offset){const width=64,height=48,header=Buffer.alloc(13);header.writeUInt32BE(width);header.writeUInt32BE(height,4);header[8]=8;header[9]=2;const pixels=Buffer.alloc((width*3+1)*height);for(let y=0;y<height;y++)for(let x=0;x<width;x++){const i=y*(width*3+1)+1+x*3;pixels[i]=(x*4+offset)%256;pixels[i+1]=y*5;pixels[i+2]=offset;}return Buffer.concat([Buffer.from('89504e470d0a1a0a','hex'),chunk('IHDR',header),chunk('IDAT',deflateSync(pixels)),chunk('IEND',Buffer.alloc(0))]);}
const fingerprints=()=>['before.png','other.png','copy.png'].map(name=>[name,createHash('sha256').update(readFileSync(join(source,name))).digest('hex')]);
try{
 if(phase==='baseline'){mkdirSync(source,{recursive:true});writeFileSync(join(source,'before.png'),png(20));writeFileSync(join(source,'other.png'),png(100));copyFileSync(join(source,'before.png'),join(source,'copy.png'));}
 native=await launchBeta({exe,profile,webview:join(root,'upgrade-webview'),errors});const {page,invoke}=native;
 if(phase==='baseline'){
  if(!await invoke('get_library'))await invoke('create_library',{name:'QA beta upgrade',masterPath:join(root,'upgrade-master'),backupPath:join(root,'upgrade-replica')});
  const summary=await invoke('analyze_source',{sourcePath:source,sourceName:'Synthetic beta upgrade'});assert.equal(summary.discovered,3);assert.equal(summary.invalid,0);await invoke('consolidate_import',{jobId:summary.jobId});
  const gallery=await invoke('search_gallery',{request:{filters:{query:''},limit:50}});assert.equal(gallery.assets.length,2);const first=gallery.assets.find(a=>a.filename==='before.png')||gallery.assets[0];
  await invoke('update_user_state',{request:{assetIds:[first.id],favorite:true}});await invoke('apply_tag',{assetIds:[first.id],tagName:'qa-upgrade-preserved'});
  const assets=(await invoke('search_gallery',{request:{filters:{query:''},limit:50}})).assets;assert(assets.find(a=>a.id===first.id).favorite);
  writeFileSync(join(root,'baseline-catalog.json'),JSON.stringify({assets:assets.map(a=>({id:a.id,hash:a.hash,filename:a.filename,favorite:a.favorite,tags:a.tags,masterPath:a.masterPath})),sourceHashes:fingerprints(),version:'0.30.0-beta.1'},null,2));
  await page.reload();await page.getByRole('button',{name:'Biblioteca',exact:true}).click();await page.screenshot({path:join(root,'baseline-installed.png'),fullPage:true});await native.kill();native=undefined;
 }else{
  const baseline=JSON.parse(readFileSync(join(root,'baseline-catalog.json'),'utf8'));
  if(phase==='updated'){
   await invoke('create_global_catalog');const tag=await invoke('save_global_tag',{name:'qa-after-install',parentId:null,id:null});const backup=await invoke('create_global_catalog_backup',{destination:null});assert(backup.path);
   writeFileSync(join(root,'updated-catalog.json'),JSON.stringify({tag,backup:backup.path},null,2));
  }else{
   const updated=JSON.parse(readFileSync(join(root,'updated-catalog.json'),'utf8'));const options=await invoke('global_library_options');assert(options.tags.some(t=>t.id===updated.tag&&t.name==='qa-after-install'));assert((await invoke('verify_global_catalog_backup',{path:updated.backup})).schema===16);
  }
  await page.reload();await expect(page.getByLabel('Versão do aplicativo')).toContainText('0.30.0-beta.2');await page.screenshot({path:join(root,`${phase}-installed.png`),fullPage:true});
  assert.deepEqual(fingerprints(),baseline.sourceHashes);await native.quit();native=undefined;
  // Configuring the new global catalog deliberately stops opening the legacy
  // library implicitly. Reopen that library through a separate QA profile.
  const legacyProfile=join(root,'profile-legacy-reopen');mkdirSync(join(legacyProfile,'Lumina'),{recursive:true});copyFileSync(join(profile,'Lumina/library.json'),join(legacyProfile,'Lumina/library.json'));
  native=await launchBeta({exe,profile:legacyProfile,webview:join(root,'legacy-reopen-webview'),errors});
  const gallery=await native.invoke('search_gallery',{request:{filters:{query:''},limit:50}});assert.equal(gallery.assets.length,baseline.assets.length);
  for(const expected of baseline.assets){const actual=gallery.assets.find(a=>a.id===expected.id);assert(actual);assert.equal(actual.hash,expected.hash);assert.equal(actual.favorite,expected.favorite);assert(expected.tags.every(t=>actual.tags.includes(t)));assert.equal(actual.masterPath,expected.masterPath);}
  await native.quit();native=undefined;
 }
 assert.deepEqual(errors,[]);writeFileSync(join(root,'installation',`${phase}-catalog.json`),JSON.stringify({passed:true,phase,legacyCatalogPreserved:true,sourceFilesUnchanged:true,globalCatalogPreserved:phase==='reinstalled'||phase==='msi',javascriptErrors:0},null,2));console.log(JSON.stringify({passed:true,phase}));
}catch(error){await native?.page.screenshot({path:join(root,`${phase}-failure.png`),fullPage:true}).catch(()=>{});writeFileSync(join(root,'installation',`${phase}-failure.json`),JSON.stringify({error:String(error),errors},null,2));throw error;}finally{await native?.kill();}
