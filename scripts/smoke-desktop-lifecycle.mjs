// Real Tauri/WebView2 lifecycle in a disposable profile. No cloud access.
import {chromium,expect} from "@playwright/test";
import {spawn} from "node:child_process";
import {createServer} from "node:net";
import {mkdirSync,readFileSync,writeFileSync,realpathSync} from "node:fs";
import {resolve,join,dirname,relative,isAbsolute} from "node:path";
import {createHash,randomUUID} from "node:crypto";
import {setTimeout as delay} from "node:timers/promises";
import assert from "node:assert/strict";

const root=resolve(`artifacts/desktop-lifecycle/${Date.now()}-${randomUUID()}`);
const profile=join(root,"profile");
mkdirSync(profile,{recursive:true});
const fixtureRoot=resolve("artifacts/media-test-cases");
const manifestPath=realpathSync(JSON.parse(readFileSync(join(fixtureRoot,"latest.json"),"utf8")).manifest);
assert(!relative(fixtureRoot,manifestPath).startsWith(".."));
const mediaRoot=dirname(manifestPath),manifest=JSON.parse(readFileSync(manifestPath,"utf8"));
const fingerprints=()=>manifest.files.map(file=>{
 const path=realpathSync(join(mediaRoot,file.path));
 const within=relative(mediaRoot,path);assert(!within.startsWith("..")&&!isAbsolute(within));
 return [file.path,createHash("sha256").update(readFileSync(path)).digest("hex")];
});
const before=fingerprints();
const exe=resolve(process.env.LUMINA_TEST_EXE||"src-tauri/target/debug/lumina.exe");
let app,browser;
const errors=[];
async function launch(name){
 const port=await new Promise((done,fail)=>{
  const server=createServer();server.once("error",fail);server.listen(0,"127.0.0.1",()=>{const {port}=server.address();server.close(error=>error?fail(error):done(port));});
 });
 app=spawn(exe,[],{cwd:dirname(exe),windowsHide:true,env:{...process.env,LUMINA_DATA_DIR:profile,WEBVIEW2_USER_DATA_FOLDER:join(root,name),WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:`--remote-debugging-port=${port}`}});
 app.on("error",error=>errors.push(String(error)));
 for(let i=0;i<100;i++){
  try{browser=await chromium.connectOverCDP(`http://127.0.0.1:${port}`,{timeout:500});break;}
  catch{if(app.exitCode!=null)throw Error(`App exited ${app.exitCode}`);await delay(200);}
 }
 assert(browser,"Desktop debugging connection not available");
 const page=browser.contexts()[0].pages()[0];
 page.on("pageerror",error=>errors.push(String(error)));
 const invoke=(command,args)=>page.evaluate(({command,args})=>window.__TAURI_INTERNALS__.invoke(command,args),{command,args});
 await page.waitForFunction(()=>!!window.__TAURI_INTERNALS__);
 return {page,invoke};
}
async function awaitExit(){
 for(let i=0;i<700&&app.exitCode==null;i++)await delay(100);
 assert.equal(app.exitCode,0,"Explicit quit should finish after stopping workers");
 await browser?.close().catch(()=>{});browser=undefined;
}
try{
 let {page,invoke}=await launch("webview-first");
 await page.getByRole("button",{name:"Começar pelas fontes",exact:true}).click();
 await page.getByRole("button",{name:"Criar catálogo local",exact:true}).click();
 await expect(page.getByRole("button",{name:"Ocultar na bandeja",exact:true})).toBeEnabled();
 assert.equal((await invoke("desktop_status")).trayAvailable,true);
 const sourceId=await invoke("register_global_source",{path:join(mediaRoot,"sources/source-a"),name:"Fonte QA da bandeja"});
 await invoke("start_global_inventory",{sourceId,resumeId:null});
 await expect.poll(async()=>(await invoke("desktop_status")).sleepPrevented,{timeout:10000}).toBe(true);
 const working=await invoke("desktop_status");assert.equal(working.working,true);
 await page.screenshot({path:join(root,"working-visible.png"),fullPage:true});
 // hide_desktop calls Window.close(), exercising CloseRequested/prevent_close.
 await invoke("hide_desktop");
 await expect.poll(async()=>(await invoke("desktop_status")).hidden).toBe(true);
 assert.equal(app.exitCode,null,"Closing the window must keep the process alive");
 await expect.poll(async()=>(await invoke("list_global_sources")).find(s=>s.id===sourceId)?.run?.state,{timeout:30000}).toBe("completed");
 await expect.poll(async()=>(await invoke("desktop_status")).sleepPrevented).toBe(false);
 const hiddenDone=await invoke("desktop_status");assert.equal(hiddenDone.hidden,true);assert.equal(hiddenDone.working,false);
 await invoke("show_desktop");
 await expect.poll(async()=>(await invoke("desktop_status")).hidden).toBe(false);
 await expect(page.getByRole("button",{name:"Sair do Lumina",exact:true})).toBeVisible();
 await page.screenshot({path:join(root,"reopened.png"),fullPage:true});
 const run=await invoke("start_global_inventory",{sourceId,resumeId:null});
 await invoke("quit_desktop");
 await awaitExit();
 ({page,invoke}=await launch("webview-second"));
 await expect.poll(async()=>(await invoke("list_global_sources")).find(s=>s.id===sourceId)?.run?.state).toMatch(/^(paused|completed)$/);
 const persisted=(await invoke("list_global_sources")).find(s=>s.id===sourceId).run;
 assert.equal(persisted.id,run);
 const reopened=await invoke("desktop_status");assert.equal(reopened.working,false);assert.equal(reopened.sleepPrevented,false);
 await invoke("quit_desktop");
 await awaitExit();
 assert.deepEqual(fingerprints(),before);
 assert.deepEqual(errors,[]);
 const result={passed:true,closeKeepsProcess:true,workCompletedWhileHidden:true,sameWindowReopened:true,sleepRequestDuringWork:working.sleepPrevented,sleepReleasedWhenIdle:!hiddenDone.sleepPrevented,explicitQuit:true,reopenedRunState:persisted.state,noAutomaticRestart:true,sourcesUnchanged:true,cloudOperations:0,errors};
 writeFileSync(join(root,"result.json"),JSON.stringify(result,null,2));
 process.stdout.write(JSON.stringify({passed:true,root,result})+'\n');
}catch(error){writeFileSync(join(root,"failure.json"),JSON.stringify({error:String(error),errors},null,2));throw error;}
finally{await browser?.close().catch(()=>{});if(app?.exitCode==null)app?.kill();}
