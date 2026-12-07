// Extends the isolated native scenario. All videos are generated here.
import {expect} from '@playwright/test';
import {spawnSync} from 'node:child_process';
import {mkdirSync,readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {join,resolve} from 'node:path';
import assert from 'node:assert/strict';

export async function exerciseVideoAndBackups({page,invoke,root,audit}){
 const sourcePath=join(root,'video-source');mkdirSync(sourcePath);
 const ffmpeg=args=>{const run=spawnSync(resolve('src-tauri/tools/ffmpeg.exe'),['-v','error','-nostdin',...args],{windowsHide:true,encoding:'utf8',timeout:30000});assert.equal(run.status,0,run.stderr);};
 const originalPath=join(sourcePath,'video-original.mp4');
 ffmpeg(['-f','lavfi','-i','testsrc2=size=128x96:rate=12:duration=4','-f','lavfi','-i','sine=frequency=400:duration=4:sample_rate=8000','-c:v','libx264','-threads','1','-preset','ultrafast','-crf','18','-c:a','aac','-shortest',originalPath]);
 for(const [name,filters] of [['video-recompression.mp4',['-af','anull']],['video-audio.mp4',['-af','volume=0.1']],['video-edited.mp4',['-vf',"drawbox=x=0:y=0:w=iw:h=ih:color=white:t=fill:enable='between(t,2.5,3)'",'-af','anull']]]){
  ffmpeg(['-i',originalPath,'-c:v','libx264','-threads','1','-preset','ultrafast','-crf','24','-c:a','aac',...filters,join(sourcePath,name)]);
 }
 const names=['video-original.mp4','video-recompression.mp4','video-audio.mp4','video-edited.mp4'];
 const hashes=()=>names.map(name=>createHash('sha256').update(readFileSync(join(sourcePath,name))).digest('hex'));const before=hashes();
 const source=await invoke('register_global_source',{path:sourcePath,name:'Synthetic temporal videos'});
 await invoke('start_global_inventory',{sourceId:source,resumeId:null});
 await expect.poll(async()=>(await invoke('list_global_sources')).find(s=>s.id===source)?.run?.state,{timeout:30000}).toBe('completed');
 await page.reload();await page.getByRole('button',{name:/Synthetic temporal videos.*Análise concluída/}).click();
 await page.getByRole('button',{name:'Revisar capturas',exact:true}).click();
 const index=page.getByRole('region',{name:'Análise dos vídeos das fontes'});
 await index.getByRole('button',{name:'Analisar vídeos deste contexto'}).click();
 await expect(index.getByRole('button',{name:'Pausar análise de vídeos'})).toBeVisible();
 await index.getByRole('button',{name:'Pausar análise de vídeos'}).click();
 await expect(index).toContainText('Análise pausada');await audit('video-analysis-paused');
 await index.getByRole('button',{name:'Retomar análise de vídeos'}).click();
 await expect(index).toContainText('Análise concluída',{timeout:60000});await expect(index).toContainText('32 de 32 momentos');
 const contents=(await invoke('list_global_contents',{sourceId:source,after:0,duplicatesOnly:false})).items;
 const original=contents.find(c=>c.filename===names[0]);assert(original);
 const reports=[];
 for(const [name,classification] of [[names[1],'possible_recompression'],[names[2],'audio_change'],[names[3],'visual_change']]){
  const other=contents.find(c=>c.filename===name);const report=await invoke('global_video_report',{left:original.id,right:other.id});assert.equal(report.classification,classification,name);assert.equal(report.observations.length,8);reports.push({name,...report});
 }
 const review=await invoke('global_review',{contentId:original.id,after:0,otherId:null});assert(review.related.items.some(r=>r.content.filename===names[1]));assert.equal(review.decision,'pending');
 await page.getByRole('button',{name:'Inventário de arquivos',exact:true}).click();
 await page.locator('button.global-content').filter({hasText:original.filename}).click();
 await page.getByRole('button',{name:'Escolher outro arquivo para comparar'}).click();
 await page.locator('button.global-content').filter({hasText:names[1]}).click();
 const dialog=page.getByRole('dialog',{name:'Comparar versões'});
 await expect(dialog.getByRole('region',{name:'Evidências temporais dos vídeos'})).toContainText('Possível recompressão do vídeo completo');
 await expect(dialog.getByRole('table',{name:'Momentos amostrados'})).toBeVisible();
  assert(await dialog.evaluate(el=>{const r=el.getBoundingClientRect();return getComputedStyle(el).position==='fixed'&&Math.abs(r.top)<1&&Math.abs(r.height-innerHeight)<2;}));
 await expect(dialog.getByRole('button',{name:'Substituir versão atual no catálogo'})).toHaveCount(0);
 await audit('video-temporal-comparison');
 await dialog.getByRole('table',{name:'Momentos amostrados'}).scrollIntoViewIfNeeded();
 await page.screenshot({path:join(root,'video-evidence-detail.png')});
 await page.setViewportSize({width:780,height:1050});assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));await page.screenshot({path:join(root,'video-comparison-780.png')});await page.setViewportSize({width:1400,height:1050});
 await dialog.getByRole('button',{name:'Fechar comparação',exact:true}).click();
 await page.getByRole('button',{name:'Proteção e catálogo',exact:true}).click();
 const automatic=page.getByRole('region',{name:'Backup automático do catálogo'});
 await expect(automatic.getByLabel('Criar backups periódicos do catálogo')).not.toBeChecked();
 await automatic.getByLabel('Criar backups periódicos do catálogo').check();
 await automatic.getByLabel('Intervalo entre backups').selectOption('24');
 await automatic.getByLabel('Versões automáticas locais a manter').selectOption('3');
 await automatic.getByRole('button',{name:'Salvar configuração de backup'}).click();
 // This run must be started by the desktop's real maintenance timer.
 await expect.poll(async()=>(await invoke('global_catalog_backup_status')).runs.find(r=>r.automatic)?.state,{timeout:45000,intervals:[500,1000]}).toBe('completed');
 let status=await invoke('global_catalog_backup_status');const scheduled=status.runs.find(r=>r.automatic);assert(scheduled?.path);assert(status.nextAttempt);
 await invoke('verify_global_catalog_backup',{path:scheduled.path});
 await automatic.getByLabel('Criar backups periódicos do catálogo').uncheck();await automatic.getByRole('button',{name:'Salvar configuração de backup'}).click();
 await automatic.getByRole('button',{name:'Criar backup com a configuração salva'}).click();
 await expect.poll(async()=>(await invoke('global_catalog_backup_status')).runs.find(r=>!r.automatic)?.state,{timeout:15000}).toBe('completed');
 await expect(automatic).toContainText('Backup concluído e conferido');await audit('catalog-backup-automation');
 await automatic.screenshot({path:join(root,'catalog-backup-settings-detail.png')});
 await page.setViewportSize({width:780,height:1050});assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));await page.screenshot({path:join(root,'catalog-backups-780.png'),fullPage:true});await page.setViewportSize({width:1400,height:1050});
 status=await invoke('global_catalog_backup_status');assert.equal(status.settings.enabled,false);assert.equal(status.settings.remote,false);assert.equal(status.runs.filter(r=>r.state==='completed').length,2);
 const readable=readFileSync(join(scheduled.path,'organization.ndjson'),'utf8');assert(readable.includes('video_profiles'));assert(!readable.includes('access_token'));assert.deepEqual(hashes(),before);
 writeFileSync(join(root,'video-backups.json'),JSON.stringify({passed:true,syntheticVideos:true,temporalSamples:8,pausedAndResumed:true,reports,schedulingByDesktopTimer:true,automaticRun:scheduled.id,backupRuns:status.runs.map(r=>({id:r.id,state:r.state,automatic:r.automatic})),sourceHashesUnchanged:true,cloudOperations:0},null,2));
}
