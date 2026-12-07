import {useEffect, useMemo, useState} from "react";
import {api} from "./api";
import {globalApi, type CatalogPage, type RecoveryCandidate, type RecoveryFilter, type RecoveryItem, type RecoveryRun} from "./globalApi";
import {formatBytes, formatDate} from "./format";

const states: Record<string,string> = {
  building: "Preparando recuperação", ready: "Pronto para conferir",
  running: "Recuperando e conferindo", paused: "Pausado",
  interrupted: "Precisa retomar", incomplete: "Há pendências", completed: "Arquivos recuperados e conferidos", stale:"Prepare outra recuperação",
};
const itemStates: Record<string,string> = {
  pending: "A recuperar", failed: "Precisa de intervenção",
  verified: "Recuperado e conferido", reused: "Arquivo idêntico já no destino",
};

export default function RecoveryWorkspace({sourceId}: {sourceId?: string}) {
  const [mode,setMode] = useState<"all"|"period"|"selected">("all");
  const [sourceOnly,setSourceOnly] = useState(!!sourceId);
  const [from,setFrom] = useState(""), [through,setThrough] = useState("");
  const [destination,setDestination] = useState("");
  const [chosen,setChosen] = useState<number[]>([]);
  const [candidates,setCandidates] = useState<CatalogPage<RecoveryCandidate>>({items:[]});
  const [candidateCursors,setCandidateCursors] = useState([0]);
  const [candidatesLoading,setCandidatesLoading] = useState(true);
  const [runs,setRuns] = useState<RecoveryRun[]>([]), [selected,setSelected] = useState("");
  const [items,setItems] = useState<CatalogPage<RecoveryItem>>({items:[]});
  const [itemCursors,setItemCursors] = useState([0]);
  const [busy,setBusy] = useState(false), [error,setError] = useState("");
  const [refresh,setRefresh] = useState(0), [approved,setApproved] = useState(false);
  const filter = useMemo<RecoveryFilter>(()=>({
    ...(sourceOnly && sourceId ? {sourceId}: {}),
    ...(mode!=="all" && from ? {from}: {}),
    ...(mode!=="all" && through ? {through}: {}),
  }),[sourceOnly,sourceId,mode,from,through]);
  const filterKey = JSON.stringify(filter);
  useEffect(()=>{setChosen([]);setCandidateCursors([0]);},[filterKey,mode]);
  useEffect(()=>{
    let live=true;
    setCandidatesLoading(true);
    globalApi.recoveryCandidates(filter,candidateCursors.at(-1)!).then(page=>{
      if(live)setCandidates(page);
    }).catch(e=>{if(live)setError(String(e));}).finally(()=>{if(live)setCandidatesLoading(false);});
    return ()=>{live=false;};
  },[filter,candidateCursors,refresh]);
  useEffect(()=>{
    let live=true;
    let timer:ReturnType<typeof setTimeout>;
    const load=async()=>{
      try {
        const next=await globalApi.recoveries();
        if(live){
          setRuns(next);
          setSelected(id=>next.some(r=>r.id===id)?id:next[0]?.id||"");
          timer=setTimeout(load,next.some(r=>["building","running"].includes(r.state))?1000:5000);
        }
      }catch(e){if(live){setError(String(e));timer=setTimeout(load,5000);}}
    };
    void load();
    return ()=>{live=false;clearTimeout(timer);};
  },[refresh]);
  const run=runs.find(r=>r.id===selected);
  const snapshot=`${run?.state}:${run?.items}:${run?.received}:${run?.verified}:${run?.failed}`;
  useEffect(()=>{setApproved(false);setItemCursors([0]);setItems({items:[]});},[selected]);
  useEffect(()=>{
    if(!selected)return;
    let live=true;
    globalApi.recoveryItems(selected,itemCursors.at(-1)!).then(page=>{if(live)setItems(page);}).catch(e=>{if(live)setError(String(e));});
    return ()=>{live=false;};
  },[selected,itemCursors,snapshot,refresh]);
  const act=async(work:()=>Promise<unknown>)=>{
    if(busy)return;
    setBusy(true);setError("");
    try{await work();setRefresh(v=>v+1);}catch(e){setError(String(e));}finally{setBusy(false);}
  };
  const active=runs.some(r=>["building","running"].includes(r.state));
  const invalidDates=!!from && !!through && from>through;
  const canPrepare=destination.trim() && !invalidDates && (mode!=="selected" || chosen.length>0) && (mode!=="period" || from || through);
  return <section className="drive-workspace recovery-workspace" aria-label="Recuperação das mídias pelo Drive">
    <h4>Recuperar mídias do Drive</h4>
    <p>Recupere as cópias registradas neste catálogo para uma pasta separada. O disco do acervo e as fontes podem estar desconectados. Preparar mostra a seleção; o download só começa após sua aprovação.</p>
    {error && <p className="source-media-warning" role="alert">{error}</p>}
    <fieldset className="recovery-mode"><legend>O que recuperar</legend>
      <label><input type="radio" name="recovery-mode" checked={mode==="all"} onChange={()=>setMode("all")}/>Todas as cópias registradas</label>
      <label><input type="radio" name="recovery-mode" checked={mode==="period"} onChange={()=>setMode("period")}/>Um período</label>
      <label><input type="radio" name="recovery-mode" checked={mode==="selected"} onChange={()=>setMode("selected")}/>Arquivos escolhidos</label>
    </fieldset>
    {sourceId && <label className="global-filter"><input type="checkbox" checked={sourceOnly} onChange={e=>setSourceOnly(e.target.checked)}/>Limitar às mídias que passaram pela fonte escolhida</label>}
    {mode!=="all" && <div className="global-actions">
      <label>Data inicial da captura<input type="date" value={from} onChange={e=>setFrom(e.target.value)}/></label>
      <label>Data final da captura<input type="date" value={through} onChange={e=>setThrough(e.target.value)}/></label>
      <small>O filtro de período não inclui mídias sem data conhecida no catálogo.</small>
    </div>}
    {invalidDates && <p role="alert">A data inicial precisa ser anterior ou igual à data final.</p>}
    <details open={mode==="selected"}><summary>Consultar os arquivos disponíveis {mode==="selected" && `· ${chosen.length} escolhidos de até 200`}</summary>
      {candidatesLoading ? <p role="status">Consultando cópias registradas…</p> : candidates.items.length===0 ? <p>Nenhuma cópia remota conferida corresponde a estes filtros.</p> :
        <div className="archive-items">{candidates.items.map(candidate=><article key={candidate.content.id}>
          <div>{mode==="selected" ? <label><input type="checkbox" checked={chosen.includes(candidate.content.id)} disabled={!chosen.includes(candidate.content.id)&&chosen.length>=200} onChange={e=>setChosen(ids=>e.target.checked?[...ids,candidate.content.id]:ids.filter(id=>id!==candidate.content.id))}/>{candidate.content.filename}</label> : <strong>{candidate.content.filename}</strong>}
          <span>{formatBytes(candidate.content.bytes)}</span></div>
          <p>{candidate.remotePath}</p>{candidate.captured && <small>{formatDate(candidate.captured)}</small>}
        </article>)}</div>}
      <div className="global-pagination"><button disabled={candidatesLoading||candidateCursors.length===1} onClick={()=>setCandidateCursors(v=>v.slice(0,-1))}>Arquivos disponíveis anteriores</button><span>Página {candidateCursors.length}</span><button disabled={candidatesLoading||candidates.next==null} onClick={()=>setCandidateCursors(v=>[...v,candidates.next!])}>Mais arquivos disponíveis</button></div>
    </details>
    <form className="global-registration" onSubmit={e=>{e.preventDefault();void act(async()=>{
      const id=await globalApi.createRecovery(destination,{...filter,...(mode==="selected"?{contentIds:chosen}:{})});
      setSelected(id);setApproved(false);
    });}}>
      <label>Pasta de destino da recuperação<input required value={destination} onChange={e=>setDestination(e.target.value)} placeholder="E:\Recuperados"/></label>
      <div className="global-actions"><button type="button" disabled={busy||active} onClick={()=>void act(async()=>{const path=await api.chooseFolder();if(path)setDestination(path);})}>Escolher pasta para recuperar</button><button className="primary" disabled={busy||active||!canPrepare}>Preparar recuperação</button></div>
    </form>
    <p className="global-muted">Arquivos idênticos no destino serão conferidos e reutilizados. Nomes iguais com conteúdos diferentes serão preservados com nomes alternativos. A recuperação não troca o disco principal cadastrado no Lumina.</p>
    {runs.length>0 && <label className="archive-plan-select">Recuperações preparadas<select value={selected} onChange={e=>setSelected(e.target.value)}>{runs.map(r=><option key={r.id} value={r.id}>{formatDate(r.createdAt)} · {states[r.state]||r.state}</option>)}</select></label>}
    {run && <>
      <div className="global-progress" role="status"><span className="global-pill">{states[run.state]||run.state}</span><span>{run.items} arquivos · {formatBytes(run.bytes)} · {run.verified} conferidos</span></div>
      <p><strong>Destino da recuperação:</strong> {run.destination.replace(/^\\\\\?\\/,"")}</p>
      <p>{run.filter.contentIds?`${run.filter.contentIds.length} arquivos escolhidos`:run.filter.from||run.filter.through?`Período: ${run.filter.from||"sem limite inicial"} até ${run.filter.through||"sem limite final"}`:"Todas as cópias registradas"}{run.filter.sourceId?` · fonte: ${run.sourceName||"selecionada no preparo"}`:" · todas as fontes"}</p>
      {run.lastError && <p className="source-media-warning">{run.lastError}</p>}
      <div className="archive-progress"><div><span className="verified" style={{width:`${run.bytes?Math.min(100,run.received/run.bytes*100):0}%`}}/><small>Bytes recebidos ou reutilizados: {formatBytes(run.received)}</small></div><div><span className="verified" style={{width:`${run.items?run.verified/run.items*100:0}%`}}/><small>Arquivos recuperados com conteúdo conferido: {run.verified}/{run.items}</small></div></div>
      <p>{run.reused} arquivos idênticos reutilizados · {run.conflicts} conflitos de nome preservados · {run.failed} pendências</p>
      {run.state==="ready" && run.items>0 && <label className="global-filter"><input type="checkbox" checked={approved} onChange={e=>setApproved(e.target.checked)}/>Conferi os arquivos e o destino e autorizo iniciar a recuperação.</label>}
      <div className="global-actions">{["building","running"].includes(run.state) ?
        <button disabled={busy} onClick={()=>void act(()=>globalApi.pause(run.id))}>Pausar recuperação</button> : run.state==="ready" ?
        <button className="primary" disabled={busy||active||!approved||run.items===0} onClick={()=>void act(()=>globalApi.startRecovery(run.id,true))}>Aprovar e recuperar arquivos</button> : ["paused","interrupted","incomplete"].includes(run.state) &&
        <button disabled={busy||active} onClick={()=>void act(()=>globalApi.startRecovery(run.id,false))}>{run.phase==="planning"?"Retomar preparo da recuperação":"Retomar recuperação"}</button>}
      </div>
      {run.state==="ready" && run.items===0 && <p>A seleção está vazia. Ajuste os filtros e prepare outra recuperação.</p>}
      <div className="archive-items">{items.items.map(item=><article key={item.id}>
        <div><strong>{item.content.filename}</strong><span className="global-pill">{itemStates[item.state]||item.state}</span></div>
        <p>{item.destination}</p><small>{formatBytes(item.received)} de {formatBytes(item.content.bytes)}</small>
        {item.conflict && <p>O arquivo que já existia foi mantido. Esta recuperação usa um nome alternativo.</p>}
        {item.lastError && <p className="source-media-warning">{item.lastError}</p>}
      </article>)}</div>
      <div className="global-pagination"><button disabled={itemCursors.length===1} onClick={()=>setItemCursors(v=>v.slice(0,-1))}>Itens recuperados anteriores</button><span>Página {itemCursors.length}</span><button disabled={items.next==null} onClick={()=>setItemCursors(v=>[...v,items.next!])}>Mais itens da recuperação</button></div>
    </>}
  </section>;
}
