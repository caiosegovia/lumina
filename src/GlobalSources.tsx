import { useEffect, useRef, useState } from "react";
import { Activity, Aperture, ArrowLeft, Database, FolderOpen, HardDrive, Images, LoaderCircle, Monitor, Moon, Plus, Settings, ShieldCheck, Sun, X } from "lucide-react";
import { api } from "./api";
import { globalApi, type CatalogPage, type ContentLocation, type GlobalContent, type GlobalSource, type GlobalStatus } from "./globalApi";
import { formatBytes, formatDate } from "./format";
import "./global-sources.css";
import SourceMediaDetails, { ContentThumbnail, mediaLabels } from "./SourceMediaDetails";
import VideoAnalysis from "./VideoAnalysis";
import ContentReview from "./ContentReview";
import TaskNotices from "./TaskNotices";
import { decisionLabels } from "./MediaComparison";
import CaptureWorkspace from "./CaptureWorkspace";
import ArchiveWorkspace from "./ArchiveWorkspace";
import GlobalLibrary from "./GlobalLibrary";
import GlobalProtection from "./GlobalProtection";
import DesktopControls from "./DesktopControls";
import CleanupWorkspace from "./CleanupWorkspace";
import CatalogRestoreWorkspace from "./CatalogRestoreWorkspace";
import ModalFrame from "./ModalFrame";
import SourceWorkflow from "./SourceWorkflow";
import { version as appVersion } from "../package.json";
import SourceDiscoveryWorkspace from "./SourceDiscoveryWorkspace";

const labels: Record<string, string> = {
  running: "Analisando", paused: "Pausada", interrupted: "Precisa retomar",
  incomplete: "Análise incompleta", completed: "Análise concluída",
};
const displayPath = (path: string) => path.startsWith("\\\\?\\UNC\\") ? `\\\\${path.slice(8)}` : path.startsWith("\\\\?\\") ? path.slice(4) : path;

