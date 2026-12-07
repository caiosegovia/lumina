import {useEffect,useState} from "react";
import {api} from "./api";
import {globalApi,type CatalogPage,type CleanupEntry,type CleanupReport} from "./globalApi";
import {formatBytes,formatDate} from "./format";

const states:Record<string,string>={running:"Conferindo as cópias",completed:"Conferência concluída",paused:"Conferência pausada",interrupted:"Precisa retomar",incomplete:"Conferência interrompida",stale:"Precisa conferir novamente"};
export const cleanupLabels:Record<string,string>={eligible:"Conferido para exclusão manual",physical_pending:"Falta cópia física conferida",cloud_pending:"Falta cópia no Drive conferida",decision_pending:"Falta decidir o que preservar",not_included:"Você escolheu não incluir",source_changed:"Arquivo mudou na fonte",unknown:"Precisa atualizar a análise",unhandled:"Fora da conferência de mídias",error:"Não foi possível conferir",pending:"Aguardando conferência",awaiting_completion:"Aguardando conclusão da conferência",stale:"Precisa conferir novamente"};
const displayPath=(path:string)=>path.startsWith("\\\\?\\UNC\\")?`\\\\${path.slice(8)}`:path.startsWith("\\\\?\\")?path.slice(4):path;
Object.assign(cleanupLabels,{retired_eligible:"Versão dispensada; substituta protegida",retired_physical_pending:"Falta cópia física da substituta",retired_cloud_pending:"Falta cópia da substituta no Drive",retirement_pending:"Substituição precisa de revisão"});
export default function CleanupWorkspace({sourceId,onNavigate}:{sourceId?:string;onNavigate?:(view:"review"|"archive"|"protection")=>void}) {
  const [reports,setReports]=useState<CleanupReport[]>([]),[selected,setSelected]=useState("");
  const [page,setPage]=useState<CatalogPage<CleanupEntry>>({items:[]}),[cursors,setCursors]=useState([0]);
  const [refresh,setRefresh]=useState(0),[busy,setBusy]=useState(false),[error,setError]=useState("");
  const [loading,setLoading]=useState(false),[exported,setExported]=useState("");
  useEffect(()=>{
    setReports([]);setSelected("");setPage({items:[]});setCursors([0]);setExported("");setError("");
  },[sourceId]);
  useEffect(()=>{
    if(!sourceId)return;
    let live=true;let timer:ReturnType<typeof setTimeout>;
    const load=async()=>{
      try{const next=await globalApi.cleanupReports(sourceId);if(live){setReports(next);setSelected(id=>next.some(r=>r.id===id)?id:next[0]?.id||"");timer=setTimeout(load,next.some(r=>r.state==="running")?1000:5000);}}
      catch(e){if(live){setError(String(e));timer=setTimeout(load,5000);}}
    };
    void load();return ()=>{live=false;clearTimeout(timer);};
  },[sourceId,refresh]);
  const report=reports.find(r=>r.id===selected);
  const snapshot=`${report?.state}:${report?.processed}:${report?.files}:${report?.stale}`;
  useEffect(()=>{setPage({items:[]});setCursors([0]);setExported("");},[selected]);
  useEffect(()=>{
    if(!selected)return;let live=true;setLoading(true);
    globalApi.cleanupEntries(selected,cursors.at(-1)!).then(next=>{if(live)setPage(next);}).catch(e=>{if(live){setPage({items:[]});setError(String(e));}}).finally(()=>{if(live)setLoading(false);});
    return ()=>{live=false;};
  },[selected,cursors,snapshot,refresh]);
  const act=async(work:()=>Promise<unknown>)=>{
    if(busy)return;setBusy(true);setError("");
    try{await work();setRefresh(v=>v+1);}catch(e){setError(String(e));}finally{setBusy(false);}
  };
  if(!sourceId)return <section className="cleanup-workspace"><h3>Liberar espaço nas fontes</h3><p>Escolha um cartão, HD ou pasta na lista de Fontes para conferir suas cópias e consultar as pendências.</p></section>;
  const active=reports.some(r=>r.state==="running");
  const complete=report?.state==="completed"&&!report.stale;
  const ready=complete?report.eligible+(report.retiredEligible||0):0;
  return <section className="cleanup-workspace" aria-label="Conferência para liberar espaço">
    <h3>Liberar espaço nas fontes</h3>
    <p>Confira as cópias antes de excluir arquivos manualmente. O Lumina verifica cada arquivo da fonte. Para versões dispensadas por uma substituição aprovada, exige a proteção física e no Drive da versão indicada; para cópias idênticas, confere o mesmo conteúdo.</p>
    <p className="global-muted">Esta etapa lê os arquivos; não copia nem exclui mídias. A conferência registra uma data: se a fonte ou suas cópias mudarem depois, confira novamente antes de usar o roteiro.</p>
    {error&&<p className="source-media-warning" role="alert">{error}</p>}
    <div className="global-actions"><button className="primary" disabled={busy||active} onClick={()=>void act(async()=>setSelected(await globalApi.createCleanup(sourceId)))}>Conferir fonte e cópias</button>
      {report?.state==="running"&&<button disabled={busy} onClick={()=>void act(()=>globalApi.pause(report.id))}>Pausar conferência</button>}
      {report&&["paused","interrupted","incomplete"].includes(report.state)&&<button disabled={busy||active} onClick={()=>void act(()=>globalApi.resumeCleanup(report.id))}>Retomar e conferir novamente</button>}
    </div>
    {report&&<>
      <label className="archive-plan-select">Conferências desta fonte<select value={selected} onChange={e=>setSelected(e.target.value)}>{reports.map(r=><option key={r.id} value={r.id}>{formatDate(r.createdAt)} · {states[r.state]||r.state}</option>)}</select></label>
      <div className="global-progress" role="status"><span className="global-pill">{states[report.state]||report.state}</span><span>{report.processed} de {report.files} arquivos encontrados já tratados</span></div>
      <p><strong>Fonte:</strong> {report.sourceName}<br/><strong>Pasta conferida:</strong> <span className="cleanup-path">{displayPath(report.scope)}</span><br/><strong>Concluída em:</strong> {report.checkedAt?formatDate(report.checkedAt):"Aguardando conclusão"}</p>
      {report.lastError&&<p className="source-media-warning">{report.lastError}</p>}
      {!complete&&<p className="source-media-warning">Nenhum item está classificado para exclusão manual enquanto a conferência estiver incompleta ou precisar ser refeita.</p>}
      <div className="cleanup-counts">
        <div><strong>{ready}</strong><span>Conferidos para exclusão manual</span><small>{formatBytes(complete?report.eligibleBytes:0)} nesta fonte</small></div>
        <div><strong>{report.physicalPending}</strong><span>Falta cópia física</span>{onNavigate&&report.physicalPending>0&&<button onClick={()=>onNavigate("archive")}>Planejar cópia física</button>}</div>
        <div><strong>{report.cloudPending}</strong><span>Falta cópia no Drive</span>{onNavigate&&report.cloudPending>0&&<button onClick={()=>onNavigate("protection")}>Abrir proteção no Drive</button>}</div>
        <div><strong>{report.decisionPending}</strong><span>Falta sua decisão</span>{onNavigate&&report.decisionPending>0&&<button onClick={()=>onNavigate("review")}>Revisar escolhas</button>}</div>
      </div>
      {complete&&(report.retiredEligible||0)>0&&<p>{report.eligible} cópia(s) idêntica(s) protegida(s) e {report.retiredEligible} versão(ões) dispensada(s) por aprovação, com substituta protegida. Os motivos aparecem separadamente no roteiro.</p>}
      {complete&&report.files>0&&<div className="cleanup-bar" role="img" aria-label={`${ready} de ${report.files} arquivos conferidos para exclusão manual; ${report.files-ready} com pendências ou fora dos critérios`}><span style={{width:`${100*ready/report.files}%`}}/></div>}
      <p>{report.notIncluded} escolhidos para não incluir · {report.changed} alterados · {report.unknown} novos ou sem análise · {report.other} fora dos formatos de mídia · {report.errors} falhas ou links não percorridos.</p>
      {complete&&<p>{report.missing} caminhos do inventário não encontrados nesta conferência.</p>}
      <p className="global-muted">Escolher não incluir não comprova proteção. O resumo vale somente para a pasta indicada; arquivos fora dela e pastas não percorridas impedem concluir sobre o disco inteiro.</p>
      <button disabled={busy||!complete} onClick={()=>void act(async()=>{const destination=await api.chooseFolder();if(destination){const result=await globalApi.exportCleanup(report.id,destination);setExported(result.path);}})}>Exportar roteiro e pendências</button>
      {exported&&<p role="status">Relatório exportado em: <span className="cleanup-path">{displayPath(exported)}</span>. Consulte LEIA-ME.txt, roteiro.csv e roteiro.ndjson.</p>}
      <h4>Arquivos desta conferência</h4>
      {loading?<p role="status">Consultando arquivos…</p>:<div className="archive-items">{page.items.map(entry=>{
        const state=["eligible","retired_eligible"].includes(entry.state)&&!complete?(report.stale?"stale":"awaiting_completion"):entry.state;
        return <article key={entry.id}><div><strong>{entry.filename}</strong><span className="global-pill">{cleanupLabels[state]||state}</span></div><p className="cleanup-path">{displayPath(entry.path)}</p><small>{formatBytes(entry.bytes)}{entry.checkedAt?` · Conferido em ${formatDate(entry.checkedAt)}`:""}</small>
          {entry.lastError&&<p className="source-media-warning">{entry.lastError}</p>}
          {entry.replacementSha256&&<p>Substituta aprovada: <strong>{entry.replacementFilename||"Versão indicada"}</strong> · aprovação #{entry.approvalId}. Os bytes desta versão dispensada são diferentes dos da substituta.</p>}
          <details><summary>Ver evidências e locais</summary><p className="cleanup-path">SHA-256: {entry.sha256||"Não confirmado"}</p><p className="cleanup-path">Cópia física: {entry.primaryPath?displayPath(entry.primaryPath):"Não conferida"}</p><p>Drive: {entry.remoteId||"Não conferido"}{entry.remoteVersion?` · versão ${entry.remoteVersion}`:""}</p></details>
          <button disabled={busy} onClick={()=>void act(()=>globalApi.revealCleanupEntry(report.id,entry.id))}>Abrir localização de {entry.filename}</button></article>;
      })}</div>}
      <div className="global-pagination"><button disabled={loading||cursors.length===1} onClick={()=>setCursors(v=>v.slice(0,-1))}>Arquivos anteriores</button><span>Página {cursors.length}</span><button disabled={loading||page.next==null} onClick={()=>setCursors(v=>[...v,page.next!])}>Mais arquivos</button></div>
    </>}
  </section>;
}
