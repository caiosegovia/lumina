// Visual QA of the real React component with synthetic API responses only.
// Native transfer and filesystem behavior are tested separately in Rust.
import {createServer} from "vite";
import {chromium,expect} from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";
import {mkdirSync,writeFileSync} from "node:fs";
import {join,relative,resolve} from "node:path";
import {randomUUID} from "node:crypto";
import assert from "node:assert/strict";

const directory=resolve(`artifacts/recovery-ui/${Date.now()}-${randomUUID()}`);
mkdirSync(directory,{recursive:true});
const entry=join(directory,"index.html");
writeFileSync(entry,`<!doctype html><html lang="pt-BR" data-theme="light"><head><meta charset="UTF-8"><title>Lumina — QA recuperação</title><meta name="viewport" content="width=device-width,initial-scale=1"></head><body><main class="global-app" style="padding:24px"><h1>Lumina</h1><section class="protection-card"><h2>Proteção e recuperação</h2><div id="qa-root"></div></section></main><script type="module">
import React from 'react';
import {createRoot} from 'react-dom/client';
import '@fontsource-variable/inter/wght.css';
import '/src/styles.css';
import '/src/design-system.css';
import '/src/viewer.css';
import '/src/frontend-review.css';
import '/src/global-sources.css';
import Recovery from '/src/RecoveryWorkspace.tsx';
import {globalApi} from '/src/globalApi.ts';
const content={id:7,sha256:'a'.repeat(64),bytes:24000000,filename:'Lua_2023.jpg',copies:5,decision:'preserve'};
const video={...content,id:8,bytes:125000000,filename:'Paisagem_DJI.mp4'};
const candidates=[{content,remotePath:'Pessoal/2023/07/Lua_2023.jpg',captured:'2023-07-04T12:00:00'},{content:video,remotePath:'Pessoal/2023/07/Paisagem_DJI.mp4'}];
const qa=window.qa={run:null,calls:[],items:[]};
globalApi.recoveryCandidates=async()=>({items:candidates});
globalApi.recoveries=async()=>qa.run?[{...qa.run}]:[];
globalApi.recoveryItems=async()=>({items:qa.items});
globalApi.createRecovery=async(destination,filter)=>{
 qa.calls.push({action:'prepare',destination,filter});
 qa.run={id:'qa-recovery',state:'ready',phase:'planning',createdAt:'2026-11-22T18:00:00Z',destination,filter,sourceName:'Cartão da câmera',items:2,bytes:149000000,verified:0,reused:0,failed:0,conflicts:0,received:0};
 qa.items=candidates.map((candidate,i)=>({id:i+1,content:candidate.content,state:'pending',destination:candidate.remotePath,received:0,conflict:false}));
 return qa.run.id;
};
globalApi.startRecovery=async(id,approve)=>{qa.calls.push({action:'start',id,approve});Object.assign(qa.run,{state:'running',phase:'downloading',received:149000000});};
globalApi.pause=async()=>{qa.run.state='paused';};
createRoot(document.getElementById('qa-root')).render(React.createElement(Recovery,{sourceId:'qa-card'}));
</script></body></html>`);
let browser,server;
const errors=[];
const audits=[];
try {
  server=await createServer({server:{port:0,strictPort:false},logLevel:"error"});
  await server.listen();
  browser=await chromium.launch({channel:"msedge",headless:true});
  const context=await browser.newContext({viewport:{width:1280,height:1100}});
  const page=await context.newPage();
  page.on("pageerror",error=>errors.push(String(error)));
  const address=server.httpServer.address();
  await page.goto(`http://localhost:${address.port}/${relative(resolve('.'),entry).replaceAll('\\','/')}`);
  await expect(page.getByRole("heading",{name:"Recuperar mídias do Drive"})).toBeVisible();
  await page.getByLabel("Pasta de destino da recuperação").fill("E:\\Recuperados");
  await page.getByRole("button",{name:"Preparar recuperação",exact:true}).click();
  const start=page.getByRole("button",{name:"Aprovar e recuperar arquivos",exact:true});
  await expect(start).toBeDisabled();
  assert.equal(await page.evaluate(()=>window.qa.calls.some(c=>c.action==='start')),false);
  for(const theme of ["light","dark"]){
    await page.evaluate(theme=>document.documentElement.dataset.theme=theme,theme);
    await page.screenshot({path:join(directory,`ready-${theme}.png`),fullPage:true});
    const audit=await new AxeBuilder({page}).withTags(["wcag2a","wcag2aa","wcag21aa"]).analyze();
    audits.push({theme,violations:audit.violations.map(v=>({id:v.id,impact:v.impact,nodes:v.nodes.map(n=>n.target)}))});
    assert.deepEqual(audit.violations,[],`Accessibility ${theme}`);
  }
  await page.getByLabel("Conferi os arquivos e o destino e autorizo iniciar a recuperação.").check();
  await start.click();
  await expect(page.getByText("Arquivos recuperados com conteúdo conferido: 0/2",{exact:true})).toBeVisible();
  assert.deepEqual(await page.evaluate(()=>window.qa.calls.filter(c=>c.action==='start')),[{action:"start",id:"qa-recovery",approve:true}]);
  await page.evaluate(()=>{
    Object.assign(window.qa.run,{state:'completed',verified:2,reused:1,conflicts:1});
    window.qa.items[0]={...window.qa.items[0],state:'verified',received:24000000,conflict:true,destination:'Pessoal/2023/07/Lua_2023__recuperado_aaaaaaaaaaaa.jpg'};
    window.qa.items[1]={...window.qa.items[1],state:'reused',received:125000000};
  });
  await expect(page.getByText("O arquivo que já existia foi mantido. Esta recuperação usa um nome alternativo.")).toBeVisible();
  await expect(page.getByText("Arquivo idêntico já no destino",{exact:true})).toBeVisible();
  await page.screenshot({path:join(directory,"completed-dark.png"),fullPage:true});
  await page.setViewportSize({width:780,height:1100});
  const overflow=await page.evaluate(()=>[...document.querySelectorAll('main *')].map(el=>({tag:el.tagName,class:el.className,text:el.textContent?.slice(0,90),right:el.getBoundingClientRect().right,width:el.getBoundingClientRect().width})).filter(e=>e.right>innerWidth));
  writeFileSync(join(directory,"layout-780px.json"),JSON.stringify(overflow,null,2));
  await page.screenshot({path:join(directory,"layout-780px.png"),fullPage:true});
  assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true,"No horizontal overflow at 780px");
  await page.getByLabel("Arquivos escolhidos",{exact:true}).check();
  await expect(page.getByLabel("Lua_2023.jpg",{exact:true})).toBeVisible();
  await page.getByLabel("Lua_2023.jpg",{exact:true}).check();
  await page.screenshot({path:join(directory,"selection-780px.png"),fullPage:true});
  assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true);
  assert.deepEqual(errors,[]);
  const result={passed:true,kind:"visual-component-with-synthetic-api",nativeTransfers:false,googleAccountAccess:false,audits,errors};
  writeFileSync(join(directory,"result.json"),JSON.stringify(result,null,2));
  process.stdout.write(JSON.stringify({passed:true,directory,audits:audits.length})+'\n');
}catch(error){
  writeFileSync(join(directory,"failure.json"),JSON.stringify({error:String(error),errors,audits},null,2));
  throw error;
}finally{
  await browser?.close();
  await server?.close();
}