export default function GlobalSources({ initial, back }: { initial: GlobalStatus | null; back?: () => void }) {
  const [status, setStatus] = useState(initial);
  const [sources, setSources] = useState<GlobalSource[]>([]);
  const [sourceId, setSourceId] = useState(() => localStorage.getItem("lumina-global-source") || "");
  const [path, setPath] = useState("");
  const [name, setName] = useState("");
  const [adding, setAdding] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [refresh, setRefresh] = useState(0);
  const [duplicates, setDuplicates] = useState(false);
  const [cursors, setCursors] = useState<number[]>([0]);
  const [page, setPage] = useState<CatalogPage<GlobalContent>>({ items: [] });
  const [selected, setSelected] = useState<GlobalContent>();
  const [comparing, setComparing] = useState<GlobalContent>();
  const [choosingComparison, setChoosingComparison] = useState(false);
  const [locationCursors, setLocationCursors] = useState<number[]>([0]);
  const [locations, setLocations] = useState<CatalogPage<ContentLocation>>({ items: [] });
  const [loadingContents, setLoadingContents] = useState(false);
  const [loadingLocations, setLoadingLocations] = useState(false);
  const [theme, setTheme] = useState(() => localStorage.getItem("lumina-theme") || "system");
  const [activePlan, setActivePlan] = useState<string>();
  const [settings, setSettings] = useState(false);
  const [reviewContent, setReviewContent] = useState<GlobalContent>();
  const [visited, setVisited] = useState<Set<string>>(new Set(["library"]));
  const scrollPositions = useRef<Record<string, number>>({});
  const contentRoot = useRef<HTMLElement>(null);
  const [view, setView] = useState(() => localStorage.getItem("lumina-global-view") || "library");
  const navigate = (next: string) => {
    scrollPositions.current[view] = contentRoot.current?.scrollTop || 0;
    setVisited(v=>new Set([...v,next]));setView(next);localStorage.setItem("lumina-global-view",next);
  };
  useEffect(()=>{if(contentRoot.current)contentRoot.current.scrollTop=scrollPositions.current[view]||0;},[view]);
  useEffect(()=>{setVisited(v=>new Set([...v,view]));},[view]);
  useEffect(() => {
    const media = window.matchMedia?.("(prefers-color-scheme: dark)");
    const apply = () => {
      const resolved = theme === "system" ? media?.matches ? "dark" : "light" : theme;
      document.documentElement.dataset.theme = resolved;
      document.documentElement.style.colorScheme = resolved;
    };
    apply(); localStorage.setItem("lumina-theme", theme);
    media?.addEventListener("change", apply);
    return () => media?.removeEventListener("change", apply);
  }, [theme]);

  // A single sequential observer; closing a screen does not stop its worker.
  useEffect(() => {
    if (!status) return;
    let live = true;
    let timer: ReturnType<typeof setTimeout>;
    const load = async () => {
      try {
        const [next, roots] = await Promise.all([globalApi.status(), globalApi.sources()]);
        if (!live) return;
        setStatus(next); setSources(roots);
        setSourceId(current => current && !roots.some(s => s.id === current) ? "" : current);
        timer = setTimeout(load, roots.some(s => s.run?.state === "running") ? 1000 : 5000);
      } catch (e) {
        if (live) { setError(String(e)); timer = setTimeout(load, 5000); }
      }
    };
    void load();
    return () => { live = false; clearTimeout(timer); };
  }, [status?.id, refresh]);

  const revision = sources.map(s => `${s.id}:${s.run?.id}:${s.run?.state}:${s.run?.processed}`).join("|");
  const cursor = cursors[cursors.length - 1];
  useEffect(() => {
    if (!status) return;
    let live = true;
    setLoadingContents(true);
    globalApi.contents(choosingComparison ? undefined : sourceId || undefined, cursor, duplicates).then(next => {
      if (live) setPage(next);
    }).catch(e => { if (live) { setPage({ items: [] }); setError(String(e)); } })
      .finally(() => { if (live) setLoadingContents(false); });
    return () => { live = false; };
  }, [status?.id, sourceId, cursor, duplicates, revision, refresh, choosingComparison]);

  const locationCursor = locationCursors[locationCursors.length - 1];
  useEffect(() => {
    if (!selected) return;
    let live = true;
    setLoadingLocations(true);
    globalApi.locations(selected.id, locationCursor).then(next => { if (live) setLocations(next); })
      .catch(e => { if (live) { setLocations({ items: [] }); setError(String(e)); } })
      .finally(() => { if (live) setLoadingLocations(false); });
    return () => { live = false; };
  }, [selected?.id, locationCursor, revision]);

  const action = async (work: () => Promise<unknown>) => {
    setBusy(true); setError("");
    try { await work(); setRefresh(n => n + 1); } catch (e) { setError(String(e)); }
    finally { setBusy(false); }
  };
  const chooseSource = (id: string) => {
    setReviewContent(undefined);
    setSourceId(id); localStorage.setItem("lumina-global-source", id);
    setCursors([0]); setSelected(undefined); setPage({ items: [] });
    setComparing(undefined); setChoosingComparison(false);
    // Re-selecting the current source also clears the list. Explicitly reload
    // it even when sourceId and the numeric cursor remain unchanged.
    setRefresh(n => n + 1);
  };
  const source = sources.find(s => s.id === sourceId);
  const running = sources.some(s => s.run?.state === "running");
  const run = source?.run;
  const select = (item: GlobalContent) => {
    if (choosingComparison && selected) {
      if (item.id !== selected.id) { setComparing(item); setChoosingComparison(false); setCursors([0]); }
      return;
    }
    setSelected(item); setComparing(undefined); setLocationCursors([0]); setLocations({ items: [] });
  };

  const sourceViews = ["source","review","archive","inventory"];
  const openSource = (id:string) => {setActivePlan(undefined);chooseSource(id);navigate("source");};
  const sourceHeading = source?.name || "Todas as fontes";
  return <div className="global-app workspace-shell">
    <aside className="workspace-sidebar">
      <div className="workspace-brand"><Aperture/><strong>lumina</strong></div>
      <button className="workspace-add" onClick={()=>setAdding(true)}><Plus/><span>Adicionar fotos</span></button>
      <nav aria-label="Navegação principal">{([["library","Biblioteca",Images],["sources","Fontes",HardDrive],["activity","Atividade",Activity],["protection","Proteção",ShieldCheck]] as const).map(([id,label,Icon])=><button key={id} aria-current={(view===id||(id==="sources"&&sourceViews.includes(view)))?"page":undefined} onClick={()=>navigate(id)}><Icon/><span>{label}</span></button>)}</nav>
      <div className="workspace-source-links"><small>FONTES</small>{sources.map(s=><button key={s.id} className={sourceId===s.id&&sourceViews.includes(view)?"current":""} title={displayPath(s.path)} onClick={()=>openSource(s.id)}><HardDrive/><span>{s.name}<small>{s.run?labels[s.run.state]||"Precisa conferir":"Ainda não analisada"}</small></span></button>)}</div>
      <div className="workspace-sidebar-footer"><button onClick={()=>setSettings(true)}><Settings/><span>Configurações</span></button>{back&&<button onClick={back}><Database/><span>Biblioteca anterior</span></button>}<small>Lumina {appVersion}</small></div>
    </aside>
    <div className="workspace-main">
      <header className="workspace-topbar"><span>{sourceViews.includes(view)?"Fontes":({library:"Biblioteca",sources:"Fontes",activity:"Atividade",protection:"Proteção",cleanup:"Proteção"} as Record<string,string>)[view]||"Biblioteca"}</span><div className="global-actions"><button className="workspace-task" onClick={()=>navigate("activity")}><Activity/>{running?"Análise em andamento":"Atividade"}</button><div className="theme-switcher" role="group" aria-label="Tema da interface">{([["light", "Usar tema claro", Sun], ["system", "Seguir tema do Windows", Monitor], ["dark", "Usar tema escuro", Moon]] as const).map(([value,label,Icon])=><button key={value} aria-label={label} aria-pressed={theme===value} className={theme===value?"active":""} onClick={()=>setTheme(value)}><Icon/></button>)}</div></div></header>
      <main className="workspace-content" ref={contentRoot}>
        {error&&<div className="global-error" role="alert"><p>{error}</p><button onClick={()=>{setError("");setRefresh(n=>n+1);}}>Tentar novamente</button></div>}
        {!status ? <section className="photo-empty first-use"><Images/><h1>Um lugar para suas fotografias.</h1><p>Adicione uma pasta, um cartão ou um HD.<br/>Veja suas fotos antes de decidir o que copiar.</p><button className="primary" onClick={()=>setAdding(true)}><Plus/>Adicionar fotos e vídeos</button><details><summary>Restaurar um backup existente</summary><CatalogRestoreWorkspace/></details></section> : <>
          <div hidden={view!=="library"}><GlobalLibrary revision={`${revision}:${refresh}`} known onInspect={content=>{chooseSource("");setReviewContent(content);navigate("review");}} onAdd={()=>setAdding(true)} onReview={()=>navigate(sourceId?"source":"sources")} onChanged={()=>setRefresh(v=>v+1)}/></div>
          {view==="sources"&&<section><div className="global-title"><div><h1>Fontes</h1><p>Escolha uma pasta para ver suas fotos, retomar uma análise ou continuar a cópia.</p></div><button onClick={()=>setAdding(true)}><Plus/>Adicionar fotos</button></div><div className="source-cards">{sources.map(s=><article key={s.id}><HardDrive/><h2>{s.name}</h2><p className="source-path">{displayPath(s.path)}</p><p>{s.run?`${labels[s.run.state]} · ${s.run.processed} arquivos identificados`:"Ainda não analisada"}</p><button className="primary" onClick={()=>openSource(s.id)}>Abrir fonte</button></article>)}</div>{!sources.length&&<div className="photo-empty"><FolderOpen/><h2>Adicione sua primeira fonte</h2><p>Os originais continuam onde estão. A cópia será uma decisão separada.</p><button onClick={()=>setAdding(true)}>Escolher pasta</button></div>}<details className="workspace-advanced"><summary>Procurar pastas de mídia em um disco</summary><SourceDiscoveryWorkspace onRegistered={id=>{openSource(id);setRefresh(v=>v+1);}}/></details></section>}
          {sourceViews.includes(view)&&<>
            <div className={`source-context ${view==="source"?"source-home-context":""}`}><button onClick={()=>navigate("sources")}><ArrowLeft/>Fontes</button><span>{sourceHeading}</span></div>
            <div className="global-title source-heading"><div><h1>{view==="review"?"Revisar versões":view==="archive"?"Conferir cópia":view==="inventory"?"Arquivos e locais":sourceHeading}</h1><p>{source?displayPath(source.path):"Resultados de todas as fontes analisadas"}</p></div>{source&&<div className="global-actions">{run?.state==="running"?<button disabled={busy} onClick={()=>void action(()=>globalApi.pause(run.id))}>Pausar análise</button>:<>{run&&["paused","interrupted","incomplete"].includes(run.state)&&<button disabled={busy||running} onClick={()=>void action(()=>globalApi.start(source.id,run.id))}>Retomar análise</button>}<button disabled={busy||running} onClick={()=>void action(()=>globalApi.start(source.id))}>{run?"Atualizar análise":"Analisar pasta"}</button></>}</div>}</div>
            {run&&<div className="source-run-status" role="status"><span>{run.state==="running"&&<LoaderCircle className="spin"/>}{labels[run.state]} · {run.processed} arquivos · {formatBytes(run.bytes)}</span>{run.errors>0&&<strong>{run.errors} falhas de acesso</strong>}{run.lastError&&<p>{run.lastError}</p>}{run.state==="incomplete"&&<p>A análise ficou incompleta. Confira o acesso à pasta e retome; nenhuma ausência foi confirmada.</p>}</div>}
            <div role="group" className="source-steps" aria-label="Etapas da fonte">{[["source","Fotos e escolhas"],["review","Revisar versões"],["archive","Destino e cópia"]].map(([id,label])=><button key={id} aria-pressed={view===id} onClick={()=>navigate(id)}>{label}</button>)}<details><summary>Detalhes da fonte</summary>{source&&<p className="source-path">{displayPath(source.path)}</p>}<button onClick={()=>navigate("inventory")}>Arquivos e locais</button>{source&&<label>Conteúdo<select value={source.area||"personal"} disabled={busy||running} onChange={e=>void action(()=>globalApi.sourceArea(source.id,e.target.value))}><option value="personal">Pessoal</option><option value="whatsapp">WhatsApp</option></select></label>}{source?.takeout&&<p>Takeout: {source.takeout.matched} JSONs associados · {source.takeout.unmatched} sem correspondência · {source.takeout.invalid} inválidos.</p>}</details></div>
          </>}
          {sourceId&&visited.has("source")&&<div hidden={view!=="source"}><SourceWorkflow key={sourceId} sourceId={sourceId} revision={`${revision}:${refresh}`} onChanged={()=>setRefresh(v=>v+1)} onOpen={content=>{setReviewContent(content);navigate("review");}} onCopy={()=>navigate("archive")}/></div>}
          {view==="source"&&!sourceId&&<div className="photo-empty"><h2>Escolha uma fonte</h2><button onClick={()=>navigate("sources")}>Ver minhas fontes</button></div>}
          {visited.has("review")&&<div hidden={view!=="review"}><CaptureWorkspace key={sourceId} sourceId={sourceId||undefined} initialContent={reviewContent} revision={`${revision}:${refresh}`} onChanged={()=>setRefresh(v=>v+1)}/><details className="workspace-advanced"><summary>Analisar semelhanças entre vídeos</summary><VideoAnalysis key={sourceId} sourceId={sourceId||undefined}/></details><button onClick={()=>navigate("archive")}>Continuar para destino e cópia</button></div>}
          {visited.has("archive")&&<div hidden={view!=="archive"}><ArchiveWorkspace key={sourceId} sourceId={sourceId||undefined} initialPlanId={activePlan} onChanged={()=>setRefresh(v=>v+1)} onLibrary={()=>navigate("library")}/></div>}
          {view==="activity"&&<section><div className="global-title"><div><h1>Atividade</h1><p>Abra um trabalho para continuar no ponto em que parou.</p></div></div><div className="source-cards">{sources.filter(s=>s.run).map(s=><article key={s.id}><h2>{s.name}</h2><p>{labels[s.run!.state]} · {s.run!.processed} arquivos</p><button onClick={()=>openSource(s.id)}>Abrir trabalho</button></article>)}</div><GlobalCopyActivity onOpen={(id,plan)=>{chooseSource(id||"");setActivePlan(plan);navigate("archive");}}/><TaskNotices/></section>}
          {visited.has("protection")&&<div hidden={view!=="protection"}><GlobalProtection/><details className="workspace-advanced"><summary>Liberar espaço nas fontes</summary><button onClick={()=>navigate("cleanup")}>Conferir condições para liberar espaço</button></details></div>}
          {view==="cleanup"&&<CleanupWorkspace sourceId={sourceId||undefined} onNavigate={navigate}/>}
          <div hidden={view!=="inventory"}>
          <label className="global-filter"><input type="checkbox" checked={duplicates} onChange={e => { setDuplicates(e.target.checked); setCursors([0]); setSelected(undefined); }} /> Mostrar apenas conteúdos com cópias idênticas</label>
          <div className="global-comparison">
            <section aria-label="Conteúdos da fonte" aria-busy={loadingContents}>
              {choosingComparison && <p className="source-media-warning">Escolha outro arquivo entre todas as fontes analisadas. A referência continua aberta ao lado.</p>}
              {page.items.map(item => <button key={item.id} className={`global-content ${selected?.id === item.id ? "selected" : ""}`} aria-pressed={selected?.id === item.id} onClick={() => select(item)}>
                <ContentThumbnail content={item} /><span className="global-content-name"><strong>{item.filename}</strong><small>{formatBytes(item.bytes)}</small>{item.mediaState && <small>{mediaLabels[item.mediaState] || "Precisa conferir"}</small>}{item.decision && <span className={`global-pill decision-${item.decision}`}>{decisionLabels[item.decision]}</span>}</span><span className="global-pill">{item.copies === 1 ? "1 local" : `${item.copies} cópias idênticas`}</span>
              </button>)}
              {page.items.length === 0 && <p className="global-empty">{loadingContents ? "Consultando conteúdos…" : source && !run ? "Esta fonte ainda não foi analisada." : duplicates ? "Nenhum grupo de cópias idênticas encontrado nesta seleção." : "Nenhum conteúdo identificado nesta seleção."}</p>}
              <div className="global-pagination"><button disabled={cursors.length === 1 || loadingContents} onClick={() => setCursors(v => v.slice(0, -1))}>Anterior</button><span>Página {cursors.length}</span><button disabled={page.next == null || loadingContents} onClick={() => setCursors(v => [...v, page.next!])}>Próxima</button></div>
            </section>
            <section className="global-detail" aria-label="Locais do conteúdo" aria-busy={loadingLocations}>
              {!selected ? <p className="global-empty">Selecione um conteúdo para conferir os locais das cópias nas fontes analisadas.</p> : <>
                <h2>{selected.filename}</h2><p>{formatBytes(selected.bytes)} por arquivo</p>
                {!comparing && <SourceMediaDetails key={`preview-${selected.id}`} content={selected} compact />}
                <ContentReview key={selected.id} content={selected} target={comparing} choosing={choosingComparison} onChoose={() => { setChoosingComparison(v => !v); setCursors([0]); setDuplicates(false); }} onCompared={item => { setComparing(item); setChoosingComparison(false); setCursors([0]); }} onCloseComparison={() => setComparing(undefined)} onChanged={() => setRefresh(v => v + 1)} />
                <details><summary>Identidade SHA-256</summary><code>{selected.sha256}</code></details>
                <details className="global-locations"><summary>Locais nas fontes</summary><p>Última observação de cada cópia.</p>
                {locations.items.map(location => <article key={location.id} className="global-location"><strong>{location.sourceName}</strong><span className="global-pill">{location.state === "observed" ? "Identificada na análise" : location.state === "missing" ? "Não encontrada na última análise completa" : "Precisa conferir"}</span><p>{displayPath(location.path)}</p><small>Última observação: {formatDate(location.lastSeenAt)}</small></article>)}
                <div className="global-pagination"><button disabled={locationCursors.length === 1 || loadingLocations} onClick={() => setLocationCursors(v => v.slice(0, -1))}>Locais anteriores</button><button disabled={locations.next == null || loadingLocations} onClick={() => setLocationCursors(v => [...v, locations.next!])}>Próximos locais</button></div>
                </details>
              </>}
            </section>
          </div>
          </div>
        </>}
      </main>
    </div>
    {adding&&<ModalFrame label="Adicionar fotos e vídeos" onClose={()=>{if(!busy)setAdding(false);}} className="global-app review-backdrop"><section className="review-comparator add-source-dialog"><div className="global-title"><h1>Adicionar fotos e vídeos</h1><button aria-label="Fechar" disabled={busy} onClick={()=>setAdding(false)}><X/></button></div><p>Escolha uma pasta para analisar. Nada será copiado ou excluído nesta etapa.</p><form className="global-registration" onSubmit={e=>{e.preventDefault();void action(async()=>{const catalog=status||await globalApi.create();const id=await globalApi.register(path,name);setStatus(catalog);chooseSource(id);navigate("source");await globalApi.start(id);setAdding(false);setPath("");setName("");});}}><label>Pasta a analisar<input required value={path} onChange={e=>setPath(e.target.value)} placeholder="D:\Fotos"/></label><button type="button" disabled={busy} onClick={()=>void action(async()=>{const chosen=await api.chooseFolder();if(chosen){setPath(chosen);if(!name)setName(chosen.split(/[\/]/).filter(Boolean).at(-1)||"");}})}><FolderOpen/>Escolher pasta</button><label>Nome da fonte<input value={name} onChange={e=>setName(e.target.value)} placeholder="Ex.: Cartão da câmera"/></label><p>Inclui as subpastas. O Lumina identifica as mídias e prepara prévias; você escolhe o que preservar e o destino depois.</p>{error&&<p role="alert">{error}</p>}<div className="global-actions"><button type="button" disabled={busy} onClick={()=>setAdding(false)}>Cancelar</button><button className="primary" disabled={busy||running||!path.trim()}>{busy?"Iniciando…":"Analisar pasta"}</button></div>{running&&<p>Aguarde ou pause a análise em andamento antes de adicionar outra.</p>}</form></section></ModalFrame>}
    {settings&&<ModalFrame label="Configurações" onClose={()=>setSettings(false)} className="global-app review-backdrop"><section className="review-comparator"><div className="global-title"><h1>Configurações</h1><button onClick={()=>setSettings(false)}>Fechar</button></div><DesktopControls/>{status&&<details><summary>Local do catálogo</summary><p className="source-path">{displayPath(status.path)}</p></details>}</section></ModalFrame>}
  </div>;
}

