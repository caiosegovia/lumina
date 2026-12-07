import { expect } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";
import { exerciseLibrary } from "./smoke-global-library.mjs";
import assert from "node:assert/strict";
import { join } from "node:path";
import { mkdirSync,readFileSync,readdirSync } from "node:fs";
import { createHash } from "node:crypto";

export async function exerciseCaptureAndCopy({page,invoke,find,root}){
 await page.setViewportSize({width:1500,height:1050});await page.getByRole("button",{name:"Usar tema claro"}).click();
 await page.getByRole("button",{name:"Revisar capturas",exact:true}).click();
 const original=find("photo-original"), small=find("photo-small"), edition=find("photo-edited"), video=find("video-original");
 const list=page.getByRole("region",{name:"Lista de capturas"});
 await list.getByRole("button").filter({hasText:original.filename}).click();
 const versions=page.getByRole("group",{name:"Versões desta captura"});
 await expect(versions.getByRole("button")).toHaveCount(2);
 await versions.getByRole("button").filter({hasText:small.filename}).click();
 await page.getByRole("button",{name:"Usar esta versão como capa",exact:true}).click();
 await expect.poll(async()=>(await invoke("global_capture",{contentId:original.id,after:0,burstAfter:0})).preferred).toBe(small.id);
 assert.equal((await invoke("global_review",{contentId:small.id,after:0,otherId:null})).decision,"exclude");
 await page.getByRole("button",{name:"Desfazer última escolha"}).click();
 await expect.poll(async()=>(await invoke("global_capture",{contentId:original.id,after:0,burstAfter:0})).preferred).toBe(original.id);
 await page.getByRole("button",{name:"Separar como outra captura"}).click();
 await expect.poll(async()=>(await invoke("global_capture",{contentId:original.id,after:0,burstAfter:0})).members.items.length).toBe(1);
 await page.getByRole("button",{name:"Desfazer última escolha"}).click();
 await expect.poll(async()=>(await invoke("global_capture",{contentId:original.id,after:0,burstAfter:0})).members.items.length).toBe(2);
 const sequence=[1,2,3].map(n=>find(`sequence-${n}`));
 for(const item of sequence){await list.getByRole("checkbox",{name:`Selecionar captura ${item.filename}`,exact:true}).check();}
 await page.getByRole("button",{name:"Agrupar como burst",exact:true}).click();
 const burstDialog=page.getByRole("dialog",{name:"Confirmar burst"});await expect(burstDialog).toBeVisible();
 await burstDialog.getByRole("button",{name:"Agrupar e preservar capturas"}).click();await expect(burstDialog).not.toBeVisible();
 await expect.poll(async()=>(await invoke("global_capture",{contentId:sequence[0].id,after:0,burstAfter:0})).burst?.captures.items.length).toBe(3);
 for(const item of sequence){assert.equal((await invoke("global_review",{contentId:item.id,after:0,otherId:null})).decision,"preserve");}
 await list.getByRole("button").filter({hasText:sequence[1].filename}).click();
 await page.locator(".capture-burst>summary").click();
 await page.getByRole("button",{name:"Usar esta captura como capa do burst"}).click();
 const second=await invoke("global_capture",{contentId:sequence[1].id,after:0,burstAfter:0});
 await expect.poll(async()=>(await invoke("global_capture",{contentId:sequence[0].id,after:0,burstAfter:0})).burst.preferred).toBe(second.id);
 await page.screenshot({path:join(root,"capturas-burst.png"),fullPage:true});
 const groupAudit=await new AxeBuilder({page}).withTags(["wcag2a","wcag2aa","wcag21aa"]).analyze();assert.equal(groupAudit.violations.length,0,JSON.stringify(groupAudit.violations.map(v=>({id:v.id,target:v.nodes.map(n=>n.target)}))));
 for(const item of [edition,video]){await list.getByRole("checkbox",{name:`Selecionar captura ${item.filename}`,exact:true}).check();}
 await page.getByRole("button",{name:"Preservar todas as versões",exact:true}).click();
 const batch=page.getByRole("dialog",{name:"Confirmar escolha em lote"});await expect(batch).toBeVisible();await expect(batch).toContainText("2 versões de 2 capturas");
 assert.equal((await invoke("global_review",{contentId:edition.id,after:0,otherId:null})).decision,"pending");
 await batch.getByRole("button",{name:"Aplicar escolha às versões"}).click();await expect(batch).not.toBeVisible();
 await page.getByRole("button",{name:"Plano e cópia",exact:true}).click();
 const archive=join(root,"physical-archive");mkdirSync(archive,{recursive:false});
 await page.getByRole("button",{name:"Cadastrar disco do acervo"}).click();
 await page.getByLabel("Nome do disco").fill("Acervo QA");await page.getByLabel("Pasta do acervo",{exact:true}).fill(archive);await page.getByRole("button",{name:"Cadastrar destino",exact:true}).click();
 await expect(page.getByRole("button",{name:"Preparar novo plano de cópia"})).toBeEnabled();
 await page.getByRole("button",{name:"Preparar novo plano de cópia"}).click();
 await expect.poll(async()=>(await invoke("list_global_plans",{sourceId:null}))[0]?.state,{timeout:30000}).toBe("ready");
 const plan=(await invoke("list_global_plans",{sourceId:null}))[0];assert.equal(plan.items,6);assert.equal(plan.verified,0);assert.deepEqual(readdirSync(archive),[]);
 const copy=page.getByRole("button",{name:"Aprovar plano e copiar"});await expect(copy).toBeDisabled();
 await page.getByLabel("Revisei o resumo, os arquivos e a distribuição entre os discos.").check();await copy.click();
 await expect.poll(async()=>(await invoke("list_global_plans",{sourceId:null}))[0]?.state,{timeout:30000}).toBe("completed");
 const items=(await invoke("global_plan_items",{planId:plan.id,after:0})).items;assert.equal(items.length,6);
 for(const item of items){assert.equal(item.state,"verified");assert.equal(createHash("sha256").update(readFileSync(join(archive,item.destination))).digest("hex"),item.content.sha256);}
 await expect(page.getByText(/A proteção remota ainda precisa ser executada/)).toBeVisible();
  await expect(page.getByText("Cópia física concluída",{exact:true})).toBeVisible();
 await page.screenshot({path:join(root,"plano-copia-conferida.png"),fullPage:true});
 const planAudit=await new AxeBuilder({page}).withTags(["wcag2a","wcag2aa","wcag21aa"]).analyze();assert.equal(planAudit.violations.length,0,JSON.stringify(planAudit.violations.map(v=>({id:v.id,target:v.nodes.map(n=>n.target)}))));
 const library=await exerciseLibrary({page,invoke,root,original});
 await page.getByRole("button",{name:"Inventário de arquivos",exact:true}).click();await page.locator("button.global-content").filter({hasText:original.filename}).click();
 return {...library,captureGrouping:true,coverSeparateFromPreservation:true,splitUndo:true,burstPreservesAllCaptures:true,batchApproval:true,planApproval:true,physicalCopies:6,sourceDeletion:false,remoteVerified:false};
}
