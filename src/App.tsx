import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  Activity,
  Album as AlbumIcon,
  Archive,
  ClipboardCheck,
  Check,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  Cloud,
  Copy,
  Database,
  Folder,
  FolderOpen,
  HardDrive,
  Images,
  LayoutDashboard,
  LoaderCircle,
  Monitor,
  Moon,
  Plus,
  RefreshCw,
  Search,
  Sparkles,
  Sun,
  Tags,
  ShieldCheck,
  UserRound,
  X,
} from "lucide-react";
import { api } from "./api";
import { globalApi, type GlobalStatus } from "./globalApi";
import GlobalSources from "./GlobalSources";
import CatalogRestoreWorkspace from "./CatalogRestoreWorkspace";
import Gallery, { MediaThumb, openGalleryWithFilters } from "./Gallery";
import ActivityCenter from "./ActivityCenter";
import ModalFrame from "./ModalFrame";
import { copyEvidenceLabel } from "./jobState";
import LibraryHealthIndicator from "./LibraryHealthIndicator";
import { waitForJob } from "./jobObserver";
import Discovery from "./Discovery";
import TechnicalFailures from "./TechnicalFailures";
import { isJobPollingFast, jobBucket, jobCompletionMessage, jobStateLabel, jobStageLabels } from "./jobState";
import "./gallery.css";
import { formatBytes, formatDate } from "./format";
import type {
  Album,
  CleanupPlan,
  DashboardStats,
  InsightReport,
  DuplicateGroup,
  DuplicateStatus,
  ImportEvent,
  ImportSummary,
  JobOverview,
  JobProgress,
  LibraryConfig,
  LibraryStartupStatus,
  LibraryHealth,
  PersonInfo,
  ProtectionQueueStats,
  RecoverableJob,
  Source,
  SavedView,
  TagInfo,
  StoragePlan,
  ThumbnailAudit,
  ThumbnailRepairProgress,
  ReviewSummary,
  View,
} from "./types";
const nav = [
  { id: "dashboard", label: "Visão geral", icon: LayoutDashboard },
  { id: "library", label: "Biblioteca", icon: Images },
  { id: "discover", label: "Descobrir", icon: Sparkles },
  { id: "review", label: "Revisão", icon: ClipboardCheck },
  { id: "sources", label: "Fontes", icon: HardDrive },
  { id: "duplicates", label: "Duplicatas", icon: Copy },
  { id: "albums", label: "Álbuns", icon: AlbumIcon },
  { id: "activity", label: "Atividade", icon: Activity },
  { id: "protection", label: "Proteção", icon: ShieldCheck },
] as const;
document.title = "Lumina Ready";
void api.signalReady();
export default function App() {
  const [entry, setEntry] = useState<"legacy" | "global">();
  const [catalog, setCatalog] = useState<GlobalStatus | null>(null);
  const [error, setError] = useState("");
  const [retry, setRetry] = useState(0);
  useEffect(() => {
    let live = true;
    setError("");
    globalApi.status().then(async next => {
      const existing = next ? null : await api.getLibrary();
      if (live) { setCatalog(next); setEntry(next || !existing ? "global" : "legacy"); }
    }).catch(e => { if (live) setError(String(e)); });
    return () => { live = false; };
  }, [retry]);
  if (error) return <main className="global-app"><div role="alert"><h1>Não foi possível abrir o catálogo</h1><p>{error}</p><button onClick={() => setRetry(n => n + 1)}>Tentar novamente</button></div><CatalogRestoreWorkspace/></main>;
  if (!entry) return <div className="splash"><LoaderCircle className="spin" />Abrindo o Lumina…</div>;
  if (entry === "global") return <GlobalSources initial={catalog} back={() => setEntry("legacy")} />;
  return <LegacyApp onSources={() => setEntry("global")} />;
}