function GlobalCopyActivity({onOpen}:{onOpen:(source:string|undefined,plan:string)=>void}) {
  const [plans,setPlans]=useState<Awaited<ReturnType<typeof globalApi.plans>>>([]),[error,setError]=useState("");
  useEffect(()=>{let live=true,timer:ReturnType<typeof setTimeout>;const load=async()=>{try{const next=await globalApi.plans();if(live){setPlans(next);setError("");}}catch(e){if(live)setError(String(e));}finally{if(live)timer=setTimeout(load,2000);}};void load();return()=>{live=false;clearTimeout(timer);};},[]);
  const states:Record<string,string>={building:"Preparando plano",ready:"Aguardando aprovação",running:"Copiando e conferindo",paused:"Pausada",interrupted:"Precisa retomar",completed:"Cópia concluída",incomplete:"Há pendências",stale:"Prepare um novo plano"};
  return <section aria-label="Trabalhos de cópia"><h2>Cópias</h2>{error&&<p role="alert">{error}</p>}{!plans.length&&!error&&<p className="global-muted">Nenhuma cópia preparada. Abra uma fonte para continuar.</p>}{plans.map(plan=><article className="activity-copy" key={plan.id}><div><strong>{states[plan.state]||plan.state}</strong><p>{plan.verified} de {plan.items} conteúdos conferidos · {formatDate(plan.createdAt)}</p></div><button onClick={()=>onOpen(plan.sourceId,plan.id)}>Abrir cópia</button></article>)}</section>;
}
