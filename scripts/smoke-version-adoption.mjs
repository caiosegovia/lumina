// Real Tauri/SQLite/WebView2. Recovery history is seeded in an isolated stopped
// profile; this is not an end-to-end Google Drive account test.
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

const root=resolve(`artifacts/version-adoption/${Date.now()}-${randomUUID()}`);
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
const hashes=()=>['reduced.png','original.png'].map(n=>[n,createHash('sha256').update(readFileSync(join(sourcePath,n))).digest('hex')]);
const before=hashes(),errors=[],audits=[];let app,browser,page;
const freePort=()=>new Promise((done,fail)=>{const server=createServer();server.once('error',fail);server.listen(0,'127.0.0.1',()=>{const port=server.address().port;server.close(e=>e?fail(e):done(port));});});
async function launch(){
 const port=await freePort(),exe=resolve('src-tauri/target/debug/lumina.exe');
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
 await page.evaluate(theme=>{document.documentElement.dataset.theme=theme==='claro'?'light':'dark';localStorage.setItem('lumina-theme',theme==='claro'?'light':'dark');},theme);
 const result=await new AxeBuilder({page}).withTags(['wcag2a','wcag2aa','wcag21aa']).analyze();audits.push({label,theme,violations:result.violations.map(v=>({id:v.id,nodes:v.nodes.map(n=>n.target)}))});assert.equal(result.violations.length,0,JSON.stringify(audits.at(-1)));
 await page.screenshot({path:join(root,`${label}-${theme}.png`),fullPage:true});
}}
try{
 await launch();await page.getByRole('button',{name:'Começar pelas fontes'}).click();await page.getByRole('button',{name:'Criar catálogo local'}).click();
 const source=await invoke('register_global_source',{path:sourcePath,name:'Synthetic card'});await invoke('start_global_inventory',{sourceId:source,resumeId:null});
 await expect.poll(async()=>(await invoke('list_global_sources'))[0]?.run?.state,{timeout:30000}).toBe('completed');
 const contents=(await invoke('list_global_contents',{sourceId:source,after:0,duplicatesOnly:false})).items;
 const old=contents.find(c=>c.filename==='reduced.png'),fresh=contents.find(c=>c.filename==='original.png');assert(old&&fresh);
 for(const c of contents){await invoke('prepare_global_preview',{contentId:c.id});const r=await invoke('global_review',{contentId:c.id,after:0,otherId:null});await invoke('change_global_review',{change:{expectedRevision:r.revision,contentId:c.id,decision:'preserve'}});}
 let r=await invoke('global_review',{contentId:old.id,after:0,otherId:null});await invoke('change_global_review',{change:{expectedRevision:r.revision,contentId:old.id,otherId:fresh.id,relation:'linked'}});
 const early=await invoke('global_version_proposal',{left:old.id,right:fresh.id});assert.equal(early.canReplace,false);assert.equal(early.preferred,fresh.id);
 await invoke('register_global_archive',{path:archive,name:'Old primary'});const plan=await invoke('create_global_plan',{sourceId:source});
 await expect.poll(async()=>(await invoke('list_global_plans',{sourceId:source})).find(p=>p.id===plan)?.state,{timeout:30000}).toBe('ready');
 await invoke('start_global_plan',{id:plan,approve:true});await expect.poll(async()=>(await invoke('list_global_plans',{sourceId:source})).find(p=>p.id===plan)?.state,{timeout:30000}).toBe('completed');
 await page.reload();await page.getByRole('button',{name:'Inventário de arquivos',exact:true}).click();
 await page.locator('button.global-content').filter({hasText:old.filename}).click();
 await page.getByRole('button',{name:'Escolher outro arquivo para comparar'}).click();await page.locator('button.global-content').filter({hasText:fresh.filename}).click();
 const comparison=page.getByRole('dialog',{name:'Comparar versões'});await expect(comparison).toBeVisible();
 const replace=comparison.getByRole('button',{name:'Substituir versão atual no catálogo'});await expect(replace).toBeDisabled();
 await audit('version-proposal');await page.setViewportSize({width:780,height:1050});assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));await page.screenshot({path:join(root,'version-proposal-780.png'),fullPage:true});await page.setViewportSize({width:1400,height:1050});
 await comparison.getByLabel('Conferi que as duas versões mantêm o mesmo conteúdo, recorte e tratamento.').check();await replace.click();
 await expect.poll(async()=>(await invoke('global_review',{contentId:old.id,after:0,otherId:null})).decision).toBe('exclude');
 r=await invoke('global_review',{contentId:old.id,after:0,otherId:null});await invoke('undo_global_review',{contentId:fresh.id,expectedRevision:r.revision});
 assert.equal((await invoke('global_review',{contentId:old.id,after:0,otherId:null})).decision,'preserve');
 // Close the native process before seeding a historical completed recovery.
 await quit();
 const database=join(profile,'Lumina/global-catalog/catalog.sqlite');assert(database.startsWith(root));
 const seeded=spawnSync('python',['-c',`
import sqlite3,sys,pathlib,shutil,json,uuid,hashlib
db,destination=sys.argv[1:]
c=sqlite3.connect(db);c.execute('PRAGMA foreign_keys=ON')
volume=c.execute('SELECT volume_id FROM archive_volumes').fetchone()[0]
c.execute("INSERT INTO recovery_runs(id,account_id,destination,volume_id,filter_json,state,phase,created_at,approved_at)VALUES('synthetic-recovery','no-google-account',?,?,'{}','completed','downloading','2026-11-22T12:00:00Z','now')",(destination,volume))
files=[];previous=[]
for content,relative,primary in c.execute('SELECT f.content_id,f.relative_path,v.path FROM archive_files f JOIN archive_volumes v ON v.id=f.volume_id').fetchall():
 original=pathlib.Path(primary)/relative;output=pathlib.Path(destination)/relative;output.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(original,output)
 size=output.stat().st_size
 c.execute("INSERT INTO recovery_items(run_id,content_id,remote_id,remote_path,remote_version,relative_path,state,received)VALUES('synthetic-recovery',?,? ,?,'1',?,'verified',?)",(content,str(uuid.uuid4()),relative,relative,size))
 files.append(str(output))
 previous.append({'path':str(original),'sha256':hashlib.sha256(original.read_bytes()).hexdigest()})
c.execute("UPDATE archive_volumes SET volume_id='synthetic-offline-old-volume'")
c.commit();c.close();print(json.dumps({'files':files,'previous':previous}))
`,database,recovered],{encoding:'utf8',windowsHide:true});assert.equal(seeded.status,0,seeded.stderr);const seed=JSON.parse(seeded.stdout),outputs=seed.files;const saved=readFileSync(outputs[0]);
 await launch();await page.getByRole('button',{name:'Proteção e catálogo',exact:true}).click();const history=page.getByRole('region',{name:'Recuperações concluídas'});await expect(history).toBeVisible();
 await history.getByLabel('Nome do novo disco do acervo').fill('Restored primary');await history.getByRole('button',{name:'Preparar adoção do acervo'}).click();
 const adopt=history.getByRole('button',{name:'Aprovar e adotar acervo'});await expect(adopt).toBeDisabled();await audit('adoption-ready');
 writeFileSync(outputs[0],Buffer.from('changed fixture'));
 await history.getByLabel('Conferi os locais e autorizo usar estes arquivos como acervo principal.').check();await adopt.click();
 await expect.poll(async()=>(await invoke('list_global_adoptions',{recovery:'synthetic-recovery'}))[0]?.state,{timeout:30000}).toBe('incomplete');
 await expect(history.getByText(/Nenhum local do acervo foi alterado/)).toBeVisible();
 writeFileSync(outputs[0],saved);await history.getByRole('button',{name:'Conferir novamente e retomar adoção'}).click();
 await expect.poll(async()=>(await invoke('list_global_adoptions',{recovery:'synthetic-recovery'}))[0]?.state,{timeout:30000}).toBe('completed');
 await expect(history.getByText(/A Biblioteca já usa os arquivos recuperados/)).toBeVisible();await audit('adoption-completed');
 const adopted=(await invoke('list_global_adoptions',{recovery:'synthetic-recovery'}))[0];assert.equal(adopted.checked,2);assert.equal(adopted.replacing,2);
 await page.setViewportSize({width:780,height:1050});assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
 await page.setViewportSize({width:1400,height:1050});
 const integrity=page.getByRole('region',{name:'Integridade do acervo'});
 await integrity.getByRole('button',{name:'Conferir acervo agora',exact:true}).click();
 await expect.poll(async()=>(await invoke('global_maintenance_status')).runs[0]?.state,{timeout:30000}).toBe('completed');
 let maintenance=await invoke('global_maintenance_status');assert.equal(maintenance.runs[0].verified,2);assert.equal(maintenance.runs[0].remoteVerified,0);
 await audit('integrity-completed');
 writeFileSync(outputs[0],Buffer.from('changed fixture'));
 await integrity.getByRole('button',{name:'Conferir acervo agora',exact:true}).click();
 await expect.poll(async()=>(await invoke('global_maintenance_status')).runs[0]?.state,{timeout:30000}).toBe('incomplete');
 maintenance=await invoke('global_maintenance_status');assert.equal(maintenance.runs[0].unavailable,1);assert.equal(maintenance.runs[0].verified,1);
 writeFileSync(outputs[0],saved);await integrity.getByRole('button',{name:'Retomar e conferir novamente'}).click();
 await expect.poll(async()=>(await invoke('global_maintenance_status')).runs[0]?.state,{timeout:30000}).toBe('completed');
 await integrity.getByLabel('Incluir a conferência das cópias do Drive').check();
 await integrity.getByRole('button',{name:'Conferir acervo agora e incluir Drive',exact:true}).click();
 await expect.poll(async()=>(await invoke('global_maintenance_status')).runs[0]?.state,{timeout:30000}).toBe('incomplete');
 maintenance=await invoke('global_maintenance_status');assert.equal(maintenance.runs[0].verified,2);assert.equal(maintenance.runs[0].remotePending,2);assert.equal(maintenance.runs[0].remoteVerified,0);
 await audit('integrity-cloud-pending');
 const notices=page.locator('details.task-notices');await notices.locator('summary').click();await expect(notices.getByText('Integridade do acervo',{exact:true}).first()).toBeVisible();
 const feed=await invoke('global_task_notices',{before:0});assert(feed.unread>0);await expect(notices.locator('summary')).toContainText(`${feed.unread} não vistos`);await notices.getByRole('button',{name:'Marcar estes avisos e os anteriores como vistos'}).click();
 await expect.poll(async()=>(await invoke('global_task_notices',{before:0})).unread).toBe(0);
 await audit('task-notices');
 // Complete a fresh local selection, then age only this isolated profile's
 // receipts while stopped. The real desktop scheduler must pick up the due work.
 const local=await invoke('start_global_integrity',{remote:false});await expect.poll(async()=>(await invoke('global_maintenance_status')).runs.find(r=>r.id===local)?.state,{timeout:30000}).toBe('completed');
 await quit();
 const aged=spawnSync('python',['-c',"import sqlite3,sys;c=sqlite3.connect(sys.argv[1]);c.execute(\"UPDATE maintenance_settings SET enabled=1,interval_days=7,remote=0,notifications=0,next_attempt=NULL\");c.execute(\"UPDATE integrity_receipts SET checked_at='2000-01-01T00:00:00Z'\");c.execute(\"UPDATE archive_files SET verified_at='2000-01-01T00:00:00Z'\");c.commit();c.close()",database],{encoding:'utf8',windowsHide:true});assert.equal(aged.status,0,aged.stderr);
 await launch();console.log('Waiting for the real desktop maintenance scheduler');
 await expect.poll(async()=>{const runs=(await invoke('global_maintenance_status')).runs;return runs[0]?.automatic&&runs[0]?.state==='completed';},{timeout:65000,intervals:[500,1000,2000]}).toBe(true);
 maintenance=await invoke('global_maintenance_status');assert.equal(maintenance.runs[0].verified,2);assert.equal(maintenance.runs[0].remote,false);
 await page.getByRole('button',{name:'Proteção e catálogo',exact:true}).click();await audit('integrity-automatic');
 await page.setViewportSize({width:780,height:1050});assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));await page.screenshot({path:join(root,'integrity-780.png'),fullPage:true});
 assert.deepEqual(hashes(),before);assert.deepEqual(errors,[]);
 for(const previous of seed.previous)assert.equal(createHash('sha256').update(readFileSync(previous.path)).digest('hex'),previous.sha256);
 await invoke('create_global_catalog_backup',{destination:null});
 const result={passed:true,realNativeBridge:true,versionAttributes:true,replacementAndUndo:true,primaryRequiredBeforeReplacement:true,syntheticRecoveryHistory:true,adoptionWithoutGoogleLogin:true,failedAdoptionKeepsPreviousPrimary:true,retryRechecksAndAdopts:true,integrityLocalReadOnly:true,integrityFailureAndRetry:true,cloudPendingNotVerified:true,durableTaskNotices:true,realPeriodicScheduler:true,osNotificationDeliveryNotAsserted:true,oldFilesPreserved:true,sourcesUnchanged:true,cloudOperations:0,errors,audits};
 writeFileSync(join(root,'result.json'),JSON.stringify(result,null,2));console.log(JSON.stringify({passed:true,result:join(root,'result.json')}));
}catch(error){await page?.screenshot({path:join(root,'failure.png'),fullPage:true}).catch(()=>{});writeFileSync(join(root,'failure.json'),JSON.stringify({error:String(error),errors,audits},null,2));throw error;}finally{await browser?.close().catch(()=>{});app?.kill();}
