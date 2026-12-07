import {useEffect,useRef,useState} from "react";
import {globalApi,type BackupSettings,type BackupServiceStatus} from "./globalApi";
import {formatBytes,formatDate} from "./format";
const labels:Record<string,string>={running:"Backup em andamento",completed:"Backup concluído e conferido",paused:"Backup pausado",interrupted:"Backup interrompido",incomplete:"Backup com pendências",abandoned:"Tentativa encerrada",stale:"Tentativa de um catálogo restaurado"};
export default function CatalogBackupAutomation({onChanged}:{onChanged:()=>void}){
 const [status,setStatus]=useState<BackupServiceStatus>(),[draft,setDraft]=useState<BackupSettings>();
 const [busy,setBusy]=useState(false),[error,setError]=useState(""),[notice,setNotice]=useState(""),[refresh,setRefresh]=useState(0);
 const changed=useRef(onChanged);changed.current=onChanged;
 const signature=useRef("");
 useEffect(()=>{let live=true,timer:ReturnType<typeof setTimeout>;const load=async()=>{try{const s=await globalApi.backupServiceStatus();if(live){setStatus(s);setDraft(d=>d||s.settings);const key=s.runs.map(r=>`${r.id}:${r.state}:${r.deletedAt}`).join("|");if(signature.current&&signature.current!==key)changed.current();signature.current=key;timer=setTimeout(load,s.runs.some(r=>r.state==="running")?1000:5000);}}catch(e){if(live){setError(String(e));timer=setTimeout(load,5000);}}};void load();return()=>{live=false;clearTimeout(timer);};},[refresh]);
 const act=async(work:()=>Promise<unknown>)=>{if(busy)return;setBusy(true);setError("");setNotice("");try{await work();setRefresh(v=>v+1);}catch(e){setError(String(e));}finally{setBusy(false);}};
 return <section className="protection-card catalog-automation" aria-label="Backup automático do catálogo">
  <h3>Backup automático do catálogo</h3><p>Crie pacotes versionados enquanto o Lumina estiver aberto, inclusive na bandeja. O trabalho aguarda as outras tarefas. Uma tentativa pausada ou com pendências aguarda sua intervenção.</p>
  {error&&<p role="alert" className="source-media-warning">{error}</p>}{notice&&<p role="status">{notice}</p>}
  {draft&&<form className="integrity-settings" onSubmit={e=>{e.preventDefault();void act(async()=>{await globalApi.setBackupSettings(draft);setNotice("Configuração de backup salva. O envio usa a conta conectada no momento desta configuração.");});}}>
   <fieldset disabled={busy}><legend>Preferências dos pacotes automáticos</legend>
    <label><input type="checkbox" checked={draft.enabled} onChange={e=>setDraft({...draft,enabled:e.target.checked})}/>Criar backups periódicos do catálogo</label>
    <label>Intervalo entre backups<select value={draft.intervalHours} onChange={e=>setDraft({...draft,intervalHours:Number(e.target.value)})}><option value={24}>Diariamente</option><option value={168}>A cada 7 dias</option><option value={720}>A cada 30 dias</option></select></label>
    <label>Versões automáticas locais a manter<select value={draft.retentionCount} onChange={e=>setDraft({...draft,retentionCount:Number(e.target.value)})}>{[3,7,14,30].map(n=><option key={n} value={n}>{n} versões</option>)}</select></label>
    <label><input type="checkbox" checked={draft.remote} onChange={e=>setDraft({...draft,remote:e.target.checked})}/>Proteger também os pacotes no Google Drive</label>
    <p className="global-muted">O envio exige uma conta Google conectada. A limpeza local ocorre após um novo backup automático concluído, preserva backups manuais e não apaga pacotes no Drive.</p>
    <button>Salvar configuração de backup</button>
   </fieldset>
  </form>}
  {status?.nextAttempt&&<p>Próximo backup a partir de {formatDate(status.nextAttempt)}.</p>}
  {status?.retentionWarning&&<p className="source-media-warning">{status.retentionWarning}</p>}
  <div className="global-actions"><button disabled={busy||!status||status.runs.some(r=>r.state==="running")} onClick={()=>void act(()=>globalApi.startScheduledBackup())}>Criar backup com a configuração salva</button></div>
  <p className="global-muted">O pacote contém a organização e as decisões; fotos, vídeos e credenciais não estão incluídos. No Drive, procure Catalogos dentro da pasta do acervo. Para restaurar um pacote remoto, baixe seus cinco arquivos para uma pasta e use a restauração abaixo.</p>
  <div className="catalog-backup-list">{status?.runs.map(r=><article key={r.id}><div><strong>{labels[r.state]||r.state}</strong><p>{formatDate(r.createdAt)} · {r.automatic?"Automático":"Solicitado agora"}{r.accountId?` · Drive: ${r.verified}/5 arquivos conferidos · ${formatBytes(r.acknowledged)} enviados`:" · Somente local"}</p>{r.path&&!r.deletedAt&&<p>{r.path.replace(/^\\\\\?\\/,"")}</p>}{r.deletedAt&&<p>Pacote local removido pela retenção automática.</p>}{r.lastError&&<p className="source-media-warning">{r.lastError}</p>}<div className="global-actions">{r.state==="running"&&<button disabled={busy} onClick={()=>void act(()=>globalApi.pause(r.id))}>Pausar backup</button>}{["paused","interrupted","incomplete"].includes(r.state)&&<><button disabled={busy} onClick={()=>void act(()=>globalApi.resumeScheduledBackup(r.id))}>Retomar backup</button><button disabled={busy} onClick={()=>void act(async()=>{await globalApi.abandonScheduledBackup(r.id);setNotice("Tentativa encerrada. Os arquivos locais e remotos existentes foram mantidos.");})}>Encerrar tentativa e manter arquivos</button></>}</div></div></article>)}</div>
 </section>;
}
