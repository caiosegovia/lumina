import {useEffect,useState} from "react";
import {api} from "./api";
import {globalApi,type SourceDiscovery,type DiscoveredFolder,type CatalogPage} from "./globalApi";
import {formatBytes,formatDate} from "./format";
const states:Record<string,string>={running:"Procurando pastas",paused:"Busca pausada",interrupted:"Precisa retomar",incomplete:"Há pastas sem acesso",completed:"Busca concluída"};
const display=(path:string)=>path.replace(/^\\\\\?\\/,"");
export default function SourceDiscoveryWorkspace({onRegistered}:{onRegistered:(id:string)=>void}){
  const [path,setPath]=useState(""),[runs,setRuns]=useState<SourceDiscovery[]>([]),[selected,setSelected]=useState("");
  const [page,setPage]=useState<CatalogPage<DiscoveredFolder>>({items:[]}),[cursors,setCursors]=useState([0]);
  const [busy,setBusy]=useState(false),[error,setError]=useState(""),[refresh,setRefresh]=useState(0);
  useEffect(()=>{let live=true;let timer:ReturnType<typeof setTimeout>;const load=async()=>{try{const next=await globalApi.discoveries();if(live){setRuns(next);setSelected(id=>next.some(r=>r.id===id)?id:next[0]?.id||"");timer=setTimeout(load,next.some(r=>r.state==="running")?1000:5000);}}catch(e){if(live){setError(String(e));timer=setTimeout(load,5000);}}};void load();return()=>{live=false;clearTimeout(timer);};},[refresh]);
  const run=runs.find(r=>r.id===selected),snapshot=`${run?.folders}:${run?.pending}:${run?.state}`;
  useEffect(()=>{setCursors([0]);setPage({items:[]});},[selected]);
  useEffect(()=>{if(!selected)return;let live=true;globalApi.discoveryFolders(selected,cursors.at(-1)!).then(next=>{if(live)setPage(next);}).catch(e=>{if(live)setError(String(e));});return()=>{live=false;};},[selected,cursors,snapshot,refresh]);
  const act=async(work:()=>Promise<unknown>)=>{if(busy)return;setBusy(true);setError("");try{await work();setRefresh(v=>v+1);}catch(e){setError(String(e));}finally{setBusy(false);}};
  const active=runs.some(r=>r.state==="running");
  return <section className="source-discovery-workspace protection-card" aria-label="Encontrar pastas com mídias"><h3>Encontrar pastas com mídias</h3><p>Escolha um disco ou uma pasta para localizar fotos e vídeos espalhados. A busca conta arquivos por formato; você escolhe quais pastas cadastrar e quando analisar seus conteúdos.</p>
    {error&&<p className="source-media-warning" role="alert">{error}</p>}
    <form className="global-registration" onSubmit={e=>{e.preventDefault();void act(async()=>setSelected(await globalApi.createDiscovery(path)));}}><label>Disco ou pasta para procurar<input required value={path} onChange={e=>setPath(e.target.value)} placeholder="D:\\"/></label><div className="global-actions"><button type="button" disabled={busy||active} onClick={()=>void act(async()=>{const p=await api.chooseFolder();if(p)setPath(p);})}>Escolher onde procurar</button><button className="primary" disabled={busy||active||!path.trim()}>Procurar pastas com mídias</button></div></form>
    <p className="global-muted">Sem copiar ou excluir arquivos. Links, pastas de sistema e armazenamento do Lumina não são percorridos. As contagens são uma visão da busca, não uma confirmação de integridade ou de duplicatas.</p>
    {runs.length>0&&<label className="archive-plan-select">Buscas nos discos<select value={selected} onChange={e=>setSelected(e.target.value)}>{runs.map(r=><option value={r.id} key={r.id}>{formatDate(r.createdAt)} · {display(r.root)}</option>)}</select></label>}
    {run&&<><div className="global-progress" role="status"><span className="global-pill">{states[run.state]||run.state}</span><span>{run.media} mídias · {formatBytes(run.bytes)} · {run.pending} pastas por percorrer · {run.skipped} locais ignorados · {run.errors} falhas</span></div><p className="cleanup-path">Escopo: {display(run.root)}</p>{run.lastError&&<p className="source-media-warning">{run.lastError}</p>}
      {run.state==="running"?<button disabled={busy} onClick={()=>void act(()=>globalApi.pause(run.id))}>Pausar busca</button>:["paused","interrupted","incomplete"].includes(run.state)&&<button disabled={busy||active} onClick={()=>void act(()=>globalApi.resumeDiscovery(run.id))}>Retomar busca</button>}
      <div className="archive-items">{page.items.map(folder=><article key={folder.id}><div><strong>{folder.name}</strong><span>{folder.media} mídias · {formatBytes(folder.bytes)}</span></div><p className="cleanup-path">{display(folder.path)}</p>{folder.lastError&&<p className="source-media-warning">{folder.lastError}</p>}{folder.media>0&&folder.state==="done"&&<button disabled={busy} onClick={()=>void act(async()=>onRegistered(await globalApi.register(folder.path,folder.name)))}>Cadastrar pasta {folder.name}</button>}</article>)}</div>
      <div className="global-pagination"><button disabled={cursors.length===1} onClick={()=>setCursors(v=>v.slice(0,-1))}>Pastas anteriores</button><span>Página {cursors.length}</span><button disabled={page.next==null} onClick={()=>setCursors(v=>[...v,page.next!])}>Mais pastas encontradas</button></div>
    </>}
  </section>;
}
