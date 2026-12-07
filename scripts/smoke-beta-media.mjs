// Private real-media QA. Never copy its profiles, screenshots or manifests into a release.
import {launchBeta,qaRoot,expect,delay} from './beta-native-utils.mjs';
import {readFileSync,writeFileSync,mkdirSync,renameSync,existsSync,realpathSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {join,resolve,relative,isAbsolute,dirname} from 'node:path';
import {spawnSync} from 'node:child_process';
import assert from 'node:assert/strict';
const privateRoot=qaRoot('artifacts/beta-private-validation'),root=qaRoot(join(privateRoot,`run-${Date.now()}`)),manifest=JSON.parse(readFileSync(join(privateRoot,'sample-manifest.private.json'),'utf8'));
const sourcePath=resolve(privateRoot,'sample'),offlinePath=resolve(privateRoot,'sample-offline');
for(const path of [sourcePath,offlinePath]){const within=relative(privateRoot,path);assert(within&&!within.startsWith('..')&&!isAbsolute(within));}assert(!existsSync(offlinePath));
const exe=resolve(process.env.LUMINA_TEST_EXE||'artifacts/beta-0.30.0-beta.2/installed-nsis/lumina.exe'),profile=join(root,'profile');
const fingerprint=path=>createHash('sha256').update(readFileSync(path)).digest('hex');
for(const file of manifest.files){assert.equal(fingerprint(file.path),file.sha256);assert.equal(fingerprint(file.copy),file.sha256);assert(realpathSync(file.copy).startsWith(realpathSync(sourcePath)));}
const errors=[];let native,moved=false;
async function launch(){native=await launchBeta({exe,profile,webview:join(root,'webview'),errors});return native;}
async function until(check,label,timeout=300000){const end=Date.now()+timeout;while(Date.now()<end){const value=await check();if(value)return value;await delay(500);}throw Error(`Timeout: ${label}`);}
const readJson=path=>JSON.parse(readFileSync(path,'utf8'));
try{
 let {page,invoke}=await launch();await page.getByRole('button',{name:'Começar pelas fontes',exact:true}).click();await page.getByRole('button',{name:'Criar catálogo local',exact:true}).click();await expect(page.getByLabel('Versão do aplicativo')).toContainText('0.30.0-beta.2');
 await invoke('set_global_work_settings',{settings:{resourceProfile:'economy'}});
 await invoke('set_global_maintenance',{settings:{enabled:false,intervalDays:30,remote:false,notifications:true}});
 const sourceId=await invoke('register_global_source',{path:sourcePath,name:'Amostra real QA'});const run=await invoke('start_global_inventory',{sourceId,resumeId:null});await invoke('pause_global_inventory',{id:run});
 await until(async()=>(await invoke('list_global_sources')).find(s=>s.id===sourceId)?.run?.state==='paused','pause inventory');await native.quit();native=undefined;
 ({page,invoke}=await launch());let state=(await invoke('list_global_sources')).find(s=>s.id===sourceId).run;assert.equal(state.id,run);assert.equal(state.state,'paused');assert.equal((await invoke('desktop_status')).working,false);
 await invoke('start_global_inventory',{sourceId,resumeId:run});await invoke('hide_desktop');
 await until(async()=>(await invoke('desktop_status')).sleepPrevented,'sleep prevention',15000);
 await until(async()=>{const r=(await invoke('list_global_sources')).find(s=>s.id===sourceId).run;assert(!['incomplete','failed','error'].includes(r.state),JSON.stringify(r));return r.state==='completed';},'real inventory');
 await delay(12000);
 const config=readJson(join(profile,'Lumina/global-catalog/catalog.json'));
 const check=spawnSync('python',['-c',"import sqlite3,json,sys;from pathlib import Path;p=Path(sys.argv[1]);assert p.is_file();c=sqlite3.connect(p.as_uri()+'?mode=ro',uri=True);print(json.dumps({'delivered':c.execute('SELECT COUNT(*) FROM task_notices WHERE task_id=? AND windows_at IS NOT NULL',(sys.argv[2],)).fetchone()[0],'settings':c.execute('SELECT notifications,last_notification_error FROM maintenance_settings WHERE id=1').fetchone()}))",join(profile,'Lumina/global-catalog',config.database),run],{encoding:'utf8',windowsHide:true});assert.equal(check.status,0,check.stderr);const notification=JSON.parse(check.stdout);assert(notification.delivered>0);assert.equal(notification.settings[0],1);assert.equal(notification.settings[1],null);
 assert.equal((await invoke('desktop_status')).hidden,true);assert.equal((await invoke('desktop_status')).working,false);await invoke('show_desktop');
 const status=await invoke('global_catalog_status');assert.equal(status.occurrences,manifest.files.length);assert.equal(status.contents,new Set(manifest.files.map(f=>f.sha256)).size);
 const contents=(await invoke('list_global_contents',{sourceId,after:0,duplicatesOnly:false})).items;assert(contents.length<=50);const reports=[];
 for(const content of contents){const prepared=await invoke('prepare_global_preview',{contentId:content.id});reports.push({id:content.id,family:prepared.inspection.family,state:prepared.inspection.state,preview:prepared.inspection.previewState,metadata:prepared.inspection.metadataState,fields:prepared.inspection.fields});if(prepared.ticket)await invoke('release_global_preview',{ticket:prepared.ticket});}
 for(const family of ['photo','raw','video'])assert(reports.some(r=>r.family===family&&r.state!=='invalid'),`At least one ${family} must be readable`);
 await page.reload();await page.getByRole('button',{name:'Inventário de arquivos',exact:true}).click();const first=contents.find(c=>c.family==='photo'&&c.previewState==='ready');assert(first);await page.locator('button.global-content').filter({hasText:first.filename}).first().click();await expect(page.getByRole('region',{name:'Prévia e metadados'})).toBeVisible();await page.screenshot({path:join(root,'real-media.private.png'),fullPage:true});
 const kept=[];for(const family of ['photo','raw','video'])kept.push(...contents.filter(c=>c.family===family&&c.mediaState!=='invalid').slice(0,3));
 for(const c of kept){const review=await invoke('global_review',{contentId:c.id,after:0,otherId:null});await invoke('change_global_review',{change:{expectedRevision:review.revision,contentId:c.id,decision:'preserve'}});}
 const archivePath=join(root,'archive');mkdirSync(archivePath);await invoke('register_global_archive',{path:archivePath,name:'QA acervo local'});
 const plan=await invoke('create_global_plan',{sourceId});await until(async()=>(await invoke('list_global_plans',{sourceId})).find(p=>p.id===plan)?.state==='ready','archive plan');await invoke('start_global_plan',{id:plan,approve:true});
 await until(async()=>{const p=(await invoke('list_global_plans',{sourceId})).find(p=>p.id===plan);assert(!['failed','incomplete','error'].includes(p.state),JSON.stringify(p));return p.state==='completed';},'physical copy');
 const completed=(await invoke('list_global_plans',{sourceId})).find(p=>p.id===plan);assert.equal(completed.verified,kept.length);
 const library=await invoke('list_global_library',{request:{after:0,filter:{text:'',favorites:false,hasGps:false},albumId:null}});assert.equal(library.items.length,kept.length);
 const tag=await invoke('save_global_tag',{name:'QA versão real',parentId:null,id:null});let revision=(await invoke('global_library_options')).revision;
 revision=await invoke('edit_global_version_organization',{change:{expectedRevision:revision,contentId:kept[0].id,kind:'tag',tagId:tag,mode:'include'}});assert((await invoke('global_version_organization',{contentId:kept[0].id})).tags[0].effective);await invoke('undo_global_review',{contentId:kept[0].id,expectedRevision:revision});assert.equal((await invoke('global_version_organization',{contentId:kept[0].id})).tags.length,0);
 const backup=await invoke('create_global_catalog_backup',{destination:null});await invoke('save_global_tag',{name:'QA posterior ao backup',parentId:null,id:null});const restore=await invoke('prepare_global_catalog_restore',{path:backup.path});await invoke('approve_global_catalog_restore',{id:restore.id});
 await native.quit();native=undefined;({page,invoke}=await launch());assert.equal((await invoke('global_library_options')).tags.length,1);assert.equal(await invoke('pending_global_catalog_restore'),null);assert.equal((await invoke('desktop_status')).working,false);await native.quit();native=undefined;
 renameSync(sourcePath,offlinePath);moved=true;
 ({page,invoke}=await launch());const cached=await invoke('prepare_global_preview',{contentId:kept[0].id});assert(cached.kind,'Centralized media must remain available when staging source is offline');if(cached.ticket)await invoke('release_global_preview',{ticket:cached.ticket});assert.equal((await invoke('global_catalog_status')).contents,status.contents);await native.quit();native=undefined;
 renameSync(offlinePath,sourcePath);moved=false;
 for(const file of manifest.files){assert.equal(fingerprint(file.path),file.sha256);assert.equal(fingerprint(file.copy),file.sha256);}
 assert.deepEqual(errors,[]);const group=key=>reports.reduce((out,item)=>{const v=item[key];out[v]=(out[v]||0)+1;return out;},{});
 const result={passed:true,files:manifest.files.length,bytes:manifest.bytes,contents:status.contents,families:group('family'),mediaStates:group('state'),previews:group('preview'),metadataStates:group('metadata'),readablePerFamily:true,pauseRestartResume:true,completedWhileHidden:true,sleepPrevention:true,centralized:kept.length,physicalCopyVerified:true,versionOrganizationAndUndo:true,backupRestoreRestart:true,offlineArchiveReadable:true,originalsUnchanged:true,javascriptErrors:0,cloudOperations:0,notificationApiAccepted:true,notificationVisibilityConfirmed:false};
 writeFileSync(join(root,'result.private.json'),JSON.stringify({...result,reports,profile},null,2));writeFileSync(join(privateRoot,'latest.private.json'),JSON.stringify({root,result:join(root,'result.private.json')},null,2));
 writeFileSync(resolve('artifacts/beta-0.30.0-beta.2/real-media-summary.json'),JSON.stringify(result,null,2));console.log(JSON.stringify({passed:true,files:result.files,formats:result.families,centralized:kept.length,originalsUnchanged:true}));
}catch(error){await native?.page.screenshot({path:join(root,'failure.private.png'),fullPage:true}).catch(()=>{});writeFileSync(join(root,'failure.private.json'),JSON.stringify({error:String(error),errors},null,2));throw error;}finally{await native?.kill();if(moved){assert(!existsSync(sourcePath));renameSync(offlinePath,sourcePath);}}
