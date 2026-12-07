import {chromium,expect} from '@playwright/test';
import {spawn} from 'node:child_process';
import {createServer} from 'node:net';
import {mkdirSync} from 'node:fs';
import {resolve,dirname,join,relative,isAbsolute} from 'node:path';
import {setTimeout as delay} from 'node:timers/promises';
import assert from 'node:assert/strict';
export {expect,delay};
export function qaRoot(path){const root=resolve(path),within=relative(resolve('artifacts'),root);assert(within&&!within.startsWith('..')&&!isAbsolute(within),'QA must stay within artifacts');mkdirSync(root,{recursive:true});return root;}
export async function launchBeta({exe,profile,webview,errors=[]}){
 assert(isAbsolute(exe)&&isAbsolute(profile)&&isAbsolute(webview));mkdirSync(profile,{recursive:true});
 const port=await new Promise((done,fail)=>{const server=createServer();server.once('error',fail);server.listen(0,'127.0.0.1',()=>{const p=server.address().port;server.close(e=>e?fail(e):done(p));});});
 const app=spawn(exe,[],{cwd:dirname(exe),windowsHide:true,env:{...process.env,LUMINA_DATA_DIR:profile,WEBVIEW2_USER_DATA_FOLDER:webview,WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:`--remote-debugging-port=${port}`}});app.on('error',e=>errors.push(String(e)));let browser;
 try{
  for(let i=0;i<120;i++){try{browser=await chromium.connectOverCDP(`http://127.0.0.1:${port}`,{timeout:500});break;}catch{if(app.exitCode!=null)throw Error(`App exited ${app.exitCode}`);await delay(250);}}
  assert(browser,'Installed WebView2 debugging endpoint unavailable');const context=browser.contexts()[0],page=context.pages()[0]||await context.waitForEvent('page');page.on('pageerror',e=>errors.push(String(e)));await page.setViewportSize({width:1400,height:1050});await page.waitForFunction(()=>typeof window.__TAURI_INTERNALS__?.invoke==='function',null,{timeout:30000});
  const invoke=(command,args={})=>page.evaluate(({command,args})=>window.__TAURI_INTERNALS__.invoke(command,args),{command,args});
  const kill=async()=>{await browser.close().catch(()=>{});if(app.exitCode==null){app.kill();for(let i=0;i<50&&app.exitCode==null;i++)await delay(100);}};
  const quit=async()=>{await invoke('quit_desktop').catch(()=>{});for(let i=0;i<650&&app.exitCode==null;i++)await delay(100);assert.equal(app.exitCode,0,'Explicit quit must finish cleanly');await browser.close().catch(()=>{});};
  return {app,browser,page,invoke,quit,kill};
 }catch(error){await browser?.close().catch(()=>{});if(app.exitCode==null)app.kill();throw error;}
}