function LegacyApp({ onSources }: { onSources: () => void }) {
  const [library, setLibrary] = useState<LibraryConfig | null | undefined>(),
    [startup, setStartup] = useState<LibraryStartupStatus>(),
    [startupError, setStartupError] = useState(""),
    [startupRetry, setStartupRetry] = useState(0),
    [view, setView] = useState<View>("dashboard"),
    [importOpen, setImportOpen] = useState(false),
    [jobId, setJobId] = useState<string>(),
    [jobs, setJobs] = useState<JobOverview[]>([]),
    [toast, setToast] = useState(""),
    previous = useRef(new Map<string, string>()),
    pollingFast = useRef(false);
  const jobsLoader=useRef<()=>Promise<void>>(async()=>{});
  const [theme, setTheme] = useState<"system" | "light" | "dark">(() => {
    const saved = localStorage.getItem("lumina-theme");
    return saved === "light" || saved === "dark" ? saved : "system";
  });
  useEffect(() => {
    const media = window.matchMedia?.("(prefers-color-scheme: dark)");
    const apply = () => {
      const resolved = theme === "system" ? (media?.matches ? "dark" : "light") : theme;
      document.documentElement.dataset.theme = resolved;
      document.documentElement.style.colorScheme = resolved;
    };
    localStorage.setItem("lumina-theme", theme);
    apply();
    media?.addEventListener?.("change", apply);
    return () => media?.removeEventListener?.("change", apply);
  }, [theme]);
  useEffect(() => {
    let live = true;
    setStartupError("");
    Promise.all([api.getLibrary(), api.libraryStartupStatus()]).then(([configured, status]) => {
      if(!live)return;
      setLibrary(configured);
      setStartup(status);
    }).catch(error=>{if(live)setStartupError(String(error));});
    return()=>{live=false;};
  }, [startupRetry]);
  useEffect(()=>{
    const error=(event:ErrorEvent)=>{if(event.message?.startsWith("ResizeObserver loop"))return;void api.recordClientError("frontend_error",event.message||"Erro não identificado")};
    const rejection=(event:PromiseRejectionEvent)=>void api.recordClientError("unhandled_rejection",event.reason instanceof Error?event.reason.message:String(event.reason));
    window.addEventListener("error",error);
    window.addEventListener("unhandledrejection",rejection);
    return()=>{window.removeEventListener("error",error);window.removeEventListener("unhandledrejection",rejection)};
  },[]);
  useEffect(() => {
    const beat = () => void api.heartbeat();
    beat();
    const timer = setInterval(beat, 5000);
    return () => clearInterval(timer);
  }, []);
  useEffect(() => {
    if (!library) return;
    let live = true;
    let request = 0;
    const load = () => {
      const id = ++request;
      return api
        .jobs()
        .then((next) => {
          if(!live || id !== request)return;
          next.forEach((j) => {
            const old = previous.current.get(j.jobId);
            if (
              old &&
              old !== j.state &&
              ["ready", "completed", "failed"].includes(j.state)
            )
              setToast(
                j.state === "ready"
                  ? `Análise de ${j.sourceName} pronta para revisão`
                  : j.state === "completed"
                    ? jobCompletionMessage(j)
                    : `Falha no trabalho de ${j.sourceName}`,
              );
            previous.current.set(j.jobId, j.state);
          });
          pollingFast.current=isJobPollingFast(next);
          setJobs(next);
        })
        .catch((error) => { if(id===request&&live)throw error; });
    };
    jobsLoader.current=load;
    void load().catch(()=>{});
    let timer:ReturnType<typeof setTimeout>;
    const schedule=()=>{if(live)timer=setTimeout(async()=>{await load().catch(()=>{});schedule()},pollingFast.current?1000:5000)};
    schedule();
    return () => {live=false;clearTimeout(timer)};
  }, [library]);
  if (startupError) return <div className="splash"><div role="alert"><h1>Não foi possível abrir a biblioteca</h1><p>{startupError}</p><p>Confira se as unidades estão conectadas e tente novamente.</p><button onClick={()=>setStartupRetry(value=>value+1)}>Tentar novamente</button></div></div>;
  if (library === undefined || startup === undefined)
    return (
      <div className="splash">
        <LoaderCircle className="spin" />
        Preparando sua biblioteca…
      </div>
    );
  if (!library || startup.state === "needs_repair")
    return <Onboarding onSources={onSources} initial={library || undefined} issues={startup.issues} done={(next) => { setLibrary(next); setStartup({state:"ready",issues:[]}); }} />;
  const openJob = (id: string) => {
      const job=jobs.find(item=>item.jobId===id);
      if(job && ((job.operation&&job.operation!=="import")||job.sourcePath.startsWith("lumina://"))) {setView("activity");return;}
      setJobId(id);
      setImportOpen(true);
    },
    active = jobs.filter((j) => jobBucket(j.state)!=="history").length;
  return (
    <div className="app-shell">
      <aside>
        <div className="brand">
          <div className="brand-mark">L</div>
          <div>
            <strong>Lumina</strong>
            <small>{library.name}</small>
          </div>
        </div>
        <button
          className="primary import-button"
          onClick={() => {
            setJobId(undefined);
            setImportOpen(true);
          }}
        >
          <Plus /> Nova importação
        </button>
        <button disabled={active > 0} onClick={onSources} title={active > 0 ? "Conclua ou cancele os trabalhos pendentes antes de abrir o novo catálogo." : "Analisar fontes antes de centralizar"}>Organizar pelas fontes</button>
        <nav>
          {nav.map((n) => (
            <button
              key={n.id}
              aria-label={n.label}
              className={view === n.id ? "active" : ""}
              onClick={() => setView(n.id)}
            >
              <n.icon />
              <span>{n.label}</span>
              {n.id === "activity" && active > 0 && (
                <b className="nav-count" aria-hidden="true">{active}</b>
              )}
            </button>
          ))}
        </nav>
        <div className="aside-footer">
          <Database />
          <div>
            <small>Acervo mestre</small>
            <span>{library.masterPath}</span>
          </div>
        </div>
      </aside>
      <main>
        <header className="topbar">
          <h1>{nav.find((n) => n.id === view)?.label}</h1>
          <div className="top-actions">
            <div className="theme-switcher" role="group" aria-label="Tema da interface">
              <button className={theme === "light" ? "active" : ""} aria-pressed={theme === "light"} onClick={() => setTheme("light")} aria-label="Usar tema claro" title="Tema claro"><Sun /></button>
              <button className={theme === "system" ? "active" : ""} aria-pressed={theme === "system"} onClick={() => setTheme("system")} aria-label="Seguir tema do Windows" title="Seguir Windows"><Monitor /></button>
              <button className={theme === "dark" ? "active" : ""} aria-pressed={theme === "dark"} onClick={() => setTheme("dark")} aria-label="Usar tema escuro" title="Tema escuro"><Moon /></button>
            </div>
            <LibraryHealthIndicator revision={jobs.map(job=>`${job.jobId}:${job.state}`).join("|")} open={()=>setView("protection")}/>
          </div>
        </header>
        <JobBar jobs={jobs} open={openJob} />
        <section className="content">
          <Content
            view={view}
            navigate={setView}
            onImport={() => {
              setJobId(undefined);
              setImportOpen(true);
            }}
            jobs={jobs}
            openJob={openJob}
            refreshJobs={()=>jobsLoader.current()}
            libraryChanged={setLibrary}
          />
        </section>
      </main>
      {importOpen && (
        <ImportWizard
          initialJobId={jobId}
          close={() => setImportOpen(false)}
          navigate={(v) => {
            setImportOpen(false);
            setView(v);
          }}
        />
      )}
      <Recovery />
      {toast && (
        <button className="app-toast" onClick={() => setToast("")}>
          {toast}
          <X />
        </button>
      )}
    </div>
  );
}
function Onboarding({ done, initial, issues=[], onSources }: { done: (x: LibraryConfig) => void; initial?:LibraryConfig; issues?:string[]; onSources: () => void }) {
  const [form, setForm] = useState({
      name: initial?.name || "Minha biblioteca",
      master: initial?.masterPath || "",
      backup: initial?.backupPath || "",
    }),
    [busy, setBusy] = useState(false),
    [error, setError] = useState("");
  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    setBusy(true);
    try {
      done(await api.createLibrary(form.name, form.master, form.backup));
    } catch (e) {
      setError(String(e));
      setBusy(false);
    }
  };
  const choose = async (field:"master"|"backup") => {
    const selected = await api.chooseFolder();
    if (selected) setForm(current => ({...current,[field]:selected}));
  };
  return (
    <div className="onboarding">
      <div className="onboarding-copy">
        <div className="brand big">
          <div className="brand-mark">L</div>
          <strong>Lumina</strong>
        </div>
        <p className="eyebrow">SEU ACERVO, FINALMENTE SOB CONTROLE</p>
        <h1>Encontre, organize e proteja cada memória.</h1>
        <p>Consolide fotos e vídeos sem alterar as fontes.</p>
        <button className="primary" onClick={onSources}><HardDrive /> Começar pelas fontes</button>
        <p>Analise pastas e encontre cópias idênticas sem configurar acervo ou réplica.</p>
        <div className="trust-list">
          <span>
            <CheckCircle2 />
            Originais imutáveis
          </span>
          <span>
            <CheckCircle2 />
            Duplicação por conteúdo
          </span>
        </div>
      </div>
      <form className="setup-card" onSubmit={submit}>
        <p className="step">{initial ? "REPARO DA CONFIGURAÇÃO" : "CONFIGURAÇÃO INICIAL"}</p>
        <h2>{initial ? "Reconecte sua biblioteca" : "Crie sua biblioteca"}</h2>
        {issues.length > 0 && <div className="setup-issues" role="alert"><strong>Os caminhos salvos precisam de atenção</strong>{issues.map(issue=><p key={issue}>{issue}</p>)}</div>}
        <label>
          Nome
          <input
            value={form.name}
            onChange={(e) => setForm({ ...form, name: e.target.value })}
          />
        </label>
        <label>
          Pasta-mestre
          <span className="setup-folder"><input aria-label="Pasta-mestre" placeholder="Selecione a pasta do acervo" value={form.master} onChange={(e) => setForm({ ...form, master: e.target.value })}/><button type="button" onClick={()=>void choose("master")}><FolderOpen/>Selecionar</button></span>
        </label>
        <label>
          Pasta de backup
          <span className="setup-folder"><input aria-label="Pasta de backup" placeholder="Selecione a pasta da réplica" value={form.backup} onChange={(e) => setForm({ ...form, backup: e.target.value })}/><button type="button" onClick={()=>void choose("backup")}><FolderOpen/>Selecionar</button></span>
        </label>
        {error && <p className="error">{error}</p>}
        <button className="primary" disabled={busy || !form.master.trim() || !form.backup.trim()}>
          <Archive /> {initial ? "Validar e continuar" : "Criar biblioteca"}
        </button>
      </form>
    </div>
  );
}
const stageText = (stage:string,state?:string) => state==="queued"?"Aguardando para começar":state==="paused"?"Trabalho pausado":state==="ready"?"Análise pronta para revisar":jobStageLabels[stage]||"Processando suas mídias";
const stateText = (state:string) => jobStateLabel[state] || "Estado não reconhecido";
const elapsedText = (start: string, end: string) => {
  const minutes = Math.floor(
    Math.max(0, new Date(end).getTime() - new Date(start).getTime()) / 60000,
  );
  return minutes < 1
    ? "menos de 1 min"
    : minutes < 60
      ? `${minutes} min`
      : `${Math.floor(minutes / 60)}h ${minutes % 60}min`;
};
function JobBar({
  jobs,
  open,
}: {
  jobs: JobOverview[];
  open: (x: string) => void;
}) {
  const j =
    jobs.find((x) =>
      ["queued", "analyzing", "consolidating", "paused"].includes(x.state),
    ) || jobs.find((x) => x.state === "ready");
  if (!j) return null;
  return (
    <button
      className={`global-job ${j.state === "ready" ? "ready" : ""}`}
      onClick={() => open(j.jobId)}
    >
      <div>
        <strong>{stageText(j.stage, j.state)}</strong>
        <span>
          {j.processedItems.toLocaleString("pt-BR")} de{" "}
          {j.totalItems.toLocaleString("pt-BR")} arquivos · {j.sourceName}
        </span>
      </div>
      <div className="mini-progress">
        <i style={{ width: `${j.overallPercent}%` }} />
      </div>
      <b>
        {j.state === "ready" ? "Revisar" : `${Math.round(j.overallPercent)}%`}
      </b>
    </button>
  );
}
function Content({
  view,
  navigate,
  onImport,
  jobs,
  openJob,
  refreshJobs,
  libraryChanged,
}: {
  view: View;
  navigate: (view: View) => void;
  onImport: () => void;
  jobs: JobOverview[];
  openJob: (x: string) => void;
  refreshJobs:()=>Promise<void>;
  libraryChanged:(library:LibraryConfig)=>void;
}) {
  if (view === "library") return <Gallery />;
  if (view === "discover") return <Discovery navigate={navigate} />;
  if (view === "review") return <ReviewCenter navigate={navigate} />;
  if (view === "sources") return <Sources onImport={onImport} />;
  if (view === "duplicates") return <Duplicates />;
  if (view === "albums") return <Albums navigate={navigate} />;
  if (view === "activity")
    return <ActivityCenter jobs={jobs} openJob={openJob} refreshJobs={refreshJobs} />;
  if (view === "protection") return <Protection changed={libraryChanged} />;
  return <Dashboard onImport={onImport} navigate={navigate} />;
}
function ReviewCenter({ navigate }: { navigate: (view: View) => void }) {
  const [showFailures,setShowFailures]=useState(false);
  const [summary, setSummary] = useState<ReviewSummary>();
  const [notice,setNotice]=useState("");
  useEffect(() => { api.reviewSummary().then(setSummary); }, []);
  const open = (filters: Parameters<typeof openGalleryWithFilters>[0]) => {
    openGalleryWithFilters(filters);
    navigate("library");
  };
  const cards = [
    {label:"Revisar depois",value:summary?.reviewLater??0,detail:"Itens separados por você",action:()=>open({reviewLater:true})},
    {label:"Datas suspeitas",value:summary?.suspiciousDates??0,detail:"Datas obtidas do arquivo ou fora do intervalo esperado",action:()=>open({dateSuspicious:true})},
    {label:"Previews pendentes",value:summary?.missingPreviews??0,detail:"Miniaturas ausentes ou com falha",action:()=>navigate("protection")},
    {label:"Metadados incompletos",value:summary?.incompleteMetadata??0,detail:"Informações técnicas ainda não enriquecidas",action:()=>navigate("activity")},
    {label:"Falhas técnicas",value:summary?.technicalFailures??0,detail:"Veja os arquivos, motivos e orientações",action:()=>setShowFailures(true)},
    {label:"Proteção pendente",value:summary?.pendingProtection??0,detail:"Mídias sem réplica verificada",action:()=>navigate("protection")},
    {label:"Duplicatas sem decisão",value:summary?.undecidedDuplicates??0,detail:"Grupos exatos aguardando revisão",action:()=>navigate("duplicates")},
  ];
  return <>
    <div className="section-heading"><div><h2>Central de revisão</h2><p>Tudo que merece uma decisão humana, reunido por prioridade.</p></div><div className="activity-actions"><button onClick={async()=>{const result=await api.rebuildCache();setNotice(`${result.generated} previews reparados · ${result.failed} falhas`);setSummary(await api.reviewSummary())}}>Reparar previews</button><button onClick={async()=>{await api.startFormatEnrichment();setNotice("Complementação de metadados iniciada em segundo plano. Acompanhe em Atividade.")}}>Completar metadados</button><button onClick={async()=>{const result=await api.undoLastEdit();setNotice(result.affected?"Última alteração desfeita.":"Nenhuma alteração para desfazer.");setSummary(await api.reviewSummary())}}>Desfazer última alteração</button><button onClick={()=>api.reviewSummary().then(setSummary)}><RefreshCw/>Atualizar</button></div></div>
    {notice&&<div className="notice" role="status">{notice}</div>}
    <div className="review-grid">{cards.map(card=><button key={card.label} onClick={card.action}><span>{card.label}</span><strong>{card.value.toLocaleString("pt-BR")}</strong><small>{card.detail}</small><ChevronRight/></button>)}</div>
    {showFailures&&<TechnicalFailures close={()=>setShowFailures(false)}/>}
  </>;
}
const typeLabel = (x: string) =>
  (({ raw: "RAW", video: "Vídeos", photo: "Fotos" }) as Record<string, string>)[
    x
  ] || x;
const duration = (ms: number) =>
  ms < 60000
    ? `${Math.round(ms / 1000)}s`
    : `${Math.floor(ms / 60000)}min ${Math.round((ms % 60000) / 1000)}s`;
