// Real Tauri/SQLite/WebView2; only synthetic PNG/Takeout fixtures, no Google account.
import {chromium,expect} from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';
import {spawn,spawnSync} from 'node:child_process';
import {createServer} from 'node:net';
import {createHash,randomUUID} from 'node:crypto';
import {mkdirSync,writeFileSync,readFileSync} from 'node:fs';
import {resolve,join,dirname} from 'node:path';
import {deflateSync} from 'node:zlib';
import {setTimeout as delay} from 'node:timers/promises';
import assert from 'node:assert/strict';
import {exercisePlaces,exerciseVisualEvidence} from './smoke-places-evidence.mjs';
import {exerciseVersionOrganizationAndBursts} from './smoke-version-organization-bursts.mjs';
import {exerciseVideoAndBackups} from './smoke-video-backups.mjs';

const root=resolve(`artifacts/curation-merge/${Date.now()}-${randomUUID()}`);
const profile=join(root,'profile'),sourcePath=join(root,'source'),archive=join(root,'archive'),recovered=join(root,'recovered');
for(const p of [sourcePath,archive,recovered])mkdirSync(p,{recursive:true});
function crc(bytes){let v=0xffffffff;for(const b of bytes){v^=b;for(let k=0;k<8;k++)v=(v>>>1)^((v&1)?0xedb88320:0);}return (v^0xffffffff)>>>0;}
function chunk(name,data){const body=Buffer.concat([Buffer.from(name),data]),out=Buffer.alloc(body.length+8);out.writeUInt32BE(data.length);body.copy(out,4);out.writeUInt32BE(crc(body),out.length-4);return out;}
function png(width,height){
 const header=Buffer.alloc(13);header.writeUInt32BE(width);header.writeUInt32BE(height,4);header[8]=8;header[9]=2;
 const pixels=Buffer.alloc((width*3+1)*height);
 for(let y=0;y<height;y++)for(let x=0;x<width;x++){const p=y*(width*3+1)+1+x*3;pixels[p]=Math.round(x/width*255);pixels[p+1]=Math.round(y/height*255);pixels[p+2]=100;}
 return Buffer.concat([Buffer.from('89504e470d0a1a0a','hex'),chunk('IHDR',header),chunk('IDAT',deflateSync(pixels)),chunk('IEND',Buffer.alloc(0))]);
}
writeFileSync(join(sourcePath,'reduced.png'),png(100,75));writeFileSync(join(sourcePath,'original.png'),png(400,300));
const hashes=()=>['reduced.png','original.png','reduced.png.supplemental-metadata.json'].map(n=>[n,createHash('sha256').update(readFileSync(join(sourcePath,n))).digest('hex')]);
writeFileSync(join(sourcePath,'reduced.png.supplemental-metadata.json'),JSON.stringify({title:'reduced.png',photoTakenTime:{timestamp:'1704196800'},geoData:{latitude:-23.5,longitude:-46.6}}));
const before=hashes(),errors=[],audits=[];let app,browser,page;
const freePort=()=>new Promise((done,fail)=>{const server=createServer();server.once('error',fail);server.listen(0,'127.0.0.1',()=>{const port=server.address().port;server.close(e=>e?fail(e):done(port));});});
async function launch(){
 const port=await freePort(),exe=resolve(process.env.LUMINA_TEST_EXE||'src-tauri/target/debug/lumina.exe');
 app=spawn(exe,[],{cwd:dirname(exe),windowsHide:true,env:{...process.env,LUMINA_DATA_DIR:profile,WEBVIEW2_USER_DATA_FOLDER:join(root,'webview'),WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:`--remote-debugging-port=${port}`}});
 app.on('error',e=>errors.push(String(e)));
 browser=undefined;
 for(let i=0;i<100;i++){try{browser=await chromium.connectOverCDP(`http://127.0.0.1:${port}`,{timeout:500});break;}catch{if(app.exitCode!=null)throw Error(`App exit ${app.exitCode}`);await delay(200);}}
 assert(browser);const context=browser.contexts()[0];page=context.pages()[0]||await context.waitForEvent('page');page.on('pageerror',e=>errors.push(String(e)));await page.setViewportSize({width:1400,height:1050});await page.waitForFunction(()=>typeof window.__TAURI_INTERNALS__?.invoke==='function',null,{timeout:30000});
}
const invoke=(command,args)=>page.evaluate(({command,args})=>window.__TAURI_INTERNALS__.invoke(command,args),{command,args});
async function quit(){const closed=new Promise(done=>app.once('exit',done));await invoke('quit_desktop').catch(()=>{});let timer;try{await Promise.race([closed,new Promise((_,reject)=>{timer=setTimeout(()=>reject(Error('App did not exit')),60000);})]);}finally{clearTimeout(timer);}await browser.close().catch(()=>{});browser=undefined;}
async function audit(label){for(const theme of ['claro','escuro']){
 // The modal intentionally hides the application's other controls.
 await page.evaluate(theme=>{const value=theme==='claro'?'light':'dark';document.documentElement.dataset.theme=value;document.documentElement.style.colorScheme=value;localStorage.setItem('lumina-theme',value);},theme);
 const result=await new AxeBuilder({page}).withTags(['wcag2a','wcag2aa','wcag21aa']).analyze();audits.push({label,theme,violations:result.violations.map(v=>({id:v.id,nodes:v.nodes.map(n=>n.target)}))});assert.equal(result.violations.length,0,JSON.stringify(audits.at(-1)));
 await page.screenshot({path:join(root,`${label}-${theme}.png`),fullPage:true});
}}
try{
 await launch();await page.getByRole('button',{name:'Começar pelas fontes'}).click();await page.getByRole('button',{name:'Criar catálogo local'}).click();
 const source=await invoke('register_global_source',{path:sourcePath,name:'Synthetic card'});await invoke('start_global_inventory',{sourceId:source,resumeId:null});
 await expect.poll(async()=>(await invoke('list_global_sources'))[0]?.run?.state,{timeout:30000}).toBe('completed');
 const contents=(await invoke('list_global_contents',{sourceId:source,after:0,duplicatesOnly:false})).items;
 const old=contents.find(c=>c.filename==='reduced.png'),fresh=contents.find(c=>c.filename==='original.png');assert(old&&fresh);
 let r=await invoke('global_review',{contentId:old.id,after:0,otherId:null});await invoke('change_global_review',{change:{expectedRevision:r.revision,contentId:old.id,otherId:fresh.id,relation:'linked'}});
 await page.reload();await page.getByRole('button',{name:'Inventário de arquivos',exact:true}).click();
 await page.locator('button.global-content').filter({hasText:old.filename}).click();await page.getByRole('button',{name:'Escolher outro arquivo para comparar'}).click();await page.locator('button.global-content').filter({hasText:fresh.filename}).click();
 const dialog=page.getByRole('dialog',{name:'Comparar versões'});await expect(dialog).toBeVisible();
 await dialog.getByText('Reunir metadados entre estas versões',{exact:true}).click();
 const merge=dialog.getByRole('region',{name:'Reunir metadados das versões'});await expect(merge.getByLabel('Localização (GPS)')).toBeChecked();
 await expect(merge.getByLabel('Data de captura')).toBeChecked();await audit('metadata-merge');
 await merge.getByRole('button',{name:'Aplicar campos selecionados no catálogo'}).click();
 await expect.poll(async()=>(await invoke('global_metadata_state',{contentId:fresh.id})).overrides.some(o=>o.field==='reconciled')).toBe(true);
 const merged=await invoke('prepare_global_preview',{contentId:fresh.id});assert(merged.inspection.fields.some(f=>f.key==='latitude'&&f.value===-23.5&&f.source.includes(`#${old.id}`)));
 // A separate metadata command can undo without touching the original bytes.
 let state=await invoke('global_metadata_state',{contentId:fresh.id});await invoke('undo_global_metadata_merge',{target:fresh.id,expectedRevision:state.revision});
 assert(!(await invoke('prepare_global_preview',{contentId:fresh.id})).inspection.fields.some(f=>f.key==='latitude'));
 await dialog.getByRole('button',{name:'Fechar comparação',exact:true}).click();
 await page.getByRole('button',{name:'Revisar capturas',exact:true}).click();await page.getByRole('button',{name:'Sugestões e aprovação em lote',exact:true}).click();
 const queue=page.getByRole('region',{name:'Sugestões explicadas'});await expect(queue.getByRole('article').getByText('Mais resolução disponível',{exact:true})).toBeVisible();
 // Reconcile again through the backend so the central candidate keeps the
 // trustworthy Takeout date and GPS when the lower-resolution version retires.
 let proposal=await invoke('global_metadata_merge_proposal',{target:fresh.id,donor:old.id});await invoke('merge_global_metadata',{change:{expectedRevision:proposal.revision,target:fresh.id,donor:old.id,fields:proposal.fields.filter(f=>f.suggested).map(f=>f.key),signature:proposal.signature}});
 await page.reload();await page.getByRole('button',{name:'Sugestões e aprovação em lote',exact:true}).click();
 await queue.getByLabel('Selecionar propostas disponíveis nesta página').check();await queue.getByRole('button',{name:'Conferir 1 proposta(s)'}).click();
 let batch=page.getByRole('dialog',{name:'Conferir propostas do lote'});await expect(batch).toContainText('preservar 1 versão(ões) pendente(s)');await audit('curation-preserve-preview');
 await batch.getByRole('button',{name:'Aprovar propostas do lote'}).click();
 await expect.poll(async()=>(await invoke('global_review',{contentId:fresh.id,after:0,otherId:null})).decision).toBe('preserve');assert.equal((await invoke('global_review',{contentId:old.id,after:0,otherId:null})).decision,'pending');
 await invoke('register_global_archive',{path:archive,name:'Synthetic primary'});const plan=await invoke('create_global_plan',{sourceId:source});
 await expect.poll(async()=>(await invoke('list_global_plans',{sourceId:source})).find(p=>p.id===plan)?.state,{timeout:30000}).toBe('ready');
 await invoke('start_global_plan',{id:plan,approve:true});await expect.poll(async()=>(await invoke('list_global_plans',{sourceId:source})).find(p=>p.id===plan)?.state,{timeout:30000}).toBe('completed');
 await page.reload();await page.getByRole('button',{name:'Sugestões e aprovação em lote',exact:true}).click();
 await expect(queue.getByText('Proposta: substituir a versão atual no catálogo',{exact:true})).toBeVisible();await audit('curation-replacement-queue');
 await page.setViewportSize({width:780,height:1050});assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));await page.screenshot({path:join(root,'curation-queue-780.png'),fullPage:true});await page.setViewportSize({width:1400,height:1050});
 await queue.getByLabel('Selecionar propostas disponíveis nesta página').check();await queue.getByRole('button',{name:'Conferir 1 proposta(s)'}).click();
 batch=page.getByRole('dialog',{name:'Conferir propostas do lote'});const approve=batch.getByRole('button',{name:'Aprovar propostas do lote'});await expect(approve).toBeDisabled();
 await expect(batch).toContainText(`${fresh.filename} permanece preservado e será a capa`);
 await audit('curation-replacement-preview');await page.setViewportSize({width:780,height:1050});assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));await page.screenshot({path:join(root,'curation-780.png'),fullPage:true});await page.setViewportSize({width:1400,height:1050});
 await batch.getByLabel(`Conferi conteúdo, recorte e tratamento de ${old.filename}; aprovo esta substituição.`).check();await approve.click();
 await expect.poll(async()=>(await invoke('global_review',{contentId:old.id,after:0,otherId:null})).decision).toBe('exclude');
 r=await invoke('global_review',{contentId:old.id,after:0,otherId:null});await invoke('undo_global_review',{contentId:fresh.id,expectedRevision:r.revision});
 assert.equal((await invoke('global_review',{contentId:old.id,after:0,otherId:null})).decision,'pending');assert.equal((await invoke('global_review',{contentId:fresh.id,after:0,otherId:null})).decision,'preserve');
 await exercisePlaces({page,invoke,root,audit});
 await exerciseVisualEvidence({page,invoke,root,audit});
 await exerciseVideoAndBackups({page,invoke,root,audit});
 await exerciseVersionOrganizationAndBursts({page,invoke,root,audit});
 const backup=await invoke('create_global_catalog_backup',{destination:null});assert(backup.path);
 const readable=readFileSync(join(backup.path,'organization.ndjson'),'utf8');assert(readable.includes('reconciled'));assert(readable.includes('curation_batch'));assert(readable.includes('donorSha256'));
 assert.deepEqual(hashes(),before);assert.deepEqual(errors,[]);
 await quit();const result={passed:true,realNativeBridge:true,syntheticMedia:true,metadataComplementAndProvenance:true,metadataUndo:true,reasonQueues:true,stagedPreservation:true,physicalCopyVerified:true,visualConfirmationRequired:true,batchReplacementAndUndo:true,localMapAndPeriodFilters:true,persistentGeographicCollection:true,cropAndColorBlockReplacement:true,temporalVideoAndAudioEvidence:true,resumableVideoAnalysis:true,automaticCatalogBackupTimer:true,versionOrganization:true,fractionalBurstCorrections:true,sourcesUnchanged:true,cloudOperations:0,errors,audits};
 writeFileSync(join(root,'result.json'),JSON.stringify(result,null,2));console.log(JSON.stringify({passed:true,result:join(root,'result.json')}));
}catch(error){await page?.screenshot({path:join(root,'failure.png'),fullPage:true}).catch(()=>{});writeFileSync(join(root,'failure.json'),JSON.stringify({error:String(error),errors,audits},null,2));throw error;}finally{await browser?.close().catch(()=>{});app?.kill();}
