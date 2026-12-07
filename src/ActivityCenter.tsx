import { useEffect, useState } from "react";
import { AlertTriangle, CheckCircle2, ChevronDown, Clock3, FileDown, Pause, Play, RotateCcw, Sparkles, XCircle } from "lucide-react";
import { api } from "./api";
import { formatBytes, formatDate } from "./format";
import type { BackgroundWorkStatus, ImportEvent, JobOverview } from "./types";
import { heartbeatLabel, jobBucket, jobHeartbeat, jobNextStep, jobStateLabel, jobOperationLabel, jobStageLabels as stageLabel } from "./jobState";
import "./activity.css";


function elapsed(job: JobOverview) {
  const minutes = Math.floor(Math.max(0, new Date(job.updatedAt).getTime() - new Date(job.createdAt).getTime()) / 60000);
  if (minutes < 1) return "menos de 1 min";
  if (minutes < 60) return `${minutes} min`;
  return `${Math.floor(minutes / 60)}h ${minutes % 60}min`;
}
function eta(seconds?: number) {
  if (seconds == null || seconds < 0) return "estimando tempo";
  if (seconds < 60) return "menos de 1 min restante";
  const minutes = Math.ceil(seconds / 60);
  return minutes < 60 ? `cerca de ${minutes} min restantes` : `cerca de ${Math.floor(minutes / 60)}h ${minutes % 60}min restantes`;
}

