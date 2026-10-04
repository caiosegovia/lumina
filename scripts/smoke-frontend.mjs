// Functional + geometry review. Run against Vite; packaged tests use real IPC separately.
import { chromium, expect } from '@playwright/test';
import { mkdirSync } from 'node:fs';
import assert from 'node:assert/strict';
const root='artifacts/0.30/frontend';
mkdirSync(root,{recursive:true});
const server=process.argv.includes('--serve')?await (await import('vite')).createServer({server:{host:'127.0.0.1',port:1420,strictPort:true}}):undefined;
await server?.listen();
const browser=await chromium.launch({...process.env.CI?{}:{channel:'msedge'},headless:true});
try {
  for(const [width,height,scale] of [[1400,900,1],[1100,700,1.25],[1000,700,1.5],[800,560,1.25],[760,520,1],[667,467,1.5],[430,932,1],[360,740,1]]) {
    if(process.env.SMOKE_WIDTH && width!==Number(process.env.SMOKE_WIDTH))continue;
    if(process.env.SMOKE_NARROW && width>=1000)continue;
    for(const theme of ['light','dark']) {
      const page=await browser.newPage({viewport:{width,height},deviceScaleFactor:scale,colorScheme:theme});
      await page.addInitScript(value=>localStorage.setItem('lumina-theme',value),theme);
      const errors=[];
      page.on('pageerror',e=>errors.push(String(e)));
      await page.goto('http://127.0.0.1:1420');
      await expect.poll(()=>page.evaluate(()=>document.documentElement.dataset.theme)).toBe(theme);
      await page.getByLabel('Pasta-mestre').waitFor();
      const geometry=async(label)=>{
        const sizes=await page.evaluate(()=>{const shell=document.querySelector('.app-shell'),aside=shell?.querySelector(':scope > aside'),main=shell?.querySelector(':scope > main'),nav=aside?.querySelector('nav');return{viewport:innerWidth,document:document.documentElement.scrollWidth,form:document.querySelector('.gallery-search')?.getBoundingClientRect().height,columns:shell?getComputedStyle(shell).gridTemplateColumns:undefined,navDisplay:nav?getComputedStyle(nav).display:undefined,navScroll:nav?.scrollWidth,navClient:nav?.clientWidth,navItems:nav?[...nav.querySelectorAll('button')].map(e=>{const r=e.getBoundingClientRect(),n=nav.getBoundingClientRect();return{left:r.left,right:r.right,inside:r.left>=n.left-1&&r.right<=n.right+1,visible:getComputedStyle(e).visibility!=='hidden'&&getComputedStyle(e).display!=='none'}}):[],aside:aside?.getBoundingClientRect().toJSON(),main:main?.getBoundingClientRect().toJSON()}});
        if(sizes.document>sizes.viewport+1) {
          console.log(await page.evaluate(()=>[...document.querySelectorAll('main *')].filter(e=>e.getBoundingClientRect().right>innerWidth).map(e=>({tag:e.tagName,class:e.className,right:e.getBoundingClientRect().right})).slice(0,25)));
          await page.screenshot({path:`${root}/overflow-${width}-${theme}.png`,fullPage:true});
        }
        assert(sizes.document<=sizes.viewport+1,`${label}: page overflow ${JSON.stringify(sizes)}`);
        if(width<=600&&sizes.aside)assert(sizes.aside.width>=sizes.viewport-1&&sizes.main.left<1&&sizes.aside.height<240&&sizes.navDisplay==='grid'&&sizes.navScroll<=sizes.navClient&&sizes.navItems.length===9&&sizes.navItems.every(item=>item.inside&&item.visible),`${label}: compact navigation did not expose all nine sections ${JSON.stringify(sizes)}`);
        if(sizes.form)assert(sizes.form<=50,`${label}: search height ${sizes.form}`);
        const contrast=await page.evaluate(()=>{
          const parse=value=>{const m=value.match(/rgba?\(([^)]+)\)/);if(!m)return null;const c=m[1].split(/[ ,/]+/).filter(Boolean).map(Number);return c.length>=3?[c[0],c[1],c[2],c[3]??1]:null};
          const lum=color=>{const v=color.slice(0,3).map(x=>x/255).map(x=>x<=.04045?x/12.92:((x+.055)/1.055)**2.4);return .2126*v[0]+.7152*v[1]+.0722*v[2]};
          const ratio=(a,b)=>{const x=lum(a),y=lum(b);return(Math.max(x,y)+.05)/(Math.min(x,y)+.05)};
          const blend=(front,back)=>front.slice(0,3).map((x,i)=>x*front[3]+back[i]*(1-front[3]));
          const failures=[];
          for(const el of document.querySelectorAll('button,input,select,textarea')){
            const rect=el.getBoundingClientRect(),style=getComputedStyle(el),tag=el.tagName.toLowerCase();
            const text=tag==='select'?el.selectedOptions?.[0]?.textContent?.trim():tag==='input'||tag==='textarea'?(el.placeholder||el.value||'').trim():el.innerText?.trim();
            if(!text||rect.width<1||rect.height<1||style.display==='none'||style.visibility==='hidden')continue;
            if(el.closest('.media-card,.media-main,.media-placeholder,.preview-tools,.selection-check,.icon-only'))continue;
            const fg=parse(style.color);if(!fg)continue;
            const ancestors=[];for(let n=el;n;n=n.parentElement)ancestors.push(n);
            let bg=[255,255,255];
            for(const n of ancestors.reverse()){const c=parse(getComputedStyle(n).backgroundColor);if(c&&c[3]>0)bg=blend(c,bg)}
            const foreground=blend(fg,bg),value=ratio(foreground,bg);
            if(value<4.5)failures.push({text:text.slice(0,50),className:String(el.className),ratio:Number(value.toFixed(2)),foreground:style.color,background:getComputedStyle(el).backgroundColor});
          }
          return failures;
        });
        assert.deepEqual(contrast,[],`${label}: button text contrast below 4.5:1 ${JSON.stringify(contrast)}`);
      };
      await page.screenshot({path:`${root}/${width}-${theme}-setup.png`,fullPage:true});
      await geometry('setup');
      await page.getByLabel('Pasta-mestre').fill('D:\\Synthetic\\Master');
      await page.getByLabel('Pasta de backup').fill('E:\\Synthetic\\Replica');
      await page.getByRole('button',{name:/Criar biblioteca/}).click();
      await page.locator('aside nav').waitFor();
      for(const section of ['Visão geral','Biblioteca','Descobrir','Revisão','Fontes','Duplicatas','Álbuns','Atividade','Proteção']) {
        const nav=page.locator('aside nav').getByRole('button',{name:new RegExp(`^${section}`)});
        if(!await nav.count())throw Error(`Navigation missing: ${section}`);
        await nav.click();
        await page.waitForTimeout(400);
        await geometry(section);
        await page.screenshot({path:`${root}/${width}-${theme}-${section}.png`,fullPage:true});
      }
      await page.getByRole('button',{name:'Biblioteca',exact:true}).click();
      await page.getByRole('button',{name:'Abrir detalhes de IMG_2401.JPG',exact:true}).waitFor();
      await page.evaluate(async()=>{
        const {api}=await import('/src/api.ts');
        const original=api.gallery;
        api.gallery=async(...args)=>{await new Promise(r=>setTimeout(r,args[0].query==='Canon'?900:200));return original(...args)};
      });
      const input=page.getByLabel('Buscar na galeria');
      await input.fill('Canon');
      await input.press('Enter');
      await expect(page.locator('.gallery-query-status')).toContainText('Buscando');
      await geometry('loading');
      await page.screenshot({path:`${root}/${width}-${theme}-loading.png`});
      await input.fill('DJI');
      await page.getByRole('button',{name:'Buscar',exact:true}).click();
      await expect(page.locator('.gallery-query-status')).toContainText('4 resultados');
      await page.waitForTimeout(1000);
      await expect(page.locator('.gallery-query-status')).toContainText('4 resultados');
      await page.getByRole('button',{name:/^Fotos/}).click();
      await expect(page.locator('.gallery-query-status')).toContainText('3 resultados');
      await page.getByRole('button',{name:'Remover filtro Fotos',exact:true}).click();
      await expect(page.locator('.gallery-query-status')).toContainText('4 resultados');
      await input.fill('not-a-real-file'); await input.press('Enter');
      await expect(page.getByRole('heading',{name:'Nenhum resultado encontrado'})).toBeVisible();
      await page.getByRole('button',{name:'Limpar busca e filtros'}).click();
      await expect(page.locator('.gallery-query-status')).toContainText('18 resultados');
      await page.getByRole('button',{name:'Visão em lista'}).click();
      await geometry('list');
      await page.getByRole('button',{name:'Abrir detalhes de IMG_2401.JPG',exact:true}).click();
      await geometry('inspector');
      await page.screenshot({path:`${root}/${width}-${theme}-inspector.png`});
      await page.getByRole('button',{name:'Fechar detalhes',exact:true}).click();
      await page.keyboard.press('Control+f'); await expect(input).toBeFocused();
      await input.fill('DJI'); await input.press('Enter');
      await expect(page.locator('.gallery-query-status')).toContainText('4 resultados');
      await input.press('Escape');
      await expect(page.locator('.gallery-query-status')).toContainText('18 resultados');
      assert.deepEqual(errors,[]);
      console.log(`PASS frontend + search ${width}x${height} DPR ${scale} ${theme}`);
      await page.close();
    }
  }
  // Verify that System follows live OS changes, while an explicit choice stays pinned.
  {
    const page=await browser.newPage({viewport:{width:1100,height:750},colorScheme:'light'});
    await page.goto('http://127.0.0.1:1420');
    await page.evaluate(()=>localStorage.removeItem('lumina-theme'));
    await page.reload();
    await page.getByLabel('Pasta-mestre').fill('D:\\Synthetic\\Master');
    await page.getByLabel('Pasta de backup').fill('E:\\Synthetic\\Replica');
    await page.getByRole('button',{name:/Criar biblioteca/}).click();
    await page.locator('aside nav').waitFor();
    await page.getByRole('button',{name:'Seguir tema do Windows'}).click();
    assert.equal(await page.evaluate(()=>document.documentElement.dataset.theme),'light');
    assert.equal(await page.evaluate(()=>localStorage.getItem('lumina-theme')),'system');
    await page.emulateMedia({colorScheme:'dark'});
    await expect.poll(()=>page.evaluate(()=>document.documentElement.dataset.theme)).toBe('dark');
    await page.getByRole('button',{name:'Usar tema claro'}).click();
    await page.emulateMedia({colorScheme:'light'});
    await page.emulateMedia({colorScheme:'dark'});
    assert.equal(await page.evaluate(()=>document.documentElement.dataset.theme),'light');
    await page.close();
  }
  // Exercise the Windows high-contrast/forced-colors palette without disabling
  // user-agent color substitution.
  {
    const page=await browser.newPage({viewport:{width:1000,height:700},forcedColors:'active'});
    await page.goto('http://127.0.0.1:1420');
    assert.equal(await page.evaluate(()=>matchMedia('(forced-colors: active)').matches),true);
    await page.getByLabel('Pasta-mestre').fill('D:\\Synthetic\\Master');
    await page.getByLabel('Pasta de backup').fill('E:\\Synthetic\\Replica');
    await page.getByRole('button',{name:/Criar biblioteca/}).click();
    await page.locator('aside nav').waitFor();
    for(const section of ['Visão geral','Biblioteca','Descobrir','Revisão','Fontes','Duplicatas','Álbuns','Atividade','Proteção']){
      await page.locator('aside nav').getByRole('button',{name:new RegExp(`^${section}`)}).click();
      const width=await page.evaluate(()=>document.documentElement.scrollWidth);
      assert(width<=1001,`forced colors ${section}: horizontal overflow ${width}`);
    }
    console.log('PASS all sections in forced-colors');
    await page.close();
  }
} finally {await browser.close();await server?.close()}
