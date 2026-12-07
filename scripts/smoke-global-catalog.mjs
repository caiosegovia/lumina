// Real Tauri/WebView2 bridge, isolated profile, read-only generated sources.
// Run after `npm run build` and `cargo build --manifest-path src-tauri/Cargo.toml`.
import { chromium, expect } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";
import { createServer } from "node:net";
import { spawn } from "node:child_process";
import { createHash, randomUUID } from "node:crypto";
import { readFileSync, mkdirSync, writeFileSync, realpathSync } from "node:fs";
import { resolve, dirname, join, relative, isAbsolute } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import assert from "node:assert/strict";
import { exerciseCaptureAndCopy } from "./smoke-capture-copy.mjs";

const readJson = path => JSON.parse(readFileSync(path, "utf8"));
const fixtureRoot = resolve("artifacts/media-test-cases");
const manifestPath = realpathSync(readJson(join(fixtureRoot, "latest.json")).manifest);
const fixtureRelative = relative(fixtureRoot, manifestPath);
assert(!fixtureRelative.startsWith("..") && !isAbsolute(fixtureRelative));
const mediaRoot = dirname(manifestPath), manifest = readJson(manifestPath);
const root = resolve(`artifacts/global-catalog/desktop-${Date.now()}-${randomUUID()}`);
const profile = join(root, "profile"), legacy = join(profile, "Lumina/library.json");
mkdirSync(dirname(legacy), { recursive: true });
writeFileSync(legacy, "legacy-file-preserved");
const fingerprints = () => manifest.files.map(file => {
  const full = realpathSync(join(mediaRoot, file.path));
  const within = relative(mediaRoot, full);
  assert(!within.startsWith("..") && !isAbsolute(within));
  return [file.path, createHash("sha256").update(readFileSync(full)).digest("hex")];
});
const before = fingerprints();
const debugPort = await new Promise((done, fail) => {
  const server = createServer(); server.once("error", fail);
  server.listen(0, "127.0.0.1", () => { const { port } = server.address(); server.close(error => error ? fail(error) : done(port)); });
});
let browser, app;
const errors = [];
try {
  const exe = resolve("src-tauri/target/debug/lumina.exe");
  app = spawn(exe, [], { cwd: dirname(exe), windowsHide: true, env: {
    ...process.env, LUMINA_DATA_DIR: profile, WEBVIEW2_USER_DATA_FOLDER: join(root, "webview"),
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${debugPort}`,
  } });
  app.on("error", error => errors.push(String(error)));
  for (let attempt = 0; attempt < 80; attempt++) {
    try { browser = await chromium.connectOverCDP(`http://127.0.0.1:${debugPort}`, { timeout: 500 }); break; }
    catch { if (app.exitCode != null) throw Error(`App exited ${app.exitCode}`); await delay(250); }
  }
  assert(browser, "WebView2 debugging connection not available");
  const context = browser.contexts()[0];
  const page = context.pages()[0] || await context.waitForEvent("page");
  page.on("pageerror", error => errors.push(String(error)));
  await page.getByRole("button", { name: "Começar pelas fontes" }).click();
  await page.getByRole("button", { name: "Criar catálogo local" }).click();
  await expect(page.getByRole("heading", { name: "Fontes", exact: true })).toBeVisible();
  await page.getByRole("button",{name:"Inventário de arquivos",exact:true}).click();
  const invoke = (command, args) => page.evaluate(({ command, args }) => window.__TAURI_INTERNALS__.invoke(command, args), { command, args });
  for (const name of ["source-a", "source-b", "source-c"]) {
    const sourceId = await invoke("register_global_source", { path: join(mediaRoot, "sources", name), name });
    await invoke("start_global_inventory", { sourceId, resumeId: null });
    await expect.poll(async () => (await invoke("list_global_sources")).find(s => s.id === sourceId)?.run?.state, { timeout: 30000 }).toBe("completed");
  }
  const status = await invoke("global_catalog_status");
  assert.deepEqual([status.sources, status.contents, status.occurrences, status.duplicateGroups, status.additionalCopies], [3, 14, 23, 6, 9]);
  await page.reload();
  await expect(page.getByText("Organize suas fontes")).toBeVisible();
  await page.getByRole("button", { name: /source-a.*Análise concluída/ }).click();
  await page.getByLabel("Mostrar apenas conteúdos com cópias idênticas").check();
  await page.getByRole("button", { name: /5 cópias idênticas/ }).click();
  await page.getByText("Locais nas fontes",{exact:true}).click();
  await expect(page.getByRole("region", { name: "Locais do conteúdo" }).getByRole("article")).toHaveCount(5);
  await page.getByText("Locais nas fontes",{exact:true}).click();
  const image=page.getByRole("img",{name:"Prévia de IMG_0001.jpg"});
  await expect(image).toBeVisible();
  await expect.poll(()=>image.evaluate(element=>element.naturalWidth),{timeout:30000}).toBeGreaterThan(0);
  const photoPreparation=await invoke("prepare_global_preview",{contentId:(await invoke("list_global_contents",{sourceId:null,after:0,duplicatesOnly:true})).items.find(c=>c.copies===5).id});
  assert(photoPreparation.inspection.fields.some(f=>f.key==="width"));
  await page.getByRole("button",{name:/VID_0001.mp4.*2 cópias idênticas/}).click();
  const video=page.getByLabel("Reproduzir VID_0001.mp4");
  await expect(video).toBeVisible();
  await expect.poll(()=>video.evaluate(element=>({width:element.videoWidth,duration:element.duration>0,error:element.error?.code})),{timeout:30000}).toMatchObject({duration:true,error:undefined});
  await video.evaluate(element=>element.play());
  await expect.poll(()=>video.evaluate(element=>element.currentTime),{timeout:10000}).toBeGreaterThan(0);
  await video.evaluate(element=>element.pause());
  await page.getByRole("button",{name:/IMG_0001.jpg.*5 cópias idênticas/}).click();
  await expect(image).toBeVisible();
  await expect.poll(()=>image.evaluate(element=>element.naturalWidth)).toBeGreaterThan(0);
  // Review through the rendered controls and the real SQLite/Tauri bridge.
  const all = (await invoke("list_global_contents", { sourceId:null,after:0,duplicatesOnly:false })).items;
  const find = name => all.find(c=>c.sha256===manifest.files.find(f=>f.contentId===name).sha256);
  const original=find("photo-original"), small=find("photo-small");
  await page.getByRole("button",{name:"Atualizar sugestões",exact:true}).click();
  await expect.poll(async()=>(await invoke("global_review",{contentId:original.id,after:0,otherId:null})).indexed,{timeout:30000}).toBe(10);
  await page.getByRole("button",{name:"Preservar no acervo",exact:true}).click();
  await expect.poll(async()=>(await invoke("global_review",{contentId:original.id,after:0,otherId:null})).decision).toBe("preserve");
  await page.reload();
  await page.getByRole("button",{name:/IMG_0001.jpg.*5 cópias idênticas/}).click();
  await expect(page.getByRole("button",{name:/Preservar no acervo/,exact:false}).filter({hasText:"✓"})).toHaveAttribute("aria-pressed","true");
  await page.locator(".review-candidate").filter({has:page.getByText(small.filename,{exact:true})}).getByRole("button").click();
  const comparator=page.getByRole("dialog",{name:"Comparar versões"});
  await expect(comparator).toBeVisible();
  const comparedImages=comparator.getByRole("img");
  await expect(comparedImages).toHaveCount(2);
  await expect.poll(()=>comparedImages.evaluateAll(items=>items.every(item=>item.naturalWidth>0)),{timeout:30000}).toBe(true);
  await comparator.getByLabel("Zoom sincronizado").fill("2");
  await comparator.getByRole("group",{name:`Mover prévia de ${original.filename}`}).press("ArrowRight");
  assert(await comparedImages.evaluateAll(items=>items[0].style.transform===items[1].style.transform&&items[0].style.transform.includes("scale(2)")));
  await comparator.getByRole("region",{name:`Direita: ${small.filename}`}).getByRole("button",{name:"Não incluir no acervo",exact:true}).click();
  await expect.poll(async()=>(await invoke("global_review",{contentId:small.id,after:0,otherId:null})).decision).toBe("exclude");
  await expect(comparator.getByRole("button",{name:"Vincular como versões"})).toBeEnabled();
  await comparator.getByRole("button",{name:"Vincular como versões"}).click();
  await expect(comparator.getByText("Versões vinculadas",{exact:true})).toBeVisible();
  await comparator.getByRole("button",{name:"São capturas diferentes"}).click();
  await expect(comparator.getByText("Capturas diferentes",{exact:true})).toBeVisible();
  await page.setViewportSize({width:1500,height:1050});
  await comparator.evaluate(element=>{element.scrollTop=0;});
  assert(await comparator.evaluate(element=>Math.abs(element.getBoundingClientRect().top)<1&&Math.abs(element.getBoundingClientRect().height-window.innerHeight)<1),"Comparator must fill the window");
  await page.screenshot({path:join(root,"comparacao-fotos.png")});
  const compareAudit=await new AxeBuilder({page}).withTags(["wcag2a","wcag2aa","wcag21aa"]).analyze();
  assert.equal(compareAudit.violations.length,0,JSON.stringify(compareAudit.violations.map(v=>({id:v.id,nodes:v.nodes.map(n=>n.target)}))));
  await comparator.getByRole("button",{name:"Fechar comparação"}).click();
  await page.getByRole("button",{name:"Desfazer última escolha"}).click();
  await expect.poll(async()=>(await invoke("global_review",{contentId:original.id,after:0,otherId:small.id})).comparisonRelation).toBe("linked");
  await page.getByText("Histórico deste conteúdo",{exact:true}).click();
  await expect(page.getByText("Escolha desfeita",{exact:true})).toBeVisible();
  // Manual video selection must remain available without poster-based matching.
  await page.getByRole("button",{name:/Todas as fontes analisadas.*Comparação global/}).click();
  const videoOriginal=find("video-original"), videoReduced=find("video-recompressed");
  await page.locator("button.global-content").filter({hasText:videoOriginal.filename}).click();
  await page.getByRole("button",{name:"Escolher outro arquivo para comparar"}).click();
  await page.locator("button.global-content").filter({hasText:videoReduced.filename}).click();
  const leftVideo=comparator.getByLabel(`Comparação de ${videoOriginal.filename}`), rightVideo=comparator.getByLabel(`Comparação de ${videoReduced.filename}`);
  await expect.poll(()=>leftVideo.evaluate(v=>v.duration>0&&v.videoWidth>0),{timeout:30000}).toBe(true);
  await expect.poll(()=>rightVideo.evaluate(v=>v.duration>0&&v.videoWidth>0),{timeout:30000}).toBe(true);
  await comparator.getByRole("button",{name:"Reproduzir os dois"}).click();
  await expect.poll(()=>leftVideo.evaluate(v=>v.currentTime)).toBeGreaterThan(.2);
  await expect.poll(()=>rightVideo.evaluate(v=>v.currentTime)).toBeGreaterThan(.2);
  await comparator.getByRole("button",{name:"Pausar os dois"}).click();
  await comparator.getByLabel("Posição sincronizada").fill("4");
  await expect.poll(()=>leftVideo.evaluate(v=>Math.abs(v.currentTime-4)<.1)).toBe(true);
  await expect.poll(()=>rightVideo.evaluate(v=>Math.abs(v.currentTime-4)<.1)).toBe(true);
  await comparator.evaluate(element=>{element.scrollTop=0;});
  await page.screenshot({path:join(root,"comparacao-videos.png")});
  await comparator.getByRole("button",{name:"Fechar comparação"}).click();
  await page.locator("button.global-content").filter({hasText:original.filename}).click();
  await expect(image).toBeVisible();
  const workflow=await exerciseCaptureAndCopy({page,invoke,find,root});
  await expect(image).toBeVisible();
  const audits = [];
  for (const theme of ["claro", "escuro"]) {
    await page.getByRole("button", { name: `Usar tema ${theme}` }).click();
    await page.setViewportSize({ width: 1400, height: 1000 });
    await page.screenshot({ path: join(root, `${theme}.png`), fullPage: true });
    const audit = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21aa"]).analyze();
    audits.push({ theme, violations: audit.violations.map(v => ({ id: v.id, impact: v.impact, nodes: v.nodes.map(n => ({ target: n.target, summary: n.failureSummary })) })) });
  }
  await page.setViewportSize({ width: 780, height: 900 });
  await page.screenshot({ path: join(root, "narrow.png"), fullPage: true });
  assert(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), "Horizontal overflow");
  assert.deepEqual(fingerprints(), before);
  assert.equal(readFileSync(legacy, "utf8"), "legacy-file-preserved");
  writeFileSync(join(root, "result.json"), JSON.stringify({ status, photoPreview:true,videoPlayback:true,metadataProvenance:true,reviewPersistence:true,reviewUndo:true,manualRelations:true,syncedPhotoZoom:true,syncedVideoPlayback:true,sourcesUnchanged: true, legacyUnchanged: true,workflow,centralCopies:workflow.physicalCopies, cloudOperations: 0, audits, errors }, null, 2));
  assert.deepEqual(errors, []);
  assert(audits.every(a => a.violations.length === 0), "Accessibility violations; see result.json");
  console.log(JSON.stringify({ passed: true, result: join(root, "result.json") }));
} finally {
  await browser?.close().catch(() => {});
  app?.kill();
}
