// Real Windows/Tauri bridge, task-owned sources, no Google account or network transfer.
import {chromium,expect} from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';
import {spawn} from 'node:child_process';
import {createServer} from 'node:net';
import {createHash,randomUUID} from 'node:crypto';
import {mkdirSync,writeFileSync,readFileSync,existsSync} from 'node:fs';
import {resolve,join,dirname} from 'node:path';
import {setTimeout as delay} from 'node:timers/promises';
import assert from 'node:assert/strict';
const root=resolve(`artifacts/continuation/${Date.now()}-${randomUUID()}`),profile=join(root,'profile'),disk=join(root,'disk'),photos=join(disk,'Photos');
mkdirSync(photos,{recursive:true});
const png=Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+ip1sAAAAASUVORK5CYII=','base64');
writeFileSync(join(photos,'photo.png'),png);writeFileSync(join(photos,'copy.png'),png);
writeFileSync(join(photos,'photo.supplemental-metadata.json'),JSON.stringify({title:'photo.png',photoTakenTime:{timestamp:'1700000000'},geoDataExif:{latitude:-22.9,longitude:-47.1},description:'Synthetic QA only'}));
const files=['photo.png','copy.png','photo.supplemental-metadata.json'];
const fingerprints=()=>files.map(name=>[name,createHash('sha256').update(readFileSync(join(photos,name))).digest('hex')]);const before=fingerprints();
const errors=[],audits=[];let app,browser,page;
const freePort=()=>new Promise((done,fail)=>{const server=createServer();server.once('error',fail);server.listen(0,'127.0.0.1',()=>{const p=server.address().port;server.close(e=>e?fail(e):done(p));});});
async function launch(){
 const port=await freePort(),exe=resolve(process.env.LUMINA_TEST_EXE||'src-tauri/target/debug/lumina.exe');
 app=spawn(exe,[],{cwd:dirname(exe),windowsHide:true,env:{...process.env,LUMINA_DATA_DIR:profile,WEBVIEW2_USER_DATA_FOLDER:join(root,'webview'),WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:`--remote-debugging-port=${port}`}});
 app.on('error',e=>errors.push(String(e)));
 for(let i=0;i<100;i++){try{browser=await chromium.connectOverCDP(`http://127.0.0.1:${port}`,{timeout:500});break;}catch{if(app.exitCode!=null)throw Error(`App exit ${app.exitCode}`);await delay(200);}}
 assert(browser);const context=browser.contexts()[0];page=context.pages()[0]||await context.waitForEvent('page');page.on('pageerror',e=>errors.push(String(e)));await page.setViewportSize({width:1400,height:1050});
}
const invoke=(command,args)=>page.evaluate(({command,args})=>window.__TAURI_INTERNALS__.invoke(command,args),{command,args});
async function audit(label){for(const theme of ['claro','escuro']){await page.getByRole('button',{name:`Usar tema ${theme}`}).click();const result=await new AxeBuilder({page}).withTags(['wcag2a','wcag2aa','wcag21aa']).analyze();audits.push({label,theme,violations:result.violations.map(v=>({id:v.id,nodes:v.nodes.map(n=>n.target)}))});assert.equal(result.violations.length,0,JSON.stringify(audits.at(-1)));await page.screenshot({path:join(root,`${label}-${theme}.png`),fullPage:true});}}
try{
 await launch();await page.getByRole('button',{name:'Começar pelas fontes'}).click();await page.getByRole('button',{name:'Criar catálogo local'}).click();
 await page.getByRole('button',{name:'Cadastrar fonte',exact:true}).click();const discovery=page.getByRole('region',{name:'Encontrar pastas com mídias'});
 await discovery.getByLabel('Disco ou pasta para procurar').fill(disk);await discovery.getByRole('button',{name:'Procurar pastas com mídias',exact:true}).click();
 await expect.poll(async()=>(await invoke('list_global_discoveries'))[0]?.state,{timeout:30000}).toBe('completed');
 const found=(await invoke('list_global_discoveries'))[0];assert.equal(found.media,2);assert.equal((await invoke('global_catalog_status')).contents,0);
 await expect(discovery.getByRole('button',{name:'Cadastrar pasta Photos',exact:true})).toBeVisible();await audit('discovery');
 await discovery.getByRole('button',{name:'Cadastrar pasta Photos',exact:true}).click();const source=(await invoke('list_global_sources'))[0];assert.equal(source.run,null);await page.getByRole('button',{name:'Atualizar análise',exact:true}).click();
 await expect.poll(async()=>(await invoke('list_global_sources'))[0]?.run?.state,{timeout:30000}).toBe('completed');
 const analyzed=(await invoke('list_global_sources'))[0];assert.equal(analyzed.takeout.matched,1);assert.equal(analyzed.takeout.invalid,0);
 const contents=await invoke('list_global_contents',{sourceId:source.id,after:0,duplicatesOnly:false});assert.equal(contents.items.length,1);const content=contents.items[0];assert.equal(content.copies,2);
 let prepared=await invoke('prepare_global_preview',{contentId:content.id});assert(prepared.inspection.fields.some(f=>f.key==='capturedAt'&&f.source.startsWith('Google Takeout')));
 await page.getByRole('button',{name:'Inventário de arquivos',exact:true}).click();await page.locator('button.global-content').filter({hasText:content.filename}).click();
 const detail=page.getByRole('region',{name:'Prévia e metadados'});await expect(detail.getByRole('img',{name:`Prévia de ${content.filename}`})).toBeVisible();
 await detail.getByText('Corrigir data ou GPS no catálogo',{exact:true}).click();await detail.getByLabel('Data e horário de captura').fill('2022-06-01T12:00:00-03:00');await detail.getByRole('button',{name:'Salvar data no catálogo'}).click();
 await expect.poll(async()=>(await invoke('global_metadata_state',{contentId:content.id})).overrides.some(o=>o.field==='capturedAt')).toBe(true);
 await expect(detail.getByText('Corrigir data ou GPS no catálogo',{exact:true})).toBeVisible();await detail.getByText('Corrigir data ou GPS no catálogo',{exact:true}).click();
 await detail.getByLabel('Latitude do catálogo').fill('-23.5');await detail.getByLabel('Longitude do catálogo').fill('-46.6');await detail.getByRole('button',{name:'Salvar GPS no catálogo'}).click();
 await expect.poll(async()=>(await invoke('global_metadata_state',{contentId:content.id})).overrides.length).toBe(2);
 prepared=await invoke('prepare_global_preview',{contentId:content.id});assert(prepared.inspection.fields.some(f=>f.key==='capturedAt'&&f.value==='2022-06-01T12:00:00-03:00'));assert(prepared.inspection.fields.some(f=>f.key==='latitude'&&f.value===-23.5));
 await expect(detail.getByText('Corrigir data ou GPS no catálogo',{exact:true})).toBeVisible();await detail.getByText('Corrigir data ou GPS no catálogo',{exact:true}).click();await expect(detail.getByLabel('Data e horário de captura')).toBeVisible();
 await audit('metadata');await page.setViewportSize({width:780,height:1050});assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));await page.screenshot({path:join(root,'metadata-780.png'),fullPage:true});await page.setViewportSize({width:1400,height:1050});
 await page.getByRole('combobox',{name:'Modo de processamento'}).selectOption('economy');await expect.poll(async()=>(await invoke('global_work_settings')).resourceProfile).toBe('economy');
 await invoke('save_global_tag',{name:'Before backup',parentId:null,id:null});
 const backup=await invoke('create_global_catalog_backup',{destination:null});await invoke('save_global_tag',{name:'After backup',parentId:null,id:null});assert.equal((await invoke('global_library_options')).tags.length,2);
 await page.getByRole('button',{name:'Proteção e catálogo',exact:true}).click();const restore=page.getByRole('region',{name:'Restaurar organização do catálogo'});
 await restore.getByLabel('Pacote para restaurar').fill(backup.path);await restore.getByRole('button',{name:'Preparar restauração do catálogo'}).click();
 const approve=restore.getByRole('button',{name:'Aprovar restauração na próxima abertura'});await expect(approve).toBeDisabled();assert.equal((await invoke('global_library_options')).tags.length,2);await audit('restore-prepared');
 await restore.getByLabel('Conferi esta versão e quero usá-la na próxima abertura.').check();await approve.click();const modal=page.getByRole('dialog',{name:'Restauração pronta para aplicar'});await expect(modal).toBeVisible();assert((await invoke('pending_global_catalog_restore')).pendingRestart);await page.screenshot({path:join(root,'restore-approved.png'),fullPage:true});
 await modal.getByRole('button',{name:'Sair para aplicar a restauração'}).click();await expect.poll(()=>app.exitCode,{timeout:65000}).not.toBe(null);await browser.close().catch(()=>{});browser=null;
 await launch();await expect(page.getByText('Organize suas fontes',{exact:true})).toBeVisible();assert.equal((await invoke('global_library_options')).tags.length,1);assert.equal((await invoke('global_metadata_state',{contentId:content.id})).overrides.length,2);assert.equal((await invoke('global_work_settings')).resourceProfile,'economy');assert.equal(await invoke('pending_global_catalog_restore'),null);assert.equal((await invoke('desktop_status')).working,false);
 const config=JSON.parse(readFileSync(join(profile,'Lumina/global-catalog/catalog.json'),'utf8'));assert(config.database.startsWith('restored-'));assert(existsSync(join(profile,'Lumina/global-catalog/catalog.sqlite')));assert.deepEqual(fingerprints(),before);assert.deepEqual(errors,[]);
 await page.screenshot({path:join(root,'reopened-restored.png'),fullPage:true});
 const result={passed:true,realNativeBridge:true,discoveryReadOnly:true,takeoutDatesAndGps:true,manualMetadataHistory:true,resourceModePersists:true,restoreApprovalAndRestart:true,previousDatabasePreserved:true,sourcesUnchanged:true,cloudOperations:0,errors,audits};writeFileSync(join(root,'result.json'),JSON.stringify(result,null,2));console.log(JSON.stringify({passed:true,result:join(root,'result.json')}));
}catch(error){await page?.screenshot({path:join(root,'failure.png'),fullPage:true}).catch(()=>{});writeFileSync(join(root,'failure.json'),JSON.stringify({error:String(error),errors,audits},null,2));throw error;}finally{await browser?.close().catch(()=>{});app?.kill();}
