import { chromium, expect } from '@playwright/test';
import { pathToFileURL } from 'node:url';

const browser=await chromium.launch({channel:'msedge',headless:true});
const url=pathToFileURL('C:/Users/caiog/Desktop/DEV/lumina/outputs/jornada-lumina-preview.html').href;
try {
  for(const newVersions of [false,true]){
    const context=await browser.newContext();
    const page=await context.newPage();
    const errors=[];page.on('pageerror',e=>errors.push(e.message));
    await page.goto(url);
    let frame=page.frameLocator('iframe');
    if(newVersions){
      await frame.locator('[data-action="review"]').click();
      await frame.locator('[data-action="confirm-versions"]').click();
    }
    await frame.locator('[data-view="plan"]').click();
    await expect(frame.locator('[data-action="copy"]')).toBeDisabled();
    await frame.locator('[data-action="approve"]').click();
    const expectedCopyState=newVersions?'enabled':'disabled';
    if(newVersions){
      await expect(frame.locator('[data-action="copy"]')).toBeEnabled();
      await expect(frame.locator('#lj-copy-status')).toContainText('36 MB em 2 conteúdos prontos para copiar');
    }else{
      await expect(frame.locator('[data-action="copy"]')).toBeDisabled();
      await expect(frame.locator('[data-action="copy"]')).toHaveText('Nenhuma cópia necessária');
      await expect(frame.locator('#lj-copy-status')).toContainText('já estão centralizados e conferidos');
      await expect(frame.locator('#lj-copy-status')).toContainText('volte à revisão');
      await expect(frame.locator('[data-action="copy"]')).toHaveAttribute('aria-describedby','lj-copy-status');
    }
    const snapshot=await frame.locator('#lumina-journey').evaluate(()=>({
      approved:window.openai.widgetState.privateContent.state.approved,
      revision:window.openai.widgetState.privateContent.state.revision,
      preserved:window.openai.widgetState.modelContent.versoesEscolhidas,
      local:window.openai.widgetState.modelContent.copiasFisicas,
    }));
    console.log(JSON.stringify({scenario:newVersions?'grupo novo confirmado':'somente conteúdo já existente',button:expectedCopyState,...snapshot}));
    await expect.poll(()=>page.evaluate(()=>Object.keys(localStorage).some(k=>k.startsWith('codex:visualization-widget-state-v2:')))).toBe(true);
    await page.reload();frame=page.frameLocator('iframe');
    await expect(frame.locator('[data-action="approve"]')).toHaveText('Plano aprovado');
    if(newVersions)await expect(frame.locator('[data-action="copy"]')).toBeEnabled();
    else await expect(frame.locator('[data-action="copy"]')).toBeDisabled();
    if(errors.length)throw new Error(errors.join('\n'));
    await context.close();
  }
} finally {await browser.close();}
