// Synthetic browser checks. No desktop profile, originals or Google account.
import { chromium, expect } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";
import { mkdirSync, writeFileSync } from "node:fs";
import assert from "node:assert/strict";

const root="artifacts/phase-1";
mkdirSync(root,{recursive:true});
const server=process.argv.includes("--serve")?await(await import("vite")).createServer({server:{host:"127.0.0.1",port:1420,strictPort:true}}):undefined;
await server?.listen();
let browser;
const results=[];
try {
  browser=await chromium.launch({...(process.platform==="win32"&&!process.env.CI?{channel:"msedge"}:{}),headless:true});
  for(const theme of ["light","dark"]){
    const context=await browser.newContext({viewport:{width:1400,height:900},timezoneId:"America/Sao_Paulo",colorScheme:theme});
    const page=await context.newPage(),errors=[];
    page.on("pageerror",error=>errors.push(String(error)));
    await page.addInitScript(value=>localStorage.setItem("lumina-theme",value),theme);
    await page.goto("http://127.0.0.1:1420");
    await page.getByLabel("Pasta-mestre").fill("D:\\Synthetic\\Master");
    await page.getByLabel("Pasta de backup").fill("E:\\Synthetic\\Replica");
    await page.getByRole("button",{name:/Criar biblioteca/}).click();
    for(const section of ["Visão geral","Biblioteca","Descobrir","Revisão","Fontes","Duplicatas","Álbuns","Atividade","Proteção"]){
      await page.locator("aside nav").getByRole("button",{name:section,exact:true}).click();
      await page.waitForTimeout(350);
      const audit=await new AxeBuilder({page}).withTags(["wcag2a","wcag2aa","wcag21aa"]).analyze();
      results.push({section,theme,violations:audit.violations.map(item=>({id:item.id,impact:item.impact,nodes:item.nodes.map(node=>({target:node.target,summary:node.failureSummary}))}))});
      writeFileSync(`${root}/accessibility.json`,JSON.stringify(results,null,2));
      await page.screenshot({path:`${root}/${theme}-${section}.png`,fullPage:true});
    }
    await page.evaluate(async()=>{
      const {api}=await import("/src/api.ts"),now=new Date().toISOString();
      api.jobs=async()=>["protecting","failed","completed"].map((state,index)=>({operation:"verification",jobId:`qa-verification-${state}`,sourceName:"Réplica · amostra sintética",sourcePath:"lumina://verification",state,stage:state==="failed"?"verification_error":state==="completed"?"completed":"verification",processedItems:state==="protecting"?1:2,totalItems:2,processedBytes:state==="protecting"?10:20,totalBytes:20,overallPercent:state==="protecting"?50:100,imported:0,duplicates:0,excluded:0,failed:state==="failed"?1:0,createdAt:now,updatedAt:now,queueProcessing:index===0?1:0}));
    });
    await page.locator("aside nav").getByRole("button",{name:"Atividade",exact:true}).click();
    await page.getByRole("button",{name:"Atualizar atividades",exact:true}).click();
    await page.getByRole("button",{name:/Histórico recente/}).click();
    await expect(page.getByText("Verificação da réplica concluída",{exact:true})).toBeVisible();
    const activityAudit=await new AxeBuilder({page}).withTags(["wcag2a","wcag2aa","wcag21aa"]).analyze();
    results.push({section:"Atividade com operações",theme,violations:activityAudit.violations.map(item=>({id:item.id,impact:item.impact,nodes:item.nodes.map(node=>({target:node.target,summary:node.failureSummary}))}))});
    writeFileSync(`${root}/accessibility.json`,JSON.stringify(results,null,2));
    await page.screenshot({path:`${root}/${theme}-Atividade-operacoes.png`,fullPage:true});
    assert.deepEqual(errors,[],`${theme}: browser errors`);
    const opener=page.getByRole("button",{name:"Nova importação",exact:true});
    await opener.click();
    const dialog=page.getByRole("dialog",{name:"Importação de mídia"});
    await expect(dialog).toBeVisible();
    for(let i=0;i<12;i++){
      await page.keyboard.press("Tab");
      assert(await dialog.evaluate(element=>element.contains(document.activeElement)),"Tab escaped the modal");
    }
    await page.keyboard.press("Escape");
    await expect(dialog).toHaveCount(0);await expect(opener).toBeFocused();
    await context.close();
  }
  const context=await browser.newContext(),page=await context.newPage();
  await page.goto("http://127.0.0.1:1420");
  await page.getByLabel("Pasta-mestre").fill("D:\\Synthetic\\Master");
  await page.getByLabel("Pasta de backup").fill("E:\\Synthetic\\Replica");
  await page.getByRole("button",{name:/Criar biblioteca/}).click();
  await page.evaluate(async()=>{const {api}=await import("/src/api.ts");window.__qaPolls=0;api.startAnalysis=async()=>"qa-observer";api.jobProgress=async()=>{window.__qaPolls++;return{jobId:"qa-observer",state:"analyzing",stage:"discovery",processedItems:0,totalItems:1,processedBytes:0,totalBytes:1,overallPercent:0,stagePercent:0,imported:0,duplicates:0,excluded:0,failed:0,libraryState:"pending",backupState:"pending"};};});
  await page.getByRole("button",{name:"Nova importação",exact:true}).click();
  await page.getByRole("button",{name:/Analisar fonte/}).click();
  await expect.poll(()=>page.evaluate(()=>window.__qaPolls)).toBeGreaterThan(0);
  await page.keyboard.press("Escape");
  const polls=await page.evaluate(()=>window.__qaPolls);
  await page.waitForTimeout(800);assert.equal(await page.evaluate(()=>window.__qaPolls),polls,"Closed wizard kept polling");
  await context.close();
  assert.equal(results.reduce((count,item)=>count+item.violations.length,0),0,"Accessibility violations: see artifacts/phase-1/accessibility.json");
  console.log("PASS phase 1: nine sections in two themes, axe, modal focus/Escape/return, observer shutdown");
} finally {await browser?.close();await server?.close();}