export default function ActivityCenter({ jobs, openJob, refreshJobs }: { jobs: JobOverview[]; openJob: (id: string) => void; refreshJobs?:()=>Promise<void> }) {
  const [refreshing,setRefreshing]=useState(false);
  const [refreshedAt,setRefreshedAt]=useState<string>();
  const [events, setEvents] = useState<ImportEvent[]>([]);
  const [notice, setNotice] = useState("");
  const [busy, setBusy] = useState("");
  const [historyOpen, setHistoryOpen] = useState(false);
  const [storageWarning, setStorageWarning] = useState("");
  const [background, setBackground] = useState<BackgroundWorkStatus[]>([]);
  const [clock, setClock] = useState(()=>Date.now());
  const [view, setView] = useState<"all" | "active" | "waiting" | "attention" | "history">("all");
  const jobRevision=jobs.map(job=>`${job.jobId}:${job.state}:${job.updatedAt}`).join("|");
  useEffect(() => { let live=true; api.events().then(value=>{if(live)setEvents(value)}).catch(()=>{}); return()=>{live=false}; }, [jobRevision]);
  useEffect(() => {
    let live = true;
    let pending=false;
    const load = async () => {if(pending)return;pending=true;try{const value=await api.backgroundWork();if(live)setBackground(value)}catch{if(live)setNotice("Não foi possível atualizar o processamento em segundo plano; exibindo a última consulta.")}finally{pending=false}};
    void load();
    const timer = setInterval(load, 5000);
    return () => { live = false; clearInterval(timer); };
  }, []);
  useEffect(() => { api.getLibrary().then(library => { if (!library) return; const master=library.masterPath.match(/^[A-Za-z]:/)?.[0].toUpperCase(),backup=library.backupPath.match(/^[A-Za-z]:/)?.[0].toUpperCase(); if(master&&master===backup)setStorageWarning(`O acervo e a réplica estão na mesma unidade ${master}. Isso reduz a velocidade e não protege contra falha física do disco.`); }).catch(()=>setStorageWarning("Não foi possível conferir as unidades do acervo e da réplica.")); }, []);
  useEffect(() => { if (!notice) return; const id = setTimeout(() => setNotice(""), 4500); return () => clearTimeout(id); }, [notice]);
  useEffect(() => { const id=setInterval(()=>setClock(Date.now()),15_000); return()=>clearInterval(id); },[]);

  const act = async (job: JobOverview, action: "paused" | "running" | "canceled") => {
    if (action === "canceled" && !confirm("Cancelar este trabalho? As mídias de origem não serão alteradas.")) return;
    setBusy(job.jobId + action);
    try {
      await api.controlImport(job.jobId, action);
      setNotice(action === "paused" ? "Pausa solicitada" : action === "running" ? "Trabalho retomado" : "Cancelamento solicitado; aguardando a etapa atual encerrar com segurança");
    } catch (error) { setNotice(String(error)); } finally { setBusy(""); }
  };
  const resume = async (job:JobOverview, message:string) => {
    setBusy(job.jobId+"resume");
    try {await api.resumeJob(job.jobId);setNotice(message);}
    catch(error){setNotice(`Não foi possível retomar: ${String(error)}`);}
    finally{setBusy("");}
  };
  const protect = async (job: JobOverview) => {
    setBusy(job.jobId + "protect");
    try {
      await api.startProtection(job.jobId);
      setNotice("Proteção adicionada à fila. Você pode continuar usando o Lumina.");
    } catch (error) {
      setNotice(`Não foi possível iniciar a proteção: ${String(error)}`);
    } finally {
      setBusy("");
    }
  };
  const active = jobs.filter(j => jobBucket(j.state)==="active" && j.state!=="queued");
  const waiting = jobs.filter(j=>j.state==="queued");
  const attention = jobs.filter(j => jobBucket(j.state)==="attention");
  const history = jobs.filter(j => jobBucket(j.state)==="history");
  const visibleBackground=background.filter(work=>work.processing>0||work.pending>0||work.failed>0);
  const latestJob = jobs[0]?.jobId || events[0]?.jobId || "";

  const card = (job: JobOverview, compact = false) => {
    const heartbeat=jobHeartbeat(job,clock);
    const queueOperation=job.operation==="verification"||job.operation==="protection"||job.operation==="source_sync"||job.sourcePath==="lumina://verification"||job.sourcePath==="lumina://maintenance";
    return (
    <article className={`work-card state-${job.state} heartbeat-${heartbeat} ${compact ? "compact" : ""}`} key={job.jobId}>
      <div className="work-icon">{job.state === "completed" ? <CheckCircle2/> : job.state === "failed" ? <AlertTriangle/> : job.state === "canceled" ? <XCircle/> : <Clock3/>}</div>
      <div className="work-main">
        <div className="work-title"><strong>{job.state==="completed"?`${jobOperationLabel(job)} concluída`:stageLabel[job.stage] || jobOperationLabel(job)}</strong><span className={`work-state ${job.state}`}>{jobStateLabel[job.state] || "Estado não reconhecido"}</span></div>
        <p>{job.sourceName}<span>•</span>{job.sourcePath.startsWith("lumina://")?jobOperationLabel(job):job.sourcePath}</p>
        {jobBucket(job.state)==="active"&&<div className="work-progress" role="progressbar" aria-label={`Progresso de ${job.sourceName}`} aria-valuenow={Math.round(job.overallPercent)}><i style={{ width: `${job.overallPercent}%` }}/></div>}
        <div className="work-meta"><span>{formatBytes(job.processedBytes)} de {formatBytes(job.totalBytes)}</span><span>{Math.round(job.overallPercent)}%</span><span>{job.bytesPerSecond?`${formatBytes(job.bytesPerSecond)}/s · ${eta(job.estimatedSecondsRemaining)}`:`${job.processedItems.toLocaleString("pt-BR")} de ${job.totalItems.toLocaleString("pt-BR")} arquivos`}</span><span>{job.state==="completed"?elapsed(job):formatDate(job.updatedAt)}</span></div>
        <p className="work-next">{jobNextStep(job)}</p>
        {heartbeat!=="current"&&<p className={`work-heartbeat ${heartbeat}`}><AlertTriangle/>{heartbeatLabel(job,clock)}. {heartbeat==="stalled"?"Abra os detalhes para identificar a etapa antes de decidir pausar ou cancelar.":"O trabalho começará assim que houver capacidade."}</p>}
        {job.interruptionReason && <p className="work-reason">{job.interruptionReason}</p>}
      </div>
      <div className="work-actions">
        {["analyzing", "consolidating", "protecting"].includes(job.state) && <button disabled={!!busy} onClick={() => act(job, "paused")}><Pause/>Pausar</button>}
        {job.state === "paused" && <button disabled={!!busy} onClick={() => act(job, "running")}><Play/>Retomar</button>}
        {job.state === "interrupted" && <button disabled={!!busy} onClick={() => resume(job,"Trabalho retomado")}><Play/>Retomar</button>}
        {["queued", "analyzing", "consolidating", "protecting", "paused"].includes(job.state) && <button className="subtle-danger" disabled={!!busy} onClick={() => act(job, "canceled")}>Cancelar</button>}
        {job.state === "canceled" && <button disabled={!!busy} onClick={() => resume(job,"Nova tentativa iniciada")}><RotateCcw/>Tentar novamente</button>}
        {(job.state==="failed"||job.state==="backup_error")&&(queueOperation||job.failed>0)&&<button disabled={!!busy} onClick={async()=>{setBusy(job.jobId+"retry");try{if(queueOperation){await api.resumeJob(job.jobId);setNotice("Operação reenviada para continuar a etapa pendente")}else{const count=await api.retryFailed(job.jobId);setNotice(`${count} itens reenviados para processamento`)}}catch(error){setNotice(String(error))}finally{setBusy("")}}}><RotateCcw/>Reprocessar falhas</button>}
        {(job.operation&&job.operation!=="import")||job.sourcePath.startsWith("lumina://")?<details className="verification-details"><summary>Detalhes da operação</summary><p>{jobNextStep(job)}</p><p>{jobOperationLabel(job)}: {job.processedItems} de {job.totalItems} arquivos processados · {job.failed} falhas.</p></details>:(<button className="secondary" disabled={!!busy} onClick={() => job.state === "protection_pending" ? protect(job) : openJob(job.jobId)}>{job.state === "waiting_space" ? "Resolver espaço" : job.state === "ready" ? "Revisar" : job.state === "protection_pending" ? "Proteger agora" : job.state === "waiting_backup_space" ? "Resolver réplica" : "Detalhes"}</button>)}
      </div>
    </article>
  )};

  return <div className="activity-center">
    <div className="activity-hero"><div><p className="eyebrow">TRABALHOS E IMPORTAÇÕES</p><h2>Atividade da biblioteca</h2><p>Acompanhe o que está acontecendo e o que precisa da sua atenção.</p></div><div className="activity-summary"><span><strong>{active.length}</strong> em andamento</span><span><strong>{attention.length}</strong> aguardando você</span></div></div>
    {storageWarning&&<div className="storage-warning"><AlertTriangle/><div><strong>Desempenho e proteção reduzidos</strong><p>{storageWarning}</p></div></div>}
    {notice && <button className="activity-notice" role="status" onClick={() => setNotice("")}>{notice}<XCircle/></button>}
    <div className="activity-refresh"><button disabled={refreshing} onClick={async()=>{setRefreshing(true);try{await refreshJobs?.();const [work,items]=await Promise.all([api.backgroundWork(),api.events()]);setBackground(work);setEvents(items);setRefreshedAt(new Date().toLocaleTimeString("pt-BR"));}catch(error){setNotice(`Falha ao atualizar: ${String(error)}`)}finally{setRefreshing(false)}}}><RotateCcw/>{refreshing?"Atualizando…":"Atualizar atividades"}</button><small>{refreshedAt?`Consultado às ${refreshedAt}`:"Atualização automática enquanto o aplicativo estiver aberto"}</small></div>
    <nav className="activity-view-tabs" aria-label="Filtrar atividades">
      <button className={view==="all"?"active":""} aria-pressed={view==="all"} onClick={()=>setView("all")}>Visão geral <b>{jobs.length}</b></button>
      <button className={view==="active"?"active":""} aria-pressed={view==="active"} onClick={()=>setView("active")}>Em execução <b>{active.length}</b></button>
      <button className={view==="waiting"?"active":""} aria-pressed={view==="waiting"} onClick={()=>setView("waiting")}>Aguardando <b>{waiting.length}</b></button>
      <button className={view==="attention"?"active":""} aria-pressed={view==="attention"} onClick={()=>setView("attention")}>Atenção <b>{attention.length}</b></button>
      <button className={view==="history"?"active":""} aria-pressed={view==="history"} onClick={()=>setView("history")}>Histórico <b>{history.length}</b></button>
    </nav>
    {(view==="all"||view==="active")&&active.length > 0 && <section className="work-section"><h3>Em andamento <b>{active.length}</b></h3><div className="work-cards">{active.map(j => card(j))}</div></section>}
    {(view==="all"||view==="waiting")&&waiting.length>0&&<section className="work-section"><h3>Aguardando execução</h3><p>Trabalhos na fila aguardam a liberação dos recursos necessários.</p><div className="work-cards">{waiting.map(j=>card(j))}</div></section>}
    {view==="waiting"&&!waiting.length&&<p className="activity-empty">Nenhum trabalho na fila.</p>}
    {(view==="all"||view==="attention")&&attention.length > 0 && <section className="work-section"><h3>Precisa da sua atenção <b>{attention.length}</b></h3><div className="work-cards">{attention.map(j => card(j))}</div></section>}
    {view==="all"&&active.length === 0 && waiting.length===0 && attention.length === 0 && <div className="activity-empty"><CheckCircle2/><div><strong>Tudo em ordem</strong><p>Nenhum trabalho precisa da sua atenção.</p></div></div>}
    {view==="active"&&active.length===0&&<div className="activity-empty"><CheckCircle2/><div><strong>Nenhum trabalho em execução</strong><p>O Lumina está livre para uma nova tarefa.</p></div></div>}
    {view==="attention"&&attention.length===0&&<div className="activity-empty"><CheckCircle2/><div><strong>Nenhuma pendência</strong><p>Não há trabalhos aguardando uma decisão.</p></div></div>}
    {(view==="all"||view==="active")&&visibleBackground.length > 0 && <section className="background-work" aria-label="Processamento em segundo plano"><div className="background-work-heading"><Sparkles/><div><strong>Organização em segundo plano</strong><p>O Lumina prepara a biblioteca sem interromper seu uso; tarefas concluídas desaparecem daqui.</p></div></div><div className="background-work-items">{visibleBackground.map(work => <div className={`background-work-item ${work.state}`} key={work.stage}><span>{work.stage === "thumbnail" ? "Previews" : "Metadados"}</span><b>{work.state === "processing" ? "Processando" : work.state === "pending" ? "Na fila" : work.state === "attention" ? "Requer revisão" : "Limitações conhecidas"}</b><small>{work.failed > 0 ? `${work.failed.toLocaleString("pt-BR")} arquivos sem resultado compatível` : work.pending > 0 ? `${work.pending.toLocaleString("pt-BR")} restantes` : `${work.completed.toLocaleString("pt-BR")} concluídos`}</small>{(work.state === "processing" || work.state === "pending") && <div className="background-progress"><i style={{width:`${work.progressPercent}%`}}/></div>}</div>)}</div></section>}
    {view==="history"&&history.length===0&&<div className="activity-empty"><Clock3/><div><strong>Histórico vazio</strong><p>Os trabalhos concluídos aparecerão aqui.</p></div></div>}
    {history.length > 0 && (view==="history"?<section className="history-section"><div className="work-cards history-cards">{history.map(j=>card(j,true))}</div></section>:view==="all"&&<section className="history-section"><button className="history-toggle" onClick={() => setHistoryOpen(v => !v)} aria-expanded={historyOpen}><div><h3>Histórico recente</h3><span>{history.length} trabalhos encerrados</span></div><ChevronDown/></button>{historyOpen && <div className="work-cards history-cards">{history.map(j => card(j, true))}</div>}</section>)}
    <details className="technical-tools"><summary>Diagnósticos e relatórios</summary><p>Informações para suporte, incluindo memória, responsividade, filas e processos externos.</p><div><button onClick={async () => setNotice(`Diagnóstico completo exportado em ${(await api.exportDiagnostics()).path}`)}><FileDown/>Exportar diagnóstico do aplicativo</button><button disabled={!latestJob} onClick={async () => setNotice((await api.exportReport(latestJob, "jsonl")).path)}><FileDown/>Exportar relatório completo</button><button disabled={!latestJob} onClick={async () => setNotice((await api.exportReport(latestJob, "csv")).path)}><FileDown/>Exportar planilha CSV</button></div>{events.length > 0 && <details><summary>{events.length} eventos registrados</summary><div className="diagnostic-events">{events.slice(0, 50).map(e => <p key={e.id}><time>{formatDate(e.at)}</time><span>{e.details}</span></p>)}</div></details>}</details>
  </div>;
}
