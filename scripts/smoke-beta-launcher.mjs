// Exercise the distributed launcher and allowlisted diagnostics with a disposable LOCALAPPDATA.
import {chromium,expect} from '@playwright/test';
import {spawnSync} from 'node:child_process';
import {createServer} from 'node:net';
import {cpSync,mkdirSync,writeFileSync,readFileSync,readdirSync,existsSync} from 'node:fs';
import {join,resolve} from 'node:path';
import {setTimeout as delay} from 'node:timers/promises';
import assert from 'node:assert/strict';
import {qaRoot} from './beta-native-utils.mjs';
const version=process.env.LUMINA_BETA_VERSION||'0.30.0-beta.2';
const qa=qaRoot(process.env.LUMINA_BETA_QA_ROOT||'artifacts/beta-0.30.0-beta.2'),root=qaRoot(join(qa,`launcher-${Date.now()}`));
cpSync(join(qa,'portable-candidate'),join(root,'Lumina-portable'),{recursive:true});
for(const [source,target] of [['beta-launcher.ps1','Iniciar-teste.ps1'],['beta-launcher.cmd','Iniciar-teste.cmd'],['beta-diagnostics.ps1','Coletar-diagnostico.ps1']]){
 const content=readFileSync(resolve('scripts',source),'utf8').replace(/^\uFEFF/,'').replaceAll('0.30.0-beta.2',version);
 writeFileSync(join(root,target),(target.endsWith('.ps1')?'\uFEFF':'')+content);
}
const local=join(root,'local-data'),profile=join(local,'LuminaBetaTests',version),logs=join(profile,'Lumina','diagnostics');mkdirSync(local);
const port=await new Promise(done=>{const s=createServer();s.listen(0,'127.0.0.1',()=>{const p=s.address().port;s.close(()=>done(p));});});
const env={...process.env,LOCALAPPDATA:local,WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:`--remote-debugging-port=${port}`};
let browser,exited=false;const errors=[];
try{
 const result=spawnSync('cmd.exe',['/d','/c',join(root,'Iniciar-teste.cmd')],{env,windowsHide:true,encoding:'utf8',timeout:30000});assert.equal(result.status,0,result.stderr);
 for(let i=0;i<120;i++){try{browser=await chromium.connectOverCDP(`http://127.0.0.1:${port}`,{timeout:500});break;}catch{await delay(250);}}assert(browser);
 const page=browser.contexts()[0].pages()[0];page.on('pageerror',e=>errors.push(String(e)));
 await page.waitForFunction(()=>typeof window.__TAURI_INTERNALS__?.invoke==='function');
 await page.evaluate(()=>window.__TAURI_INTERNALS__.invoke('create_global_catalog'));
 await page.reload();
 if(version==='0.30.0-beta.3')await page.getByRole('button',{name:'Configurações',exact:true}).click();
 await expect(page.getByLabel('Versão do aplicativo')).toContainText(version);
 assert(existsSync(join(profile,'Lumina','global-catalog','catalog.json')),'Catalog must be in the launcher profile');
 await page.screenshot({path:join(root,'launcher.png'),fullPage:true});
 await page.evaluate(()=>window.__TAURI_INTERNALS__.invoke('quit_desktop')).catch(()=>{});
 for(let i=0;i<100;i++){try{await fetch(`http://127.0.0.1:${port}/json/version`);}catch{exited=true;break;}await delay(100);}assert(exited,'Launcher application must quit');
 await browser.close().catch(()=>{});browser=undefined;assert.deepEqual(errors,[]);
 mkdirSync(logs,{recursive:true});writeFileSync(join(logs,'session.log'),'synthetic diagnostic\n');
 const sentinel='DO-NOT-EXPORT-CATALOG-OR-CREDENTIALS';
 for(const name of ['credentials.json','catalog.sqlite','private-photo.jpg']){writeFileSync(join(logs,name),sentinel);writeFileSync(join(profile,name),sentinel);}
 const collected=spawnSync('powershell.exe',['-NoProfile','-ExecutionPolicy','Bypass','-File',join(root,'Coletar-diagnostico.ps1')],{env,windowsHide:true,encoding:'utf8',timeout:30000});assert.equal(collected.status,0,collected.stderr);
 const zip=join(root,readdirSync(root).find(n=>n.startsWith('lumina-diagnostico-')&&n.endsWith('.zip')));
 const inspected=spawnSync('python',['-c','import zipfile,json,sys; z=zipfile.ZipFile(sys.argv[1]); assert all(n in {"session.log","session.previous.log","running.session","last-panic.log","active.operation","INFO.json"} for n in z.namelist()); assert all(b"DO-NOT-EXPORT-CATALOG-OR-CREDENTIALS" not in z.read(n) for n in z.namelist()); print(json.dumps(z.namelist()))',zip],{encoding:'utf8'});assert.equal(inspected.status,0,inspected.stderr);
 const report={passed:true,portableLaunch:true,isolatedCatalog:true,versionVisible:true,explicitQuit:true,diagnosticsAllowlist:true,credentialsAndMediaExcluded:true,javascriptErrors:0};
 writeFileSync(join(qa,'launcher-summary.json'),JSON.stringify(report,null,2)+'\n');console.log(JSON.stringify(report));
}finally{await browser?.close().catch(()=>{});if(!exited){
 const exe=join(root,'Lumina-portable','Lumina.exe').replaceAll("'","''");
 spawnSync('powershell.exe',['-NoProfile','-Command',`Get-CimInstance Win32_Process -Filter "Name='lumina.exe'" | Where-Object {$_.ExecutablePath -eq '${exe}'} | ForEach-Object {Stop-Process -Id $_.ProcessId -Force}`],{windowsHide:true});
}}
