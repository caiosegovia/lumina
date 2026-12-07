import { useEffect, useState } from "react";
import { Database, FolderOpen, HardDrive, LoaderCircle, Monitor, Moon, Plus, Sun } from "lucide-react";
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
  const [view, setView] = useState(() => localStorage.getItem("lumina-global-view") || "library");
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

  return <div className="global-app">
    <header className="global-header">
      <div className="brand"><div className="brand-mark">L</div><div><strong>Lumina</strong><small>Organize suas fontes</small></div></div>
      <div className="theme-switcher" role="group" aria-label="Tema da interface">
        {([["light", "Usar tema claro", Sun], ["system", "Seguir tema do Windows", Monitor], ["dark", "Usar tema escuro", Moon]] as const).map(([value, label, Icon]) =>
          <button key={value} aria-label={label} aria-pressed={theme === value} onClick={() => setTheme(value)}><Icon /></button>)}
      </div>
    </header>
    <DesktopControls/>
    {status&&<TaskNotices/>}
    {error && <div className="global-error" role="alert"><p>{error}</p><button onClick={() => { setError(""); setRefresh(n => n + 1); }}>Tentar novamente</button></div>}
    {!status ? <main className="global-welcome">
      <Database size={40} /><h1>Comece conhecendo suas fontes</h1>
      <p>Cadastre cartões, HDs e pastas. O catálogo fica neste computador e permite encontrar cópias idênticas entre as fontes antes de copiar para o acervo.</p>
      <p>Você escolhe quando analisar cada pasta. Não é necessário configurar o disco de destino agora.</p>
      <button className="primary" disabled={busy} onClick={() => void action(async () => setStatus(await globalApi.create()))}>Criar catálogo local</button>
      {back && <button onClick={back}>Voltar</button>}
      <details><summary>Já tenho um backup do catálogo</summary><CatalogRestoreWorkspace/></details>
    </main> : <>
      <section className="global-overview" aria-label="Panorama do catálogo">
        <div><strong>{status.sources}</strong><span>Fontes cadastradas</span></div>
        <div><strong>{status.contents}</strong><span>Conteúdos identificados, incluindo histórico</span></div>
        <div><strong>{status.occurrences}</strong><span>Locais na última observação</span></div>
        <div><strong>{status.duplicateGroups}</strong><span>Grupos com cópias idênticas</span></div>
      </section>
      <div className="global-workspace">
        <aside className="global-sources">
          <div className="global-title"><h2>Fontes</h2><button aria-label="Cadastrar fonte" onClick={() => setAdding(v => !v)}><Plus /></button></div>
          <button className={`global-source ${sourceId === "" ? "selected" : ""}`} aria-pressed={sourceId === ""} onClick={() => chooseSource("")}><Database /><span><strong>Todas as fontes analisadas</strong><small>Comparação global</small></span></button>
          {sources.map(s => <button key={s.id} className={`global-source ${sourceId === s.id ? "selected" : ""}`} aria-pressed={sourceId === s.id} onClick={() => chooseSource(s.id)}>
            <HardDrive /><span><strong>{s.name}</strong><small title={displayPath(s.path)}>{displayPath(s.path)}</small><span className={`global-pill ${s.run?.state || "new"}`}>{s.run ? labels[s.run.state] || "Estado desconhecido" : "Ainda não analisada"}</span>{s.run && <small>{s.run.processed} arquivos identificados</small>}</span>
          </button>)}
          {sources.length === 0 && <p className="global-muted">Cadastre a primeira pasta. Outras fontes poderão ser adicionadas depois.</p>}
          <p className="global-muted">Os resultados representam as análises feitas. Uma fonte não analisada pode revelar novas cópias ou versões.</p>
        </aside>
        <main className="global-results">
          {adding && <form className="global-registration" onSubmit={e => { e.preventDefault(); void action(async () => {
            const id = await globalApi.register(path, name); chooseSource(id); setAdding(false); setPath(""); setName("");
          }); }}>
            <h2>Cadastrar uma pasta</h2>
            <label>Nome da fonte<input value={name} onChange={e => setName(e.target.value)} placeholder="Ex.: Cartão da câmera" /></label>
            <label>Pasta a analisar<input required value={path} onChange={e => setPath(e.target.value)} placeholder="D:\Fotos" /></label>
            <div className="global-actions"><button type="button" onClick={() => void action(async () => { const chosen = await api.chooseFolder(); if (chosen) setPath(chosen); })}><FolderOpen /> Escolher pasta</button><button className="primary" disabled={busy || !path.trim()}>Cadastrar pasta</button><button type="button" onClick={() => setAdding(false)}>Cancelar</button></div>
            <p>Apenas a pasta escolhida será cadastrada. Depois, clique em “Atualizar análise” para ler os arquivos.</p>
          </form>}
          {adding&&<SourceDiscoveryWorkspace onRegistered={id=>{chooseSource(id);setAdding(false);setRefresh(v=>v+1);}}/>}
          <div className="global-title"><div><h1>{view==="library" ? source ? `Acervo · origem ${source.name}` : "Acervo centralizado" : source?.name || "Todas as fontes analisadas"}</h1><p>{source ? displayPath(source.path) : view==="library" ? "Capturas preservadas com cópia física registrada, pesquisáveis por todas as origens conhecidas." : "Conteúdos agrupados por igualdade dos bytes, com todos os locais conhecidos."}</p></div>
            {source && <div className="global-actions">
              {run?.state === "running" ? <button disabled={busy} onClick={() => void action(() => globalApi.pause(run.id))}>Pausar análise</button> : <>
                {run && ["paused", "interrupted", "incomplete"].includes(run.state) && <button disabled={busy || running} onClick={() => void action(() => globalApi.start(source.id, run.id))}>Retomar análise</button>}
                <button className="primary" disabled={busy || running} onClick={() => void action(() => globalApi.start(source.id))}>Atualizar análise</button>
              </>}
            </div>}
          </div>
          {run && <div className="global-progress" role="status">
            <span className={`global-pill ${run.state}`}>{labels[run.state] || "Estado desconhecido"}</span>
            <span>{run.processed} arquivos · {formatBytes(run.bytes)} lidos · {run.excluded} fora dos formatos de mídia · {run.errors} falhas de acesso</span>
            {run.state === "running" && <span><LoaderCircle className="spin" /> Identificando arquivos, lendo metadados e preparando prévias; o total ainda pode crescer.</span>}
            {run.lastError && <p>{run.lastError}</p>}
            {run.state === "incomplete" && <p>Nenhuma ausência foi confirmada nesta análise. Corrija o acesso e retome.</p>}
            {["paused", "interrupted", "incomplete"].includes(run.state) && <p>Ao retomar, a fonte será percorrida e os arquivos serão conferidos novamente; o histórico permanece.</p>}
          </div>}
          {view!=="library"&&<div className="global-notice">Confira as mídias, compare possíveis versões e registre o que preservar. Seus arquivos permanecem nas fontes durante a revisão.</div>}
          {source?.takeout&&<p className="global-notice"><strong>Takeout:</strong> {source.takeout.matched} JSONs associados às mídias · {source.takeout.unmatched} sem correspondência · {source.takeout.invalid} inválidos. Datas e GPS suplementares aparecem nos metadados; conflitos ficam sinalizados para revisão. Álbuns do Google Fotos não são importados nesta etapa.</p>}
          {source&&view!=="library"&&<label className="archive-plan-select">Conteúdo desta fonte<select value={source.area||"personal"} disabled={busy||running} onChange={e=>void action(()=>globalApi.sourceArea(source.id,e.target.value))}><option value="personal">Pessoal</option><option value="whatsapp">WhatsApp — pasta separada no acervo</option></select></label>}
          <div className="review-lanes" role="group" aria-label="Área de trabalho">{[["library","Biblioteca"],["review", "Revisar capturas"], ["archive","Plano e cópia"], ["protection","Proteção e catálogo"], ["cleanup","Liberar espaço"], ["inventory", "Inventário de arquivos"]].map(([value,label])=><button key={value} aria-pressed={view===value} onClick={()=>{setView(value);localStorage.setItem("lumina-global-view",value);}}>{label}</button>)}</div>
          {view === "cleanup" ? <CleanupWorkspace key={sourceId} sourceId={sourceId||undefined} onNavigate={next=>{setView(next);localStorage.setItem("lumina-global-view",next);}}/> : view === "protection" ? <GlobalProtection sourceId={sourceId||undefined}/> : view === "library" ? <GlobalLibrary key={sourceId} sourceId={sourceId||undefined} revision={`${revision}:${refresh}`} onReview={()=>{setView("review");localStorage.setItem("lumina-global-view","review");}} onChanged={()=>setRefresh(v=>v+1)}/> : view === "review" ? <><CaptureWorkspace key={sourceId} sourceId={sourceId || undefined} revision={`${revision}:${refresh}`} onChanged={()=>setRefresh(v=>v+1)} /><VideoAnalysis key={`video-${sourceId}`} sourceId={sourceId||undefined}/></> : view === "archive" ? <ArchiveWorkspace key={sourceId} sourceId={sourceId||undefined} onChanged={()=>setRefresh(v=>v+1)} /> : <>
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
          </>}
        </main>
      </div>
      <footer className="global-footer"><Database /> Catálogo neste computador: <span>{displayPath(status.path)}</span></footer>
    </>}
  </div>;
}
