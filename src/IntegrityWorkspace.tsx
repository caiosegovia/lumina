import {useEffect,useState} from "react";
import {globalApi,type MaintenanceSettings,type MaintenanceStatus,type IntegrityItem,type CatalogPage} from "./globalApi";
import {formatDate} from "./format";
const labels:Record<string,string>={running:"Conferindo o acervo",paused:"Pausado",interrupted:"Precisa retomar",incomplete:"Há itens para conferir",completed:"Conferência concluída",stale:"Prepare outra conferência"};
export default function IntegrityWorkspace(){
  const [status,setStatus]=useState<MaintenanceStatus>();
  const [draft,setDraft]=useState<MaintenanceSettings>();
  const [selected,setSelected]=useState("");
  const [items,setItems]=useState<CatalogPage<IntegrityItem>>({items:[]}),[cursors,setCursors]=useState([0]);
  const [busy,setBusy]=useState(false),[error,setError]=useState(""),[notice,setNotice]=useState("");
  const [refresh,setRefresh]=useState(0);
  useEffect(()=>{let live=true,timer:ReturnType<typeof setTimeout>;const load=async()=>{try{const s=await globalApi.maintenanceStatus();if(live){setStatus(s);setDraft(d=>d||s.settings);setSelected(id=>s.runs.some(r=>r.id===id)?id:s.runs[0]?.id||"");timer=setTimeout(load,s.runs.some(r=>r.state==="running")?1000:5000);}}catch(e){if(live){setError(String(e));timer=setTimeout(load,5000);}}};void load();return()=>{live=false;clearTimeout(timer);};},[refresh]);
  const run=status?.runs.find(r=>r.id===selected);
  const snapshot=`${run?.state}:${run?.verified}:${run?.unavailable}:${run?.remoteVerified}:${run?.remotePending}`;
  useEffect(()=>{setCursors([0]);setItems({items:[]});},[selected]);
  useEffect(()=>{if(!selected)return;let live=true;globalApi.integrityItems(selected,cursors.at(-1)!).then(p=>{if(live)setItems(p);}).catch(e=>{if(live)setError(String(e));});return()=>{live=false;};},[selected,cursors,snapshot,refresh]);
  const act=async(work:()=>Promise<unknown>)=>{if(busy)return;setBusy(true);setError("");setNotice("");try{await work();setRefresh(v=>v+1);}catch(e){setError(String(e));}finally{setBusy(false);}};
  return <section className="protection-card integrity-workspace" aria-label="Integridade do acervo">
    <h3>Integridade do acervo</h3><p>Confira se os arquivos preservados continuam iguais aos que foram centralizados. A conferência lê o conteúdo sem alterar as mídias. O resultado vale para o momento da leitura; liberar uma fonte exige a conferência própria em Liberar espaço.</p>
    {error&&<p className="source-media-warning" role="alert">{error}</p>}{notice&&<p role="status">{notice}</p>}
    {draft&&<form className="integrity-settings" onSubmit={e=>{e.preventDefault();void act(async()=>{await globalApi.setMaintenance(draft);setNotice("Preferências salvas. As conferências automáticas aguardam as outras tarefas e precisam do Lumina aberto.");});}}>
      <label><input type="checkbox" checked={draft.enabled} onChange={e=>setDraft({...draft,enabled:e.target.checked})}/>Conferir periodicamente enquanto o Lumina estiver aberto</label>
      <label>Intervalo entre conferências<select value={draft.intervalDays} onChange={e=>setDraft({...draft,intervalDays:Number(e.target.value)})}><option value={7}>7 dias</option><option value={30}>30 dias</option><option value={90}>90 dias</option></select></label>
      <label><input type="checkbox" checked={draft.remote} onChange={e=>setDraft({...draft,remote:e.target.checked})}/>Incluir a conferência das cópias do Drive</label>
      <small>O Drive precisa estar conectado. A conferência pode baixar o arquivo inteiro quando o provedor não informa o hash.</small>
      <label><input type="checkbox" checked={draft.notifications} onChange={e=>setDraft({...draft,notifications:e.target.checked})}/>Agrupar avisos do Windows quando o Lumina estiver na bandeja</label>
      <button disabled={busy}>Salvar preferências de conferência e avisos</button>
    </form>}
    <p>O trabalho automático considera arquivos cujo prazo de conferência venceu e discos conectados. Uma conferência pausada ou com pendências aguarda sua intervenção.</p>
    {status?.nextAttempt&&<small>Próxima tentativa automática a partir de {formatDate(status.nextAttempt)}.</small>}
    {status?.lastNotificationError&&<p className="source-media-warning">{status.lastNotificationError}</p>}
    <div className="global-actions"><button disabled={busy||!draft||status?.runs.some(r=>r.state==="running")} onClick={()=>void act(async()=>{setSelected(await globalApi.startIntegrity(!!draft?.remote));})}>Conferir acervo agora{draft?.remote?" e incluir Drive":""}</button></div>
    {!!status?.runs.length&&<label className="integrity-run-select">Conferência para consultar<select value={selected} onChange={e=>setSelected(e.target.value)}>{status.runs.map(r=><option key={r.id} value={r.id}>{formatDate(r.createdAt)} · {labels[r.state]||r.state} · {r.automatic?"Automática":"Iniciada por você"}</option>)}</select></label>}
    {run&&<>
      <p><span className="global-pill">{labels[run.state]||run.state}</span> · {run.items} arquivos na seleção</p>
      <div className="integrity-summary"><p><strong>{run.verified}/{run.items}</strong> cópias físicas conferidas</p><p><strong>{run.unavailable}</strong> cópias físicas não conferidas</p><p>{run.remote?<><strong>{run.remoteVerified}/{run.items}</strong> cópias no Drive conferidas · {run.remotePending} pendências</>:"Drive fora desta conferência"}</p></div>
      {run.lastError&&<p className="source-media-warning">{run.lastError}</p>}
      {run.state==="incomplete"&&<p>Uma falha de leitura ou disco desconectado exige nova conferência; isso sozinho não comprova corrupção. Os itens independentes continuam sendo conferidos.</p>}
      <div className="global-actions">{run.state==="running"?<button disabled={busy} onClick={()=>void act(()=>globalApi.pause(run.id))}>Pausar conferência do acervo</button>:["paused","interrupted","incomplete"].includes(run.state)&&<button disabled={busy} onClick={()=>void act(()=>globalApi.resumeIntegrity(run.id))}>Retomar e conferir novamente</button>}</div>
      <div className="archive-items">{items.items.map(i=><article key={i.id}><strong>{i.content.filename}</strong><p>Disco: {i.physical==="verified"?"Conteúdo conferido":i.physical==="pending"?"A conferir":"Não conferido"} · Drive: {i.remote==="verified"?"Conteúdo conferido":i.remote==="pending"?"A conferir":i.remote==="not_requested"?"Fora desta conferência":"Pendente"}</p>{i.checkedAt&&<small>{formatDate(i.checkedAt)}</small>}{i.lastError&&<p className="source-media-warning">{i.lastError}</p>}</article>)}</div>
      <div className="global-pagination"><button disabled={cursors.length===1} onClick={()=>setCursors(v=>v.slice(0,-1))}>Itens anteriores da conferência</button><span>Página {cursors.length}</span><button disabled={items.next==null} onClick={()=>setCursors(v=>[...v,items.next!])}>Mais itens da conferência</button></div>
    </>}
  </section>;
}