const normalizeEquipment = (value: string) => {
  const clean = value.trim().replace(/[_-]+/g, " ").replace(/\s+/g, " ");
  const aliases: [RegExp, string][] = [
    [/^dji\s*(fc\d+|mavic.*|mini.*|air.*|phantom.*)$/i, "DJI $1"],
    [/^iphone\s*/i, "Apple iPhone "],
    [/^sm\s+/i, "Samsung SM-"],
    [/^gopro\s*/i, "GoPro "],
  ];
  return aliases
    .reduce((name, [pattern, replacement]) => pattern.test(name) ? name.replace(pattern, replacement) : name, clean)
    .replace(/\b(dji|gopro)\b/gi, word => word.toUpperCase());
};
const monthRange = (key: string) => {
  const [year, month] = key.split("-").map(Number);
  return {
    dateFrom: `${key}-01`,
    dateTo: new Date(Date.UTC(year, month, 1)).toISOString().slice(0, 10),
  };
};
function Dashboard({ onImport,navigate }: { onImport: () => void;navigate:(view:View)=>void }) {
  const [s, setS] = useState<DashboardStats>(),[updating,setUpdating]=useState(false),[refreshError,setRefreshError]=useState(""),[inventoryMessage,setInventoryMessage]=useState("");
  const [insightYear,setInsightYear]=useState(""),[insightMonth,setInsightMonth]=useState(""),[insightReport,setInsightReport]=useState<InsightReport>(),[insightBusy,setInsightBusy]=useState(false),[insightError,setInsightError]=useState("");
  const [compareYear,setCompareYear]=useState(""),[compareMode,setCompareMode]=useState<"sample"|"full">("sample"),[insightComparison,setInsightComparison]=useState<{first:InsightReport;second:InsightReport}>();
  const insightCancelRequested=useRef(false);
  const runInsights=async(mode:"sample"|"full")=>{
    insightCancelRequested.current=false;setInsightBusy(true);setInsightError("");setInsightComparison(undefined);
    try{const report=await api.generateInsights({mode,year:insightYear?Number(insightYear):undefined,month:insightMonth?Number(insightMonth):undefined});setInsightReport(report)}
    catch(error){if(!String(error).includes("INSIGHT_CANCELED"))setInsightError(String(error))}
    finally{setInsightBusy(false)}
  };
  const compareInsights=async()=>{
    if(!insightYear||!compareYear||insightYear===compareYear)return;
    insightCancelRequested.current=false;setInsightBusy(true);setInsightError("");setInsightComparison(undefined);
    try{
      const common={mode:compareMode,month:insightMonth?Number(insightMonth):undefined};
      const first=await api.generateInsights({...common,year:Number(insightYear)});
      if(insightCancelRequested.current)throw new Error("INSIGHT_CANCELED");
      const second=await api.generateInsights({...common,year:Number(compareYear)});
      setInsightComparison({first,second});
    }catch(error){if(!String(error).includes("INSIGHT_CANCELED"))setInsightError(String(error))}
    finally{setInsightBusy(false)}
  };
  const refresh=()=>{setUpdating(true);setRefreshError("");api.refreshDashboard().then(setS).catch(error=>setRefreshError(String(error))).finally(()=>setUpdating(false))};
  const openLibrary=(filters:Parameters<typeof openGalleryWithFilters>[0])=>{openGalleryWithFilters(filters);navigate("library")};
  useEffect(() => {
    let live=true;
    api.dashboard().then(snapshot=>{if(live)setS(snapshot)}).catch(error=>live&&setRefreshError(String(error)));
    return()=>{live=false};
  }, []);
  if (!s) return refreshError ? <section className="notice error" role="alert"><h2>Não foi possível carregar a visão geral</h2><p>{refreshError}</p><button disabled={updating} onClick={refresh}>{updating?"Tentando novamente…":"Tentar novamente"}</button></section> : <div role="status"><LoaderCircle className="spin"/> Carregando visão geral…</div>;
  const coverage = (s.protected / Math.max(1, s.totalAssets)) * 100,
    storage=s.storage,
    recentMonths=[...s.months.slice(0,12)].reverse(),maxMonth=Math.max(1,...recentMonths.map(value=>value.bytes)),
    latestMonth=recentMonths.at(-1),previousMonth=recentMonths.at(-2),monthDelta=latestMonth&&previousMonth?((latestMonth.bytes-previousMonth.bytes)/Math.max(1,previousMonth.bytes))*100:undefined;
  const composition=[
    {key:"photo",label:"Fotos",items:s.photos,bytes:s.types.filter(x=>x.key!=="video").reduce((total,x)=>total+x.bytes,0)},
    {key:"video",label:"Vídeos",items:s.videos,bytes:s.types.find(x=>x.key==="video")?.bytes||0},
  ],compositionTotal=Math.max(1,composition.reduce((total,item)=>total+item.items,0)),photoPercent=composition[0].items/compositionTotal*100;
  const equipment=Object.values(s.cameras.reduce<Record<string,{key:string;items:number;bytes:number;original:string}>>((all,item)=>{const key=normalizeEquipment(item.key);const current=all[key]||{key,items:0,bytes:0,original:item.key};current.items+=item.items;current.bytes+=item.bytes;all[key]=current;return all},{})).sort((a,b)=>b.bytes-a.bytes);
  const benchmarks=s.recentBenchmarks?.length?s.recentBenchmarks:(s.latestBenchmark?[s.latestBenchmark]:[]),maxBenchmark=Math.max(1,...benchmarks.map(item=>item.analysisMs+item.hashingMs+item.copyMs+item.thumbnailsMs));
  return (
    <>
      <div className="hero dashboard-hero">
        <div>
          <p className="eyebrow">VISÃO GERAL</p>
          <h2>
            {s.totalAssets.toLocaleString("pt-BR")} memórias ·{" "}
            {formatBytes(s.bytes)}
          </h2>
          <p>
            {s.oldest && s.newest
              ? `${formatDate(s.oldest)} até ${formatDate(s.newest)}`
              : "Sua biblioteca está pronta para crescer."}
          </p>
          <small className="dashboard-freshness">{updating?"Atualizando análises em segundo plano…":s.stale?"Exibindo snapshot salvo":"Atualizado agora"} · {new Date(s.snapshotGeneratedAt).toLocaleString("pt-BR")}</small>
          {refreshError&&<small className="dashboard-refresh-error">Uma seção não pôde ser atualizada. O snapshot continua disponível.</small>}
        </div>
        <div className="dashboard-actions">
          <button onClick={refresh} disabled={updating}><RefreshCw className={updating?"spin":""}/> Atualizar visão</button>
          <button className="primary" onClick={onImport}><Plus /> Importar mídia</button>
        </div>
      </div>
      {storage&&<section className="storage-intelligence">
        <div className="storage-heading"><div><p className="eyebrow">CAPACIDADE E PROTEÇÃO</p><h3>Onde suas memórias estão e quanto ainda cabe</h3></div><button onClick={()=>navigate("protection")}>Gerenciar proteção <ChevronRight/></button></div>
        <div className="memory-overview">
          <span className="memory-total"><small>Memórias preservadas</small><b>{s.totalAssets.toLocaleString("pt-BR")}</b><em>{s.photos.toLocaleString("pt-BR")} fotos · {s.videos.toLocaleString("pt-BR")} vídeos</em></span>
          <span><small>Primeira e última foto</small><b>{s.oldestPhoto?formatDate(s.oldestPhoto):"—"}</b><em>{s.newestPhoto?`até ${formatDate(s.newestPhoto)}`:"Sem fotos datadas"}</em></span>
          <span><small>Primeiro e último vídeo</small><b>{s.oldestVideo?formatDate(s.oldestVideo):"—"}</b><em>{s.newestVideo?`até ${formatDate(s.newestVideo)}`:"Sem vídeos datados"}</em></span>
          <span><small>Proteção verificada</small><b>{Math.round(coverage)}%</b><em>{s.pending.toLocaleString("pt-BR")} pendentes · {s.errors} erros</em></span>
        </div>
        <div className="storage-volumes">
          <StorageVolume title="Acervo principal" used={storage.masterUsedBytes} total={storage.masterTotalBytes} managed={storage.libraryBytes} detail={`${storage.estimatedAdditionalItems.toLocaleString("pt-BR")} mídias adicionais pela média atual`}/>
          <StorageVolume title="Réplica local" used={storage.backupUsedBytes} total={storage.backupTotalBytes} managed={Math.max(0,s.bytes-storage.pendingBackupBytes)} detail={storage.backupAvailable?`${formatBytes(Math.max(0,storage.projectedBackupFreeBytes))} livres após réplica e reserva`:"Destino indisponível"}/>
        </div>
        <div className="storage-facts"><span><small>Administrado pelo Lumina</small><b>{formatBytes(storage.libraryBytes)}</b></span><span><small>Pendente de proteção</small><b>{formatBytes(storage.pendingBackupBytes)}</b></span><span><small>Cache e temporários</small><b>{formatBytes(storage.cacheBytes+storage.temporaryBytes)}</b></span><span><small>Tamanho médio de arquivo</small><b>{formatBytes(storage.averageAssetBytes)}</b></span></div>
      </section>}
      <div className="dashboard-layout">
        <article className="panel composition">
          <p className="eyebrow">COMPOSIÇÃO</p>
          <h3>Fotos e vídeos</h3>
          <div className="composition-chart" style={{background:`conic-gradient(var(--green) 0 ${photoPercent}%,#d8a735 ${photoPercent}% 100%)`}}><span><b>{compositionTotal.toLocaleString("pt-BR")}</b><small>arquivos</small></span></div>
          <div className="composition-legend">{composition.map((x,index)=><button key={x.key} onClick={()=>openLibrary({mediaType:x.key})}><i className={index?"video":"photo"}/><span><b>{x.label}</b><small>{x.items.toLocaleString("pt-BR")} · {formatBytes(x.bytes)}</small></span><strong>{Math.round(x.items/compositionTotal*100)}%</strong></button>)}</div>
        </article>
        <article className="panel growth-panel">
          <p className="eyebrow">RITMO DO ACERVO</p>
          <h3>Volume capturado nos últimos 12 meses ativos</h3>
          <div className="growth-summary"><strong>{latestMonth?formatBytes(latestMonth.bytes):"—"}</strong><span>{latestMonth?.key||"Sem período"}{monthDelta!==undefined&&` · ${monthDelta>=0?"+":""}${Math.round(monthDelta)}% ante o mês ativo anterior`}</span></div>
          <div className="growth-bars">{recentMonths.map(value=><button key={value.key} title={`${value.key}: ${value.items.toLocaleString("pt-BR")} itens · ${formatBytes(value.bytes)}`} onClick={()=>openLibrary(monthRange(value.key))}><i style={{height:`${Math.max(5,value.bytes/maxMonth*100)}%`}}/><small>{value.key.slice(5)}</small></button>)}</div>
        </article>
        <article className="panel timeline-panel">
          <p className="eyebrow">LINHA DO TEMPO</p>
          <h3>Volume por ano</h3>
          <div className="year-bars">
            {s.years.slice(0, 8).map((x) => (
              <div key={x.key} role="button" tabIndex={0} onClick={()=>openLibrary({year:Number(x.key)})} onKeyDown={event=>event.key==="Enter"&&openLibrary({year:Number(x.key)})}>
                <b>{x.key}</b>
                <i>
                  <em
                    style={{
                      width: `${(x.bytes / Math.max(1, ...s.years.map((y) => y.bytes))) * 100}%`,
                    }}
                  />
                </i>
                <span>
                  {x.items.toLocaleString("pt-BR")} · {formatBytes(x.bytes)}
                </span>
              </div>
            ))}
          </div>
        </article>
        <article className="panel ranking-panel">
          <p className="eyebrow">INVENTÁRIO TÉCNICO</p>
          <h3>Inventário técnico</h3>
          <h4>Formatos de arquivo</h4>
          {s.formats.slice(0,6).map(x=><button key={x.key} onClick={()=>openLibrary({extension:x.key})}><span><b>{x.label}</b><small>{x.family} · suporte {x.support}</small></span><strong>{x.items.toLocaleString("pt-BR")} · {formatBytes(x.bytes)}</strong></button>)}
          <h4>Equipamentos normalizados</h4>
          {equipment.slice(0,5).map(x=><button className="dashboard-rank" key={x.key} onClick={()=>openLibrary({camera:x.original})}><span>{x.key}</span><b>{x.items.toLocaleString("pt-BR")}</b><small>{formatBytes(x.bytes)}</small></button>)}
          {!!s.codecs?.length&&<><h4>Codecs de vídeo</h4>{s.codecs.slice(0,4).map(x=><div className="dashboard-rank" key={x.key}><span>{x.key}</span><b>{x.items.toLocaleString("pt-BR")}</b><small>{formatBytes(x.bytes)}</small></div>)}</>}
          <button onClick={()=>api.startFormatEnrichment().then(id=>setInventoryMessage(`Inventário iniciado · ${id.slice(0,8)}`)).catch(error=>setInventoryMessage(String(error)))}>Atualizar inventário técnico</button>
          {inventoryMessage&&<small className="inventory-message">{inventoryMessage}</small>}
        </article>
        <article className="panel duplicate-overview">
          <p className="eyebrow">CONTEÚDO EM VÁRIAS ORIGENS</p>
          <h3>{s.duplicateGroups.toLocaleString("pt-BR")} grupos conhecidos</h3>
          <div><span><small>Ocorrências adicionais</small><b>{formatBytes(s.duplicateBytes)}</b></span><span><small>Com proteção suficiente para futura revisão</small><b>{formatBytes(s.reclaimableBytes)}</b></span></div>
          <p>Estimativa informativa baseada em conteúdo idêntico. Nenhum arquivo será removido automaticamente.</p>
          <button onClick={()=>navigate("duplicates")}>Analisar ocorrências <ChevronRight/></button>
        </article>
        <article className="panel insight-panel insight-workbench">
          <div className="insight-heading"><div><p className="eyebrow">INSIGHTS SOB SEU CONTROLE</p><h3>Analise uma amostra ou aprofunde um período</h3></div>{insightReport&&<span className={`insight-mode ${insightReport.mode}`}>{insightReport.mode==="sample"?"Amostral":"Completa"}</span>}</div>
          <div className="insight-controls">
            <label>Ano<select aria-label="Ano dos insights" value={insightYear} disabled={insightBusy} onChange={event=>{const value=event.target.value;setInsightYear(value);setInsightMonth("");if(compareYear===value)setCompareYear("");setInsightReport(undefined);setInsightComparison(undefined)}}><option value="">Todo o acervo</option>{s.years.map(year=><option key={year.key}>{year.key}</option>)}</select></label>
            <label>Mês<select aria-label="Mês dos insights" disabled={!insightYear||insightBusy} value={insightMonth} onChange={event=>{setInsightMonth(event.target.value);setInsightReport(undefined);setInsightComparison(undefined)}}><option value="">Ano completo</option>{Array.from({length:12},(_,index)=><option key={index+1} value={index+1}>{new Date(2020,index,1).toLocaleString("pt-BR",{month:"long"})}</option>)}</select></label>
            <button disabled={insightBusy} onClick={()=>runInsights("sample")}><Sparkles/> Gerar amostra</button>
            <button className="primary" disabled={insightBusy} onClick={()=>runInsights("full")}>{insightBusy?<LoaderCircle className="spin"/>:<Database/>} Análise completa</button>
            {insightBusy&&<button onClick={()=>{insightCancelRequested.current=true;void api.cancelInsights()}}>Cancelar</button>}
          </div>
          {insightReport&&<div className="insight-coverage"><span>{insightReport.scopeKey==="all"?"Todo o acervo":insightReport.scopeKey}</span><span>{insightReport.sampledItems.toLocaleString("pt-BR")} de {insightReport.totalItems.toLocaleString("pt-BR")} itens</span><span>{insightReport.coveragePercent.toFixed(1)}% de cobertura</span><span>{insightReport.cached?"Resultado em cache":`${insightReport.durationMs} ms`}</span></div>}
          {insightError&&<p className="dashboard-refresh-error">{insightError}</p>}
          <div className="insight-results">{insightReport?.cards.map(card=><button className={`dashboard-insight confidence-${card.confidence}`} aria-label={`${card.title}: ${card.detail}. Abrir resultado`} key={card.kind} onClick={()=>card.action==="library"?openLibrary(insightYear?insightMonth?monthRange(`${insightYear}-${insightMonth.padStart(2,"0")}`):{year:Number(insightYear)}:{}):navigate(card.action)}><span><b>{card.title}</b><small>{card.detail}</small><em>confiança {card.confidence}</em></span><strong>{card.value.toLocaleString("pt-BR")}</strong><i>Explorar <ChevronRight/></i></button>)}</div>
          <div className="insight-compare-controls">
            <label>Comparar {insightMonth?"o mesmo mês":"com outro ano"}<select aria-label="Ano para comparar" value={compareYear} onChange={event=>{setCompareYear(event.target.value);setInsightComparison(undefined)}} disabled={!insightYear||insightBusy}><option value="">Escolha outro ano</option>{s.years.filter(year=>year.key!==insightYear).map(year=><option key={year.key} value={year.key}>{year.key}</option>)}</select></label>
            <label>Precisão<select aria-label="Precisão da comparação" value={compareMode} onChange={event=>setCompareMode(event.target.value as "sample"|"full")} disabled={insightBusy}><option value="sample">Amostral</option><option value="full">Completa</option></select></label>
            <button disabled={insightBusy||!insightYear||!compareYear} onClick={()=>void compareInsights()}>{insightBusy?<LoaderCircle className="spin"/>:<RefreshCw/>} Comparar períodos</button>
            {!insightYear&&<small>Escolha um ano acima para habilitar a comparação.</small>}
          </div>
          {insightComparison&&<InsightComparison first={insightComparison.first} second={insightComparison.second}/>}
        </article>
        {!!benchmarks.length && (
          <article className="panel benchmark-panel">
            <p className="eyebrow">DESEMPENHO MEDIDO</p>
            <h3>Comparativo dos últimos processamentos</h3>
            <div className="benchmark-chart">{benchmarks.map((job,index)=>{const stages=[job.analysisMs,job.hashingMs,job.copyMs,job.thumbnailsMs],total=stages.reduce((sum,value)=>sum+value,0);return <div className="benchmark-row" key={job.jobId}><span><b>{index===0?"Mais recente":`Anterior ${index}`}</b><small>{job.items.toLocaleString("pt-BR")} itens · {formatBytes(job.bytes)}</small></span><div className="benchmark-stack" style={{width:`${Math.max(8,total/maxBenchmark*100)}%`}}>{stages.map((value,stage)=><i key={stage} className={`stage-${stage}`} style={{width:`${total?value/total*100:0}%`}}/>)}</div><strong>{duration(total)}</strong></div>})}</div>
            <div className="benchmark-legend"><span><i className="stage-0"/>Análise</span><span><i className="stage-1"/>Leitura</span><span><i className="stage-2"/>Cópia</span><span><i className="stage-3"/>Previews</span></div>
          </article>
        )}
        <details className="panel dashboard-diagnostics">
          <summary>Diagnóstico da visão geral</summary>
          {s.timings.map(value=><span key={value.section}>{value.section}<b>{value.milliseconds} ms</b></span>)}
        </details>
      </div>
    </>
  );
}
function InsightComparison({first,second}:{first:InsightReport;second:InsightReport}){
  const period=(key:string)=>{
    const match=key.match(/^(\d{4})(?:-(\d{2}))?$/);
    if(!match)return key==="all"?"Todo o acervo":key;
    if(!match[2])return match[1];
    return `${new Date(2020,Number(match[2])-1,1).toLocaleString("pt-BR",{month:"long"})} de ${match[1]}`;
  };
  const cards=(report:InsightReport)=>new Map(report.cards.map(card=>[card.kind,card]));
  const left=cards(first),right=cards(second);
  const measures=[
    {kind:"composition",title:"Itens no período"},
    {kind:"protection",title:"Sem réplica verificada"},
    {kind:"review",title:"Marcados para revisão"},
    {kind:"location",title:"Com GPS"},
  ];
  const signed=(value:number,digits=0)=>`${value>0?"+":""}${value.toLocaleString("pt-BR",{minimumFractionDigits:digits,maximumFractionDigits:digits})}`;
  return <section className="insight-comparison" aria-label="Comparação de períodos" aria-live="polite">
    <header><div><p className="eyebrow">COMPARAÇÃO</p><h4>{period(first.scopeKey)} × {period(second.scopeKey)}</h4></div><span>{first.mode==="sample"?"Amostral":"Completa"} · cobertura {first.coveragePercent.toFixed(1)}% / {second.coveragePercent.toFixed(1)}%</span></header>
    <p>Diferenças neutras (B − A); em modo amostral, proteção, revisão e GPS são proporções estimadas da amostra.</p>
    <div className="insight-comparison-grid">
      {measures.map(measure=>{
        const a=left.get(measure.kind),b=right.get(measure.kind);
        if(!a||!b)return null;
        const totalA=Math.max(1,first.sampledItems),totalB=Math.max(1,second.sampledItems);
        if(measure.kind==="composition"){
          const delta=second.totalItems-first.totalItems;
          return <article key={measure.kind}><b>{measure.title}</b><div><span>{period(first.scopeKey)}<strong>{first.totalItems.toLocaleString("pt-BR")}</strong><small>{a.detail}</small></span><span>{period(second.scopeKey)}<strong>{second.totalItems.toLocaleString("pt-BR")}</strong><small>{b.detail}</small></span></div><em>Diferença B − A: {signed(delta)} itens</em></article>;
        }
        const ratioA=a.value/totalA*100,ratioB=b.value/totalB*100;
        return <article key={measure.kind}><b>{measure.title}</b><div><span>{period(first.scopeKey)}<strong>{a.value.toLocaleString("pt-BR")} · {ratioA.toFixed(1)}%</strong><small>de {first.sampledItems.toLocaleString("pt-BR")} analisados</small></span><span>{period(second.scopeKey)}<strong>{b.value.toLocaleString("pt-BR")} · {ratioB.toFixed(1)}%</strong><small>de {second.sampledItems.toLocaleString("pt-BR")} analisados</small></span></div><em>Diferença B − A: {signed(ratioB-ratioA,1)} p.p.</em></article>;
      })}
      {(left.get("equipment")||right.get("equipment"))&&<article className="insight-equipment-compare"><b>Equipamento mais frequente</b><div><span>{period(first.scopeKey)}<strong>{left.get("equipment")?.detail||"Sem dado"}</strong></span><span>{period(second.scopeKey)}<strong>{right.get("equipment")?.detail||"Sem dado"}</strong></span></div><small>Contagem por equipamento depende da cobertura da análise.</small></article>}
    </div>
  </section>;
}
function StorageVolume({title,used,total,managed,detail}:{title:string;used:number;total:number;managed:number;detail:string}){const percent=total?Math.min(100,used/total*100):0,managedPercent=total?Math.min(100,managed/total*100):0;return <article><header><span>{title}</span><strong>{formatBytes(Math.max(0,total-used))} livres</strong></header><div className="volume-bar"><i style={{width:`${percent}%`}}/><em style={{width:`${managedPercent}%`}}/></div><div><b>{formatBytes(used)} usados de {formatBytes(total)}</b><small>{detail}</small></div></article>}
function Sources({ onImport }: { onImport: () => void }) {
  const [items, setItems] = useState<Source[]>([]);
  const [syncing, setSyncing] = useState<Record<string, JobProgress>>({});
  const [notice, setNotice] = useState("");
  const [syncingAll,setSyncingAll]=useState(false);
  useEffect(() => {
    api.sources().then(setItems);
  }, []);
  async function synchronize(source: Source) {
    setNotice("");
    try {
      const jobId = await api.startSourceSync(source.id);
      while (true) {
        const progress = await api.jobProgress(jobId);
        setSyncing((current) => ({ ...current, [source.id]: progress }));
        if (["completed", "failed", "canceled"].includes(progress.state)) {
          if (progress.state === "completed") {
            setNotice(`${source.name} atualizada: ${progress.imported} novas · ${progress.duplicates} duplicatas · ${progress.excluded} ausentes.`);
            setItems(await api.sources());
          } else {
            setNotice(`A sincronização de ${source.name} terminou como ${progress.state}.`);
          }
          break;
        }
        await new Promise((resolve) => setTimeout(resolve, 500));
      }
    } catch (cause) {
      setNotice(cause instanceof Error ? cause.message : String(cause));
    }
  }
  return (
    <>
      <div className="section-heading">
        <div>
          <h2>De onde vêm suas mídias</h2>
          <p>Fontes continuam inventariadas quando offline.</p>
        </div>
        <div className="activity-actions"><button disabled={syncingAll||!items.some(source=>source.available)} onClick={async()=>{setSyncingAll(true);for(const source of items.filter(item=>item.available)){await synchronize(source)}setSyncingAll(false);setNotice("Todas as fontes conectadas foram atualizadas.")}}><RefreshCw className={syncingAll?"spin":""}/>{syncingAll?"Atualizando fontes":"Atualizar conectadas"}</button><button className="primary" onClick={onImport}><Plus />Adicionar fonte</button></div>
      </div>
      {notice && <div className="notice" role="status">{notice}</div>}
      <div className="source-list">
        {items.map((s) => {
          const progress = syncing[s.id];
          const active = progress && !["completed", "failed", "canceled"].includes(progress.state);
          return (
          <article key={s.id}>
            <HardDrive />
            <div className="source-main">
              <h3>{s.name}</h3>
              <p>
                {s.volumeLabel} · {s.path}
              </p>
            </div>
            <div>
              <small>Última análise</small>
              <strong>{formatDate(s.lastScan)}</strong>
            </div>
            <div>
              <small>Mídias encontradas</small>
              <strong>{s.assetCount}</strong>
            </div>
            <span className="badge">
              {s.available ? "Conectada" : "Offline"}
            </span>
            <button disabled={!s.available || active} onClick={() => synchronize(s)}>
              <RefreshCw className={active ? "spin" : ""} />
              {active ? `${Math.round(progress.overallPercent)}%` : "Atualizar"}
            </button>
          </article>
          );
        })}
      </div>
    </>
  );
}
function Duplicates() {
  const [items, setItems] = useState<DuplicateGroup[]>([]);
  const [status, setStatus] = useState<DuplicateStatus>();
  const [notice, setNotice] = useState("");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [plan, setPlan] = useState<CleanupPlan>();
  const [expanded,setExpanded]=useState<Set<string>>(new Set());
  const [selected,setSelected]=useState<Set<string>>(new Set());
  const [loadingDetails,setLoadingDetails]=useState<Set<string>>(new Set());
  const [filter,setFilter]=useState("all");
  const [sort,setSort]=useState("space");
  const [visible,setVisible]=useState(50);

  async function loadDuplicates() {
    setLoading(true);
    setError("");
    try {
      const [groups, overview] = await Promise.all([api.duplicates(), api.duplicateStatus()]);
      setItems(groups);
      setStatus(overview);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setLoading(false);
    }
  }

  async function decide(
    group: DuplicateGroup,
    decision: "keep_all" | "review" | "remove_candidates",
    message: string,
  ) {
    await api.updateDuplicateDecision(group.assetId, decision, "user_review");
    setItems((current) =>
      current.map((item) =>
        item.assetId === group.assetId ? { ...item, decision } : item,
      ),
    );
    setNotice(message);
  }
  async function toggleGroup(group:DuplicateGroup) {
    if (expanded.has(group.assetId)) {
      setExpanded(current=>{const next=new Set(current);next.delete(group.assetId);return next});
      return;
    }
    setExpanded(current=>new Set(current).add(group.assetId));
    if (group.occurrences.length > 0) return;
    setLoadingDetails(current=>new Set(current).add(group.assetId));
    try {
      const occurrences=await api.duplicateOccurrences(group.assetId);
      setItems(current=>current.map(item=>item.assetId===group.assetId?{...item,occurrences}:item));
    } catch (cause) {
      setNotice(`Não foi possível carregar as ocorrências: ${String(cause)}`);
    } finally {
      setLoadingDetails(current=>{const next=new Set(current);next.delete(group.assetId);return next});
    }
  }
  async function decideSelected(decision:"keep_all"|"review"|"remove_candidates") {
    try {
      const result=await api.updateDuplicateDecisions([...selected],decision);
      setItems(current=>current.map(item=>selected.has(item.assetId)?{...item,decision}:item));
      setSelected(new Set());
      setNotice(`${result.affected} grupos atualizados. Nenhum arquivo foi removido.`);
    } catch (cause) {
      setNotice(String(cause));
    }
  }
  useEffect(() => {
    loadDuplicates();
  }, []);
  const filtered=items.filter(group=>filter==="all"||filter==="pending"&&!group.decision||filter==="protected"&&group.safety==="eligible_for_review"||filter==="review"&&group.decision==="review"||filter==="eligible"&&group.safety==="eligible_for_review").sort((a,b)=>sort==="name"?a.filename.localeCompare(b.filename):sort==="copies"?b.occurrenceCount-a.occurrenceCount:b.additionalBytes-a.additionalBytes);
  const duplicateFilters=[
    ["all","Todas",items.length],
    ["pending","Pendentes",items.filter(group=>!group.decision).length],
    ["protected","Protegidas",items.filter(group=>group.safety==="eligible_for_review").length],
    ["review","Revisar",items.filter(group=>group.decision==="review").length],
    ["eligible","Elegíveis",items.filter(group=>group.safety==="eligible_for_review").length],
  ] as const;
  return (
    <>
      <div className="section-heading">
        <div>
          <h2>Duplicatas exatas</h2>
          <p>Mesmo conteúdo agrupado; nada é excluído.</p>
        </div>
        <button onClick={loadDuplicates} disabled={loading}>
          <RefreshCw className={loading ? "spin" : ""} />
          Atualizar
        </button>
      </div>
      {notice && <p className="safe-note" role="status">{notice}</p>}
      {error && <div className="error-box">Não foi possível consultar duplicatas: {error}</div>}
      {status && <div className="duplicate-status" role="status">
        <span className={`status-pill ${status.state === "found" ? "warning" : "success"}`}>{status.state === "found" ? "Duplicatas encontradas" : status.state === "not_analyzed" ? "Aguardando catálogo" : "Análise concluída"}</span>
        <span><strong>{status.catalogAssets.toLocaleString("pt-BR")}</strong> mídias catalogadas</span>
        <span><strong>{status.occurrences.toLocaleString("pt-BR")}</strong> ocorrências ativas</span>
        <span><strong>{status.connectedSources}</strong> de {status.totalSources} fontes conectadas</span>
        <span>Última análise: <strong>{formatDate(status.lastScan)}</strong></span>
      </div>}
      <div className="duplicate-toolbar" aria-label="Organizar duplicatas">
        <div className="duplicate-filters">{duplicateFilters.map(([value,label,count])=><button key={value} className={filter===value?"active":""} aria-pressed={filter===value} onClick={()=>{setFilter(value);setVisible(50)}}>{label}<span>{count}</span></button>)}</div>
        <label>Ordenar por <select value={sort} onChange={event=>setSort(event.target.value)}><option value="space">Maior espaço</option><option value="copies">Mais cópias</option><option value="name">Nome</option></select></label>
      </div>
      <section className="cleanup-planner">
        <div><h3>Plano de limpeza seguro</h3><p>Somente ocorrências com decisão explícita de remoção e réplica verificada podem ser candidatas. Manter ou revisar bloqueia a candidatura. Esta beta apenas simula e não remove arquivos.</p></div>
        <button className="primary" onClick={async()=>setPlan(await api.createCleanupPlan())}>Gerar plano</button>
        {plan&&<><div className="cleanup-summary"><span><strong>{plan.groups}</strong> grupos</span><span><strong>{plan.candidates}</strong> candidatas elegíveis</span><span><strong>{formatBytes(plan.bytes)}</strong> potencial</span><span><strong>{plan.blocked}</strong> bloqueadas</span></div><button onClick={async()=>{const report=await api.exportCleanupPlan(plan.id);setNotice(`Relatório exportado em ${report.path}`)}}>Exportar relatório do plano</button></>}
      </section>
      {selected.size>0&&<div className="duplicate-bulk-bar" role="toolbar" aria-label="Ações nos grupos selecionados"><strong>{selected.size} grupos selecionados</strong><button onClick={()=>void decideSelected("keep_all")}>Manter todas</button><button onClick={()=>void decideSelected("review")}>Revisar depois</button><button disabled={[...selected].some(id=>items.find(item=>item.assetId===id)?.safety!=="eligible_for_review")} onClick={()=>void decideSelected("remove_candidates")}>Marcar candidatas</button><button className="ghost" onClick={()=>setSelected(new Set())}>Limpar seleção</button></div>}
      {!loading && !error && items.length === 0 && (
        <div className="empty-duplicates">
          <Copy />
          <h3>{status?.state === "not_analyzed" ? "A biblioteca ainda não foi analisada" : "Nenhuma duplicata exata encontrada"}</h3>
          <p>
            Um grupo aparece aqui depois que o mesmo conteúdo é encontrado em duas ou mais
            origens importadas. Fotos parecidas não são tratadas como duplicatas exatas.
          </p>
          <small>{status?.totalSources !== status?.connectedSources ? "Conecte e atualize as fontes offline para uma análise completa." : "A análise está atualizada. Fotos visualmente parecidas não são classificadas como cópias exatas."}</small>
        </div>
      )}
      <div className="duplicate-list">
        {filtered.slice(0,visible).map((g) => {
          const open=expanded.has(g.assetId);
          return <article className={`duplicate-group ${open?"expanded":""} ${selected.has(g.assetId)?"selected":""}`} key={g.hash}>
            <button className="duplicate-select" aria-label={`${selected.has(g.assetId)?"Desmarcar":"Selecionar"} grupo ${g.filename}`} aria-pressed={selected.has(g.assetId)} onClick={()=>setSelected(current=>{const next=new Set(current);next.has(g.assetId)?next.delete(g.assetId):next.add(g.assetId);return next})}><Check/></button>
            <button className="duplicate-summary" aria-expanded={open} onClick={()=>void toggleGroup(g)}>
              <span className="duplicate-name"><Copy/><span><strong>{g.filename}</strong><small>{formatBytes(g.bytes)} por arquivo</small></span></span>
              <span className="duplicate-pill">{g.occurrenceCount} cópias</span>
              <span className="duplicate-pill space">+ {formatBytes(g.additionalBytes)}</span>
              <span className={`duplicate-pill ${g.safety==="eligible_for_review"?"success":"warning"}`}>{g.safety==="eligible_for_review"?"Protegida":"Proteção pendente"}</span>
              <span className={`duplicate-pill decision ${g.decision||"pending"}`}>{g.decision==="keep_all"?"Manter todas":g.decision==="review"?"Revisar":g.decision==="remove_candidates"?"Candidatas":"Sem decisão"}</span>
              <ChevronDown/>
            </button>
            {open&&<div className="duplicate-details">
              <DuplicateThumb assetId={g.assetId} filename={g.filename} />
              <div className="duplicate-main">
              <p>{formatBytes(g.additionalBytes)} em ocorrências adicionais · {g.safety==="eligible_for_review"?`${formatBytes(g.reclaimableBytes)} aptos para futura revisão`:"proteja o acervo antes de decidir"}</p>
              {loadingDetails.has(g.assetId)&&<p className="duplicate-loading"><LoaderCircle className="spin"/> Carregando ocorrências sob demanda…</p>}
              <div className="occurrence-comparison" aria-label={`Comparação de ${g.filename}`}>
                {g.occurrences.map((o, i) => (
                  <section key={o.id}>
                    <strong><HardDrive />{i===0?"Referência":"Ocorrência adicional"}</strong>
                    <span>{o.source}<small>{o.path}</small></span>
                    <small>{g.safety==="eligible_for_review"?"Réplica verificada":"Proteção pendente"}</small>
                    <div><button className={o.decision==="keep"?"active":""} onClick={async()=>{await api.updateOccurrenceDecision(o.id,"keep");setItems(current=>current.map(group=>group.assetId===g.assetId?{...group,occurrences:group.occurrences.map(item=>item.id===o.id?{...item,decision:"keep"}:item)}:group))}}>Manter</button><button className={o.decision==="review"?"active":""} onClick={async()=>{await api.updateOccurrenceDecision(o.id,"review");setItems(current=>current.map(group=>group.assetId===g.assetId?{...group,occurrences:group.occurrences.map(item=>item.id===o.id?{...item,decision:"review"}:item)}:group))}}>Revisar</button><button disabled={i===0||g.safety!=="eligible_for_review"} className={o.decision==="remove_candidate"?"active":""} onClick={async()=>{await api.updateOccurrenceDecision(o.id,"remove_candidate");setItems(current=>current.map(group=>group.assetId===g.assetId?{...group,occurrences:group.occurrences.map(item=>item.id===o.id?{...item,decision:"remove_candidate"}:item)}:group))}}>Candidata</button></div>
                  </section>
                ))}
              </div>
              <div className="duplicate-actions">
                <button
                  className={g.decision === "keep_all" ? "active" : ""}
                  onClick={() =>
                    decide(g, "keep_all", "Grupo marcado para manter todas as cópias.")
                  }
                >
                  Manter todas
                </button>
                <button
                  className={g.decision === "review" ? "active" : ""}
                  onClick={() =>
                    decide(g, "review", "Grupo separado para revisão posterior.")
                  }
                >
                  Revisar depois
                </button>
                <button
                  className={g.decision === "remove_candidates" ? "active" : ""}
                  disabled={g.safety !== "eligible_for_review"}
                  title={
                    g.safety !== "eligible_for_review"
                      ? "Crie e verifique a réplica antes desta decisão."
                      : undefined
                  }
                  onClick={() =>
                    decide(
                      g,
                      "remove_candidates",
                      "Cópias adicionais marcadas como candidatas. Nenhum arquivo foi removido.",
                    )
                  }
                >
                  Marcar candidatas
                </button>
              </div>
            </div>
            </div>}
          </article>})}
      </div>
      {visible<filtered.length&&<button className="load-more-duplicates" onClick={()=>setVisible(value=>value+50)}>Carregar mais {Math.min(50,filtered.length-visible)} grupos</button>}
    </>
  );
}
function DuplicateThumb({assetId,filename}:{assetId:string;filename:string}){const[src,setSrc]=useState<string|null>();useEffect(()=>{let live=true;api.thumbnail(assetId).then(value=>live&&setSrc(value));return()=>{live=false}},[assetId]);return <div className="duplicate-preview">{src?<img src={src} alt={`Prévia de ${filename}`}/>:<Copy/>}</div>}
function Albums({navigate}:{navigate:(view:View)=>void}) {
  const [items, setItems] = useState<Album[]>([]),
    [smart, setSmart] = useState<SavedView[]>([]),
    [tags, setTags] = useState<TagInfo[]>([]),
    [people, setPeople] = useState<PersonInfo[]>([]),
    [name, setName] = useState(""),
    [creating, setCreating] = useState(false);
  const load = () => api.albums().then(setItems);
  useEffect(() => {
    load();
    api.savedViews().then(views=>setSmart(views.filter(view=>view.smartAlbum)));
    api.tags().then(setTags);
    api.people().then(setPeople);
  }, []);
  return (
    <>
      <div className="section-heading">
        <div>
          <h2>Álbuns</h2>
          <p>Agrupe memórias sem duplicar originais.</p>
        </div>
        <button className="primary" onClick={() => setCreating(true)}>
          <Plus />
          Novo álbum
        </button>
      </div>
      {creating && (
        <div className="inline-create">
          <input
            aria-label="Nome do álbum"
            value={name}
            onChange={(e) => setName(e.target.value)}
          />
          <button onClick={() => setCreating(false)}>Cancelar</button>
          <button
            className="primary"
            onClick={async () => {
              await api.createAlbum(name);
              setCreating(false);
              setName("");
              load();
            }}
          >
            Criar álbum
          </button>
        </div>
      )}
      <div className="album-grid">
        {smart.map((view) => (
          <article key={view.id} className="smart-album" onClick={()=>{openGalleryWithFilters(view.filters);navigate("library")}}>
            <div><Search /></div>
            <h3>{view.name}</h3>
            <p>Álbum inteligente · atualizado automaticamente</p>
            <div className="album-actions"><button onClick={async event=>{event.stopPropagation();const name=prompt("Novo nome",view.name);if(name){await api.renameSavedView(view.id,name);setSmart(await api.savedViews().then(views=>views.filter(item=>item.smartAlbum)))}}}>Renomear</button><button onClick={async event=>{event.stopPropagation();if(confirm(`Excluir ${view.name}?`)){await api.deleteSavedView(view.id);setSmart(current=>current.filter(item=>item.id!==view.id))}}}>Excluir</button></div>
          </article>
        ))}
        {items.map((a) => (
          <article key={a.id} className="smart-album" onClick={()=>{openGalleryWithFilters({albumId:a.id});navigate("library")}}>
            <div>
              <AlbumIcon />
            </div>
            <h3>{a.name}</h3>
            <p>{a.assetCount} itens</p>
            <div className="album-actions"><button onClick={async event=>{event.stopPropagation();const name=prompt("Novo nome",a.name);if(name){await api.renameAlbum(a.id,name);load()}}}>Renomear</button><button onClick={async event=>{event.stopPropagation();if(confirm(`Excluir ${a.name}? As mídias permanecerão no acervo.`)){await api.deleteAlbum(a.id);load()}}}>Excluir</button></div>
          </article>
        ))}
      </div>
      <section className="tag-manager"><header><div><h3>Tags</h3><p>Crie e aplique tags selecionando arquivos na galeria. Aqui você pode administrar as classificações existentes.</p></div><button onClick={()=>navigate("library")}><Tags/> Ir para a galeria</button></header><div>{tags.map(tag=><span key={tag.id}><button onClick={async()=>{const name=prompt("Novo nome da tag",tag.name);if(name){await api.renameTag(tag.id,name);setTags(await api.tags())}}}>{tag.name} · {tag.assetCount}</button><button aria-label={`Excluir tag ${tag.name}`} onClick={async()=>{if(confirm(`Remover a tag ${tag.name} do catálogo?`)){await api.deleteTag(tag.id);setTags(current=>current.filter(item=>item.id!==tag.id))}}}><X/></button></span>)}</div></section>
      <section className="tag-manager people-manager"><h3><UserRound/> Pessoas</h3><p>Cadastro manual de nomes no catálogo local. A associação às mídias ainda não está disponível nesta versão; nenhum dado é enviado para a nuvem.</p><button onClick={async()=>{const name=prompt("Nome da pessoa");if(name){await api.createPerson(name);setPeople(await api.people())}}}><Plus/>Adicionar pessoa</button><div>{people.map(person=><span key={person.id}><button>{person.name} · {person.assetCount}</button><button aria-label={`Excluir pessoa ${person.name}`} onClick={async()=>{if(confirm(`Remover ${person.name} do índice local? As mídias não serão alteradas.`)){await api.deletePerson(person.id);setPeople(await api.people())}}}><X/></button></span>)}</div></section>
    </>
  );
}
function Protection({changed}:{changed:(library:LibraryConfig)=>void}) {
  const [result, setResult] = useState(""),
    [config, setConfig] = useState<LibraryConfig>(),
    [backup, setBackup] = useState(""),
    [master, setMaster] = useState(""),
    [migrating, setMigrating] = useState(false),
    [thumbnailHealth, setThumbnailHealth] = useState<ThumbnailAudit>(),
    [repairing, setRepairing] = useState(false),
    [repairProgress,setRepairProgress]=useState<ThumbnailRepairProgress>(),
    [health,setHealth]=useState<LibraryHealth>(),
    [queue, setQueue] = useState<ProtectionQueueStats>();
  useEffect(() => {
    api.getLibrary().then((x) => {
      if (x) {
        setConfig(x);
        setBackup(x.backupPath);
        setMaster(x.masterPath);
      }
    });
    api.protectionQueue().then(setQueue);
    api.auditThumbnails(false).then(setThumbnailHealth).catch(() => {});
    api.libraryHealth().then(setHealth).catch(()=>{});
  }, []);
  useEffect(()=>{
    if(!repairing)return;
    const poll=()=>api.thumbnailRepairProgress().then(setRepairProgress).catch(()=>{});
    poll();
    const timer=window.setInterval(poll,350);
    return()=>window.clearInterval(timer);
  },[repairing]);
  useEffect(()=>{
    if(!queue?.processing)return;
    const timer=window.setInterval(()=>api.protectionQueue().then(setQueue).catch(()=>{}),2000);
    return()=>window.clearInterval(timer);
  },[queue?.processing]);
  const choose = async (set: (x: string) => void) => {
    const p = await api.chooseFolder();
    if (p) set(p);
  };
  return (
    <>
      <div className="section-heading">
        <div>
          <h2>Proteção e armazenamento</h2>
          <p>Gerencie a cópia-mestre e a fila independente de proteção.</p>
        </div>
        <div className="activity-actions">
          <button
            onClick={async () => {
              const report = await api.exportDiagnostics();
              setResult("Diagnóstico seguro exportado em " + report.path);
            }}
          >
            Exportar diagnóstico
          </button>
          <button
            onClick={async () =>
              setResult(
                `${await api.clearCache()} miniaturas removidas do cache`,
              )
            }
          >
            Limpar cache
          </button>
          <button
            onClick={async () => {
              const r = await api.rebuildCache();
              setResult(
                `${r.generated} miniaturas geradas · ${r.failed} falhas`,
              );
            }}
          >
            Reconstruir miniaturas
          </button>
          <button
            className="primary"
            onClick={async () => {
              await api.verifyBackup();
              setResult("Verificação iniciada em segundo plano. Acompanhe, pause ou cancele em Atividade.");
            }}
          >
            <ShieldCheck />
            Verificar agora
          </button>
        </div>
      </div>
      {result && (
        <div className="notice" role="status">
          {result}
        </div>
      )}
      {health&&<section className={`health-overview ${health.overall}`}>
        <header>
          <div><span className={`status-pill ${health.overall === "healthy" ? "success" : health.overall === "attention" ? "warning" : "error"}`}>{health.overall === "healthy" ? "Tudo saudável" : health.overall === "attention" ? "Requer atenção" : "Ação necessária"}</span><h3>Saúde da biblioteca</h3><p>{health.checks.filter(check=>check.state!=="healthy").length ? `${health.checks.filter(check=>check.state!=="healthy").length} pontos merecem sua atenção.` : "Catálogo, mídias e ferramentas operando normalmente."}</p></div>
          <div className="health-score"><strong>{health.checks.filter(check=>check.state==="healthy").length}/{health.checks.length}</strong><span>verificações saudáveis</span></div>
        </header>
        <div className="health-actions">{health.checks.filter(check=>check.state!=="healthy"&&!['exiftool','ffmpeg','ffprobe'].includes(check.key)).map(check=><article key={check.key} className={check.state}><span className={`status-dot ${check.state}`}/><div><strong>{check.label}</strong><small>{check.detail}</small></div><span className={`status-pill ${check.state}`}>{check.state==="warning"?"Atenção":"Erro"}</span></article>)}</div>
        <details className="health-technical"><summary>Ver detalhes técnicos e verificações saudáveis</summary><div>{health.checks.filter(check=>check.state==="healthy"||['exiftool','ffmpeg','ffprobe'].includes(check.key)).map(check=><p key={check.key}><span>{check.label}</span><strong>{check.detail}</strong><i className={`status-dot ${check.state}`}/></p>)}</div></details>
      </section>}
      <div className="protection-flow">
        <article>
          <Database />
          <h3>Acervo mestre</h3>
          <p>{config?.masterPath}</p>
        </article>
        <ChevronRight />
        <article>
          <Folder />
          <h3>Réplica local</h3>
          <p>{config?.backupPath}</p>
        </article>
        <ChevronRight />
        <article>
          <Cloud />
          <h3>Nuvem Google</h3>
          <p>Estado desconhecido</p>
        </article>
      </div>
      <div className="storage-settings">
        <article>
          <h3>Saúde das miniaturas</h3>
          <p>
            <strong>{thumbnailHealth?.valid ?? 0}</strong> válidas ·{" "}
            <strong>{(thumbnailHealth?.missing ?? 0) + (thumbnailHealth?.stale ?? 0) + (thumbnailHealth?.corrupt ?? 0)}</strong> para reparar
          </p>
          {!!thumbnailHealth?.failureCategories.length&&<div className="thumbnail-failure-categories" aria-label="Causas das falhas de preview">{thumbnailHealth.failureCategories.map(category=><span key={category.key} className={category.recoverable?"recoverable":"permanent"}><strong>{category.items}</strong> {category.label}<small>{category.recoverable?"Pode ser reprocessada":"Limitação permanente"}</small></span>)}</div>}
          {repairing && (
            <div className="thumbnail-repair-progress" role="progressbar" aria-label="Reparo de miniaturas em andamento">
              <span>Verificando {repairProgress?.processed || 0} de {repairProgress?.total || thumbnailHealth?.total || 0} mídias</span>
              <div><i style={{width:`${repairProgress?.total ? Math.round(repairProgress.processed/repairProgress.total*100) : 2}%`}} /></div>
              <small>{repairProgress?.regenerated || 0} recuperadas · {repairProgress?.failed || 0} falhas · a galeria continua disponível</small>
            </div>
          )}
          <button
            disabled={repairing || !thumbnailHealth || thumbnailHealth.valid === thumbnailHealth.total}
            onClick={async () => {
              setRepairing(true);
              setResult("Reparo de miniaturas em andamento. A galeria continua disponível.");
              try {
                const audit = await api.auditThumbnails(true);
                const finalHealth = await api.auditThumbnails(false);
                setThumbnailHealth(finalHealth);
                setResult(
                  `Reparo concluído: ${finalHealth.valid} de ${finalHealth.total} miniaturas válidas · ${audit.regenerated} recuperadas · ${audit.failed} falhas.`,
                );
              } catch (cause) {
                setResult(`Falha no reparo: ${cause instanceof Error ? cause.message : String(cause)}`);
              } finally {
                setRepairing(false);
              }
            }}
          >
            <RefreshCw className={repairing ? "spin" : ""} />
            {repairing ? "Reparando…" : "Reparar pendências"}
          </button>
        </article>
        <article>
          <h3>Fila de proteção</h3>
          <div className="protection-queue-stats">
            <span><strong>{queue?.pending ?? 0}</strong><small>Pendentes</small></span>
            <span><strong>{queue?.processing ?? 0}</strong><small>Em cópia</small></span>
            <span><strong>{queue?.completed ?? 0}</strong><small>Protegidos</small></span>
            <span className={(queue?.failed??0)>0?"attention":""}><strong>{queue?.failed ?? 0}</strong><small>Falhas</small></span>
          </div>
          <div className="protection-queue-progress" role="progressbar" aria-label="Cobertura da fila de proteção" aria-valuenow={queue&&(queue.pending+queue.processing+queue.completed+queue.failed)>0?Math.round(queue.completed/(queue.pending+queue.processing+queue.completed+queue.failed)*100):100}><i style={{width:`${queue&&(queue.pending+queue.processing+queue.completed+queue.failed)>0?Math.round(queue.completed/(queue.pending+queue.processing+queue.completed+queue.failed)*100):100}%`}}/></div>
          <p>{formatBytes(queue?.pendingBytes ?? 0)} aguardando proteção{queue?.processing?" · atualização automática a cada 2 segundos":""}</p>
          <button className="primary" disabled={!queue?.pending && !queue?.failed} onClick={async()=>{try{await api.protectPending();setResult("Proteção iniciada em segundo plano. O progresso está disponível em Atividade.");setQueue(await api.protectionQueue())}catch(error){setResult(String(error))}}}><ShieldCheck/>Proteger agora</button>
        </article>
        <article>
          <h3>Alterar réplica</h3>
          <div className="folder-input">
            <input
              aria-label="Novo destino da réplica"
              value={backup}
              onChange={(e) => setBackup(e.target.value)}
            />
            <button onClick={() => choose(setBackup)}>
              <FolderOpen />
              Escolher
            </button>
          </div>
          <button
            onClick={async () => {
              try {
              const next = await api.updateBackupPath(backup);
              setConfig(next);
              changed(next);
              setResult(
                "Destino da réplica atualizado; itens pendentes foram preservados.",
              );
              } catch(error) {setResult(String(error));}
            }}
          >
            Salvar réplica
          </button>
        </article>
        <article>
          <h3>Migrar acervo-mestre</h3>
          <p>
            Todos os originais serão copiados e verificados antes da troca do
            catálogo.
          </p>
          <div className="folder-input">
            <input
              aria-label="Novo destino do acervo"
              value={master}
              onChange={(e) => setMaster(e.target.value)}
            />
            <button onClick={() => choose(setMaster)}>
              <FolderOpen />
              Escolher
            </button>
          </div>
          <button
            disabled={migrating || master === config?.masterPath}
            onClick={async () => {
              if (
                !confirm(
                  "Migrar e verificar integralmente o acervo? O local atual será preservado.",
                )
              )
                return;
              setMigrating(true);setResult("Migração em andamento. Aguarde a cópia e a verificação; o acervo anterior será preservado.");
              try {
              const m = await api.migrateMaster(master);
              setResult(
                `Migração concluída: ${m.processedItems} arquivos verificados. O acervo anterior foi preservado.`,
              );
              const next=await api.getLibrary();
              setConfig(next || undefined);
              if(next){setMaster(next.masterPath);changed(next);}
              }catch(error){setResult(String(error));}finally{setMigrating(false);}
            }}
          >
            {migrating?"Migrando e verificando…":"Migrar com verificação"}
          </button>
        </article>
      </div>
    </>
  );
}
function Recovery() {
  const [jobs, setJobs] = useState<RecoverableJob[]>([]);
  useEffect(() => {
    api
      .recoverableJobs()
      .then(setJobs)
      .catch(() => {});
  }, []);
  const j = jobs[0];
  if (!j) return null;
  return (
    <ModalFrame label="Trabalho interrompido" onClose={()=>setJobs([])}>
      <div className="modal">
        <h2>Uma importação foi interrompida</h2>
        <p>{j.sourcePath}</p>
        <p>{j.interruptionReason}</p>
        <div className="modal-actions">
          <button
            onClick={async () => {
              await api.discardJob(j.jobId);
              setJobs((v) => v.slice(1));
            }}
          >
            Descartar trabalho
          </button>
          <button
            className="primary"
            onClick={async () => {
              await api.resumeJob(j.jobId);
              setJobs((v) => v.slice(1));
            }}
          >
            Retomar com segurança
          </button>
        </div>
      </div>
    </ModalFrame>
  );
}
function ImportWizard({
  close,
  navigate,
  initialJobId,
}: {
  close: () => void;
  navigate: (x: View) => void;
  initialJobId?: string;
}) {
  const [step, setStep] = useState<
      "source" | "analysis" | "summary" | "progress" | "protection" | "done"
    >("source"),
    [path, setPath] = useState(
      () => localStorage.getItem("lumina:last-source") || "E:\\DCIM",
    ),
    [name, setName] = useState("Nova fonte"),
    [summary, setSummary] = useState<ImportSummary>(),
    [plan, setPlan] = useState<StoragePlan>(),
    [progress, setProgress] = useState<JobProgress>(),
    [error, setError] = useState(""),
    [activeJob, setActiveJob] = useState<string>();
  const observer = useRef(new AbortController());
  useEffect(()=>{observer.current=new AbortController();return()=>observer.current.abort();},[]);
  useEffect(() => {
    if (!activeJob || !("__TAURI_INTERNALS__" in window)) return;
    let stop: (() => void) | undefined;
    let live = true;
    listen<JobProgress>(
      "job-progress",
      (e) => live && e.payload.jobId === activeJob && setProgress(e.payload),
    ).then((unlisten) => {if(live)stop=unlisten;else unlisten();}).catch(error=>{if(live)setError(String(error));});
    return () => {live=false;stop?.();};
  }, [activeJob]);
  const loadReview = async (id: string) => {
    const [summary,plan]=await Promise.all([api.importSummary(id),api.storagePlan(id)]);
    if(observer.current.signal.aborted)return;
    setSummary(summary);
    setPlan(plan);
    setStep("summary");
  };
  const hydrate = async (id: string) => {
    const p = await api.jobProgress(id);
    if(observer.current.signal.aborted)return;
    setProgress(p);
    if (["ready", "waiting_space", "batch_pending"].includes(p.state)) {
      await loadReview(id);
      if (p.state === "waiting_space")
        setError(
          "Não há espaço suficiente. A análise foi preservada; libere espaço e verifique novamente.",
        );
      if (p.state === "batch_pending")
        setError(
          "O lote anterior está no acervo. Selecione o próximo lote pendente.",
        );
    } else if (
      p.state === "protection_pending" ||
      p.state === "waiting_backup_space"
    )
      setStep("protection");
    else if (p.state === "completed") setStep("done");
    else if (
      [
        "consolidating",
        "protecting",
        "paused",
        "pausing",
        "canceling",
      ].includes(p.state)
    ) {
      setSummary(await api.importSummary(id));
      setStep("progress");
    } else if (["queued", "analyzing"].includes(p.state)) setStep("analysis");
  };
  useEffect(() => {
    if (!initialJobId) return;
    setActiveJob(initialJobId);
    let live=true;
    let timer:ReturnType<typeof setTimeout>;
    const poll=async()=>{try{await hydrate(initialJobId);}catch(error){if(live)setError(String(error));}finally{if(live)timer=setTimeout(poll,1000);}};
    void poll();
    return () => {live=false;clearTimeout(timer);};
  }, [initialJobId]);
  const wait = (id: string, states: string[]) => waitForJob(id,states,observer.current.signal,setProgress);
  const choose = async () => {
    const selected = await api.chooseFolder();
    if (!selected) return;
    setPath(selected);
    localStorage.setItem("lumina:last-source", selected);
    const suggested = selected.split(/[\\/]/).filter(Boolean).pop();
    if (suggested) setName(suggested);
  };
  const analyze = async () => {
    if (!path.trim()) {
      setError("Escolha uma pasta para analisar.");
      return;
    }
    setStep("analysis");
    setError("");
    localStorage.setItem("lumina:last-source", path);
    try {
      const id = await api.startAnalysis(path, name.trim() || "Nova fonte");
      if(observer.current.signal.aborted)return;
      setActiveJob(id);
      const p = await wait(id, ["ready", "failed", "canceled"]);
      if (p.state !== "ready") throw Error(p.state);
      await loadReview(id);
    } catch (e) {
      if(observer.current.signal.aborted)return;
      setError(String(e));
      setStep("source");
    }
  };
  const recheck = async () => {
    if (!summary) return;
    const next = await api.storagePlan(summary.jobId);
    setPlan(next);
    setError(
      next.canConsolidate
        ? "Espaço confirmado. A consolidação pode começar."
        : `Ainda faltam ${formatBytes(next.missingBytes)}.`,
    );
  };
  const selectBatch = async (mode: string, value?: string) => {
    if (!summary) return;
    await api.selectImport(
      summary.jobId,
      mode,
      value,
      mode === "maximum_safe" ? plan?.maximumSafeBytes : undefined,
    );
    setPlan(await api.storagePlan(summary.jobId));
    setError("");
  };
  const consolidate = async () => {
    if (!summary) return;
    const next = await api.storagePlan(summary.jobId);
    setPlan(next);
    if (!next.canConsolidate) {
      setError(
        `Faltam ${formatBytes(next.missingBytes)}. A análise está preservada e não será refeita.`,
      );
      return;
    }
    setStep("progress");
    try {
      await api.startConsolidation(summary.jobId);
      if(observer.current.signal.aborted)return;
      const p = await wait(summary.jobId, [
        "completed",
        "protection_pending",
        "batch_pending",
        "failed",
        "canceled",
        "waiting_space",
      ]);
      if (p.state === "completed") setStep("done");
      else if (p.state === "protection_pending") setStep("protection");
      else if (p.state === "batch_pending") {
        await loadReview(summary.jobId);
        setError(
          "Lote consolidado. Selecione os itens restantes para continuar.",
        );
      } else if (p.state === "waiting_space") {
        await loadReview(summary.jobId);
        setError("O espaço disponível mudou. A análise foi preservada.");
      } else throw Error(p.state === "canceled" ? "JOB_CANCELED" : p.state);
    } catch (e) {
      if(observer.current.signal.aborted)return;
      setError(
        String(e).includes("JOB_CANCELED")
          ? "Importação cancelada. Arquivos já verificados permanecem seguros e o histórico foi preservado."
          : String(e),
      );
      setStep("summary");
    }
  };
  const protect = async () => {
    if (!summary) return;
    setStep("progress");
    try {
    await api.startProtection(summary.jobId);
    if(observer.current.signal.aborted)return;
    const p = await wait(summary.jobId, [
      "completed",
      "backup_error",
      "waiting_backup_space",
      "canceled",
      "failed",
    ]);
    if (p.state === "completed") setStep("done");
    else {
      setProgress(p);
      setStep("protection");
    }
    } catch(error) {
      if(observer.current.signal.aborted)return;
      setError(String(error));setStep("protection");
    }
  };
  const control = async (action: "paused" | "running" | "canceled") =>
      summary && setProgress(await api.controlImport(summary.jobId, action)),
    percent = Math.round(progress?.overallPercent || 0),
    stagePercent = Math.round(progress?.stagePercent || 0);
  return (
    <ModalFrame label="Importação de mídia" onClose={close}>
      <div className="modal">
        <button
          aria-label="Fechar importação"
          className="icon-only close"
          onClick={close}
        >
          <X />
        </button>
        {step === "source" && (
          <>
            <p className="eyebrow">NOVA IMPORTAÇÃO · 1 DE 2</p>
            <h2>Escolha uma fonte</h2>
            <p>A primeira etapa apenas analisa. Nada será alterado.</p>
            <label>
              Nome da fonte
              <input value={name} onChange={(e) => setName(e.target.value)} />
            </label>
            <label>
              Pasta ou unidade
              <div className="folder-input">
                <input
                  placeholder="Escolha uma pasta no computador"
                  value={path}
                  onChange={(e) => setPath(e.target.value)}
                />
                <button type="button" onClick={choose}>
                  <FolderOpen />
                  Escolher pasta…
                </button>
              </div>
            </label>
            {error && <p className="error">{error}</p>}
            <div className="modal-actions">
              <button onClick={close}>Cancelar</button>
              <button
                className="primary"
                disabled={!path.trim()}
                onClick={analyze}
              >
                <Search />
                Analisar fonte
              </button>
            </div>
          </>
        )}
        {step === "analysis" && (
          <div className="analyzing">
            <LoaderCircle className="spin" />
            <h2>
              {progress?.state === "queued"
                ? "Análise aguardando na fila"
                : "Analisando em segundo plano…"}
            </h2>
            <p className="analysis-stage">
              {progress
                ? stageText(progress.stage, progress.state)
                : "Preparando descoberta…"}
            </p>
            {progress && (
              <>
                <div
                  className="progress import-bar"
                  role="progressbar"
                  aria-label="Progresso da etapa de análise"
                  aria-valuenow={stagePercent}
                >
                  <i style={{ width: `${stagePercent}%` }} />
                </div>
                <p>
                  {progress.stage === "metadata"
                    ? progress.currentFile ||
                      "Preparando informações das mídias"
                    : `${progress.processedItems.toLocaleString("pt-BR")} de ${progress.totalItems.toLocaleString("pt-BR")} arquivos`}
                </p>
              </>
            )}
            <p>
              Você pode continuar navegando. O trabalho permanecerá visível em
              Atividade.
            </p>
            <button onClick={close}>Continuar navegando</button>
          </div>
        )}
        {step === "summary" && summary && (
          <>
            <p className="eyebrow">NOVA IMPORTAÇÃO · 2 DE 2</p>
            <h2>
              {plan && !plan.canConsolidate
                ? "Escolha o que cabe com segurança"
                : "Pronto para consolidar"}
            </h2>
            <div className="summary-grid">
              <span>
                <strong>{plan?.selectedItems ?? summary.newFiles}</strong>{" "}
                selecionados
              </span>
              <span>
                <strong>{summary.duplicates}</strong> duplicatas exatas
              </span>
              <span>
                <strong>{summary.invalid}</strong> para revisar
              </span>
              <span>
                <strong>
                  {formatBytes(plan?.selectedBytes ?? summary.requiredBytes)}
                </strong>{" "}
                no acervo
              </span>
            </div>
            {summary.issues.length > 0 && (
              <div className="import-issues" aria-label="Itens que precisam de revisão">
                <strong>O que precisa de atenção</strong>
                {summary.issues.map((issue) => (
                  <div className="import-issue" key={`${issue.kind}-${issue.extension}`}>
                    <span>{issue.items} arquivos .{issue.extension.toUpperCase()} · {formatBytes(issue.bytes)}</span>
                    <small>{issue.message} Eles não serão copiados; a origem permanece intacta.</small>
                  </div>
                ))}
              </div>
            )}
            <div className="batch-options">
              <button onClick={() => selectBatch("all")}>Tudo</button>
              <button onClick={() => selectBatch("media_type", "photo")}>
                Fotos
              </button>
              <button onClick={() => selectBatch("media_type", "raw")}>
                RAW
              </button>
              <button onClick={() => selectBatch("media_type", "video")}>
                Vídeos
              </button>
              {plan && (
                <button onClick={() => selectBatch("maximum_safe")}>
                  Máximo seguro ({plan.maximumSafeItems})
                </button>
              )}
            </div>
            {plan && (
              <div className={plan.canConsolidate ? "safe-note" : "error"}>
                <HardDrive />
                <span>
                  Acervo: {formatBytes(plan.masterAvailableBytes)} livres ·
                  Réplica: {formatBytes(plan.backupAvailableBytes)} livres
                  {plan.sameVolume ? " · mesma unidade física" : ""}
                  {!plan.canConsolidate && (
                    <>
                      {" "}
                      · faltam <strong>{formatBytes(plan.missingBytes)}</strong>
                    </>
                  )}
                </span>
              </div>
            )}
            <div className="safe-note">
              <ShieldCheck />A análise está salva e suas fontes não serão
              alteradas.
            </div>
            {error && (
              <p className={plan?.canConsolidate ? "safe-note" : "error"}>
                {error}
              </p>
            )}
            <div className="modal-actions">
              <button onClick={() => setStep("source")}>Voltar</button>
              {plan && !plan.canConsolidate && (
                <button onClick={recheck}>Verificar espaço novamente</button>
              )}
              <button
                className="primary"
                disabled={plan ? !plan.canConsolidate : true}
                onClick={consolidate}
              >
                <Archive />
                Consolidar {plan?.selectedItems ?? summary.newFiles} itens
              </button>
            </div>
          </>
        )}
        {step === "progress" && (
          <div className="import-progress">
            <p className="eyebrow">IMPORTAÇÃO EM ANDAMENTO</p>
            <h2>
              {progress?.state === "paused"
                ? "Importação pausada"
                : "Consolidando com segurança"}
            </h2>
            <div
              className="progress import-bar"
              role="progressbar"
              aria-label="Progresso geral da importação"
              aria-valuenow={percent}
            >
              <i style={{ width: `${percent}%` }} />
            </div>
            <div
              className="progress import-bar"
              role="progressbar"
              aria-label="Progresso da etapa"
              aria-valuenow={stagePercent}
            >
              <i style={{ width: `${stagePercent}%` }} />
            </div>
            <p>{progress?.currentFile}</p>
            <div className="state-grid">
              <span>
                Acervo: <strong>{copyEvidenceLabel(progress?.libraryState)}</strong>
              </span>
              <span>
                Réplica: <strong>{copyEvidenceLabel(progress?.backupState)}</strong>
              </span>
            </div>
            <div className="modal-actions">
              <button
                onClick={() =>
                  control(progress?.state === "paused" ? "running" : "paused")
                }
              >
                {progress?.state === "paused" ? "Retomar" : "Pausar"}
              </button>
              <button onClick={() => control("canceled")}>
                Cancelar importação
              </button>
            </div>
          </div>
        )}
        {step === "protection" && (
          <div className="done">
            <CheckCircle2 />
            <p className="eyebrow">ACERVO CONSOLIDADO</p>
            <h2>As mídias já estão disponíveis na galeria.</h2>
            <p>
              A réplica é uma etapa separada. Outra pasta no mesmo disco não
              protege contra falha física. Você pode iniciá-la agora ou continuar navegando.
            </p>
            {progress?.state === "waiting_backup_space" && (
              <p className="error">
                A réplica está sem espaço. A cópia no acervo e a fila foram
                preservadas.
              </p>
            )}
            <div className="modal-actions">
              <button onClick={() => navigate("library")}>Ver galeria</button>
              <button className="primary" onClick={protect}>
                <ShieldCheck />
                Proteger agora
              </button>
            </div>
          </div>
        )}
        {step === "done" && (
          <div className="done">
            <CheckCircle2 />
            <p className="eyebrow">IMPORTAÇÃO CONCLUÍDA</p>
            <h2>Suas mídias foram verificadas.</h2>
            <div className="modal-actions">
              <button onClick={() => navigate("activity")}>
                Ver atividade
              </button>
              <button className="primary" onClick={() => navigate("library")}>
                Ver mídias importadas
              </button>
            </div>
          </div>
        )}
      </div>
    </ModalFrame>
  );
}
