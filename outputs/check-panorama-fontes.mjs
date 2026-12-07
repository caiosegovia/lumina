import {chromium,expect} from '@playwright/test';
import {pathToFileURL} from 'node:url';

const browser=await chromium.launch({channel:'msedge',headless:true});
const url=pathToFileURL('C:/Users/caiog/Desktop/DEV/lumina/outputs/panorama-fontes-lumina-preview.html').href;
const errors=[];
try{
 const context=await browser.newContext({viewport:{width:1400,height:1200}});
 const page=await context.newPage();page.on('pageerror',e=>errors.push(e.message));await page.goto(url);
 const frame=page.frameLocator('iframe'),root=frame.locator('#lumina-panorama');
 const action=a=>frame.locator(`[data-act="${a}"]`),source=id=>frame.locator(`[data-source="${id}"]`);
 const state=()=>root.evaluate(()=>window.openai.widgetState.privateContent.state);
 async function totals(o,u,n){await expect(frame.locator('[data-stat="occurrences"]')).toHaveText(o);await expect(frame.locator('[data-stat="contents"]')).toHaveText(u);await expect(frame.locator('[data-stat="sources"]')).toHaveText(`${n} / 10`);}
 async function screen(name,targetPage=page,targetRoot=root){await targetRoot.evaluate(()=>{document.documentElement.scrollTop=0;document.body.scrollTop=0});const height=await targetRoot.evaluate(()=>document.body.scrollHeight+25);await targetPage.locator('iframe').evaluate((el,h)=>{el.style.setProperty('height',h+'px','important');el.style.setProperty('max-height','none','important');},height);await targetPage.setViewportSize({width:targetPage.viewportSize().width,height:Math.min(height+50,6000)});await targetPage.evaluate(()=>window.scrollTo(0,0));await targetRoot.screenshot({path:`outputs/${name}`});}
 await totals('0','0',0);await expect(frame.locator('.lp-source')).toHaveCount(10);await expect(frame.locator('.lp-work')).toContainText('Conteúdo desconhecido');
 await action('analyze').click();await totals('1.000','1.000',1);
 await action('confirm').click();expect((await state()).keep).toEqual(['base']);
 await action('approve').click();await expect(action('copy')).toBeEnabled();await action('copy').click();await expect(frame.locator('[data-central]')).toContainText('1.000 conteúdos');
 await source('hd1').click();await action('analyze').click();await totals('11.000','10.499',2);
 await expect(frame.locator('[data-plan-new]')).toHaveText('9.499 conteúdos');await expect(frame.locator('[data-plan-reuse]')).toHaveText('501 conteúdos');
 await expect(frame.locator('[data-version="base"] summary')).toHaveText('2 locais conhecidos');await expect(action('confirm')).toHaveCount(0);
 const history=(await state()).history.length;await action('analyze').click();await totals('11.000','10.499',2);expect((await state()).history).toHaveLength(history);
 await action('approve').click();await action('copy').click();await expect(frame.locator('[data-central]')).toContainText('10.499 conteúdos');
 await frame.locator('[data-batch="simple"]').click();await expect(frame.locator('[data-sample] .lp-row')).toHaveCount(6);const first=await frame.locator('[data-sample]').textContent();await action('next').click();expect(await frame.locator('[data-sample]').textContent()).not.toBe(first);
 await source('pc1').click();await action('analyze').click();await totals('16.001','10.500',3);expect((await state()).keep).toEqual(['base']);
 await frame.locator('[data-batch="capture"]').click();await expect(frame.locator('[data-group]')).toContainText('Nova edição encontrada');await expect(frame.locator('[data-version="base"] summary')).toHaveText('3 locais conhecidos');
 await action('confirm').click();expect((await state()).keep).toEqual(['base','edit']);await expect(frame.locator('[data-plan-new]')).toHaveText('1 conteúdo');await action('approve').click();await action('copy').click();
 await source('card').click();await expect(action('confirm')).toHaveCount(0);await totals('16.001','10.500',3);await expect(frame.locator('[data-plan-new]')).toHaveText('0 conteúdos');
 await source('hd2').click();await action('analyze').click();await totals('26.002','15.001',4);expect((await state()).keep).toEqual(['base','edit']);await expect(action('copy')).toBeDisabled();
 // Independent simple items proceed while the affected group remains unresolved.
 await expect(frame.locator('[data-plan-new]')).toHaveText('4.500 conteúdos');await action('approve').click();await action('copy').click();await expect(frame.locator('[data-central]')).toContainText('15.000 conteúdos');
 const before=await state();await action('confirm').click();const after=await state();expect(after.keep).toEqual(['original','edit']);expect(after.local).toEqual(before.local);expect(after.localSpecial).toEqual(before.localSpecial);expect(after.localSpecial).toContain('base');expect(after.approved).toBeNull();await expect(action('copy')).toBeDisabled();
 await expect(frame.locator('[data-plan-new]')).toHaveText('1 conteúdo');await action('approve').click();await action('copy').click();await expect(frame.locator('[data-central]')).toContainText('15.001 conteúdos');
 await expect(frame.locator('.lp-footer')).toContainText('0 conferidos no Drive');await expect(frame.locator('.lp-footer')).toContainText('nenhuma fonte liberada');
 await action('connection').click();await expect(action('analyze')).toBeDisabled();await expect(frame.locator('.lp-work')).toContainText('dados históricos');const offlineState=await state();await action('connection').click();expect((await state()).analyzed).toEqual(offlineState.analyzed);await totals('26.002','15.001',4);
 // Exact decisions survive source filters, refresh, persistence and unknown slots.
 for(const id of ['card','hd1','pc1','hd2','cardB','pc2']){await source(id).click();await totals('26.002','15.001',4);expect((await state()).keep).toEqual(['original','edit']);}
 await expect(frame.locator('.lp-work')).toContainText('Conteúdo desconhecido');await expect(action('analyze')).toHaveCount(0);
 await source('hd2').click();await action('analyze').click();await totals('26.002','15.001',4);
 const bytes=await root.evaluate(()=>new TextEncoder().encode(JSON.stringify(window.openai.widgetState)).length);expect(bytes).toBeLessThan(16*1024);
 await page.reload();await expect(frame.locator('[data-version="original"]')).toContainText('Guardar');await totals('26.002','15.001',4);await expect(frame.locator('[data-central]')).toContainText('15.001 conteúdos');
 await frame.locator('select[data-theme]').selectOption('dark');await screen('panorama-fontes-escuro.png');await frame.locator('select[data-theme]').selectOption('light');await screen('panorama-fontes-claro.png');
 await page.setViewportSize({width:320,height:1200});
 for(const id of ['hd2','cardB','pc1']){await source(id).click();for(const batch of ['capture','simple']){if(await frame.locator(`[data-batch="${batch}"]`).count())await frame.locator(`[data-batch="${batch}"]`).click();expect(await root.evaluate(el=>el.scrollWidth>el.clientWidth+1)).toBe(false);}}
 await source('hd2').click();await frame.locator('[data-batch="capture"]').click();await screen('panorama-fontes-320.png');
 await frame.locator('select[data-theme]').selectOption('system');await page.emulateMedia({colorScheme:'dark'});await expect.poll(()=>frame.locator('.lp-app').evaluate(el=>getComputedStyle(el).color)).toBe('rgb(229, 234, 240)');await page.emulateMedia({colorScheme:'light'});await expect.poll(()=>frame.locator('.lp-app').evaluate(el=>getComputedStyle(el).color)).toBe('rgb(36, 48, 57)');
 // Independent arithmetic and different entry order: exactly the same global inventory.
 const expected=new Set();let occurrenceCount=0;
 for(const [start,end,extra]of [[1,1000,null],[500,10499,null],[100,5099,'edit'],[5000,14999,'original']]){for(let i=start;i<=end;i++){expected.add(i===650?'base':i);occurrenceCount++;}if(extra){expected.add(extra);occurrenceCount++;}}
 expect(occurrenceCount).toBe(26002);expect(expected.size).toBe(15001);
 const other=await browser.newContext(),page2=await other.newPage();page2.on('pageerror',e=>errors.push(e.message));await page2.goto(url);const f2=page2.frameLocator('iframe');
 for(const id of ['hd2','pc1','hd1','card']){await f2.locator(`[data-source="${id}"]`).click();await f2.locator('[data-act="analyze"]').click();}
 await expect(f2.locator('[data-stat="contents"]')).toHaveText('15.001');await expect(f2.locator('[data-stat="occurrences"]')).toHaveText('26.002');await f2.locator('[data-act="confirm"]').click();expect(await f2.locator('#lumina-panorama').evaluate(()=>window.openai.widgetState.privateContent.state.keep)).toEqual(['original','edit']);
 // The decision remains discoverable even while browsing the simple batch.
 const reviewPage=await context.newPage();reviewPage.on('pageerror',e=>errors.push(e.message));
 await reviewPage.goto(pathToFileURL('C:/Users/caiog/Desktop/DEV/lumina/outputs/revisao-nova-versao-lumina-preview.html').href);
 const rf=reviewPage.frameLocator('iframe'),rr=rf.locator('#lumina-panorama');
 await expect(rf.locator('[data-sample]')).toBeVisible();await expect(rf.locator('[data-attention]')).toContainText('Nova edição encontrada');
 await rf.locator('select[data-theme]').selectOption('dark');await screen('revisao-edicao-aviso-escuro.png',reviewPage,rr);
 await rf.locator('[data-act="review-change"]').click();
 await screen('revisao-edicao-comparacao-escuro.png',reviewPage,rr);
 await expect(rf.locator('[data-version="base"] .lp-version-role')).toHaveText('JÁ ESCOLHIDA POR VOCÊ');
 await expect(rf.locator('[data-version="edit"] .lp-version-role')).toHaveText('ENCONTRADA AGORA');
 let rs=await rr.evaluate(()=>window.openai.widgetState.privateContent.state);expect(rs.keep).toEqual(['base']);expect(rs.localSpecial).toEqual(['base']);
 await rf.locator('[data-act="defer"]').click();await expect(rf.locator('[data-attention]')).toHaveAttribute('data-pending','true');rs=await rr.evaluate(()=>window.openai.widgetState.privateContent.state);expect(rs.seen).toEqual(['base']);expect(rs.keep).toEqual(['base']);expect(rs.approved).toBeNull();
 await rf.locator('[data-act="review-change"]').click();await rf.locator('[data-act="confirm"]').click();
 await expect(rf.locator('[data-attention]')).toContainText('Edição aprovada');await expect(rf.locator('[data-act="review-change"]')).toHaveText('Ver escolha');
 rs=await rr.evaluate(()=>window.openai.widgetState.privateContent.state);expect(rs.keep).toEqual(['base','edit']);expect(rs.localSpecial).toEqual(['base']);expect(rs.approved).toBeNull();
 await reviewPage.reload();await expect(rf.locator('[data-attention]')).toContainText('Edição aprovada');
 await rf.locator('[data-source="hd2"]').click();await rf.locator('[data-act="analyze"]').click();await expect(rf.locator('[data-attention]')).toContainText('Original melhor encontrado');
 await rf.locator('select[data-theme]').selectOption('light');await screen('revisao-original-aviso-claro.png',reviewPage,rr);
 await reviewPage.setViewportSize({width:320,height:1200});expect(await rr.evaluate(el=>el.scrollWidth>el.clientWidth+1)).toBe(false);await rf.locator('[data-act="review-change"]').click();expect(await rr.evaluate(el=>el.scrollWidth>el.clientWidth+1)).toBe(false);await screen('revisao-original-320.png',reviewPage,rr);
 const physicalBefore=await rr.evaluate(()=>JSON.stringify(window.openai.widgetState.privateContent.state.local));
 await rf.locator('[data-act="review-change"]').click();await rf.locator('[data-act="confirm"]').click();
 rs=await rr.evaluate(()=>window.openai.widgetState.privateContent.state);expect(rs.keep).toEqual(['original','edit']);expect(rs.localSpecial).toEqual(['base']);expect(JSON.stringify(rs.local)).toBe(physicalBefore);
 await expect(rf.locator('[data-attention]')).toContainText('Original aprovado');
 // Separate preview must not reset the source-by-source panorama state.
 await page.reload();await totals('26.002','15.001',4);await expect(frame.locator('[data-central]')).toContainText('15.001 conteúdos');
 expect(errors).toEqual([]);console.log(`OK: inventário global, decisões compartilhadas, revisão descoberta pelo aviso, comparação antes/nova, adiar sem aprovar, confirmação persistente, cenário isolado, cópia única, persistência ${bytes} bytes, paginação, temas e 320px.`);
}finally{await browser.close();}
