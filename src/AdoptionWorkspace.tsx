import {useEffect,useState} from "react";
import {globalApi,type AdoptionRun,type AdoptionItem,type CatalogPage} from "./globalApi";
import {formatBytes} from "./format";

const states:Record<string,string>={ready:"Aguardando sua aprovação",running:"Conferindo os arquivos recuperados",paused:"Conferência pausada",interrupted:"Conferência interrompida",incomplete:"Há arquivos para conferir",completed:"Adotado como acervo principal",stale:"Prepare uma nova proposta"};

export default function AdoptionWorkspace({recovery}: {recovery:string}) {
  const [name,setName]=useState("Acervo recuperado");
  const [runs,setRuns]=useState<AdoptionRun[]>([]);
  const [selected,setSelected]=useState("");
  const [page,setPage]=useState<CatalogPage<AdoptionItem>>({items:[]});
  const [cursors,setCursors]=useState([0]);
  const [approved,setApproved]=useState(false);
  const [busy,setBusy]=useState(false),[error,setError]=useState("");
  const [refresh,setRefresh]=useState(0);
  useEffect(()=>{setSelected("");setRuns([]);setApproved(false);},[recovery]);
  useEffect(()=>{
    let live=true,timer:ReturnType<typeof setTimeout>;
    const load=async()=>{try{
      const next=await globalApi.adoptions(recovery);
      if(live){setRuns(next);setSelected(id=>next.some(r=>r.id===id)?id:next[0]?.id||"");timer=setTimeout(load,next.some(r=>r.state==="running")?1000:5000);}
    }catch(e){if(live){setError(String(e));timer=setTimeout(load,5000);}}};
    void load();return ()=>{live=false;clearTimeout(timer);};
  },[recovery,refresh]);
  const run=runs.find(r=>r.id===selected);
  const snapshot=`${run?.state}:${run?.checked}:${run?.failed}`;
  useEffect(()=>{setApproved(false);setCursors([0]);setPage({items:[]});},[selected]);
  useEffect(()=>{
    if(!selected)return;
    let live=true;
    globalApi.adoptionItems(selected,cursors.at(-1)!).then(p=>{if(live)setPage(p);}).catch(e=>{if(live)setError(String(e));});
    return ()=>{live=false;};
  },[selected,cursors,snapshot,refresh]);
  const act=async(work:()=>Promise<unknown>)=>{if(busy)return;setBusy(true);setError("");try{await work();setRefresh(v=>v+1);}catch(e){setError(String(e));}finally{setBusy(false);}};
  const active=runs.some(r=>r.state==="running");
  return <section aria-label="Adotar recuperação como acervo" className="adoption-workspace">
    <h4>Usar a recuperação como acervo principal</h4>
    <p>Se este será o disco do seu acervo, prepare a troca dos locais no catálogo. A proposta inclui apenas os arquivos com decisão de preservar. Após sua aprovação, cada arquivo será conferido novamente por inteiro antes de registrar a troca.</p>
    {error&&<p role="alert" className="source-media-warning">{error}</p>}
    <form onSubmit={e=>{e.preventDefault();void act(async()=>{const id=await globalApi.prepareAdoption(recovery,name);setSelected(id);});}} className="global-registration">
      <label>Nome do novo disco do acervo<input required maxLength={100} value={name} onChange={e=>setName(e.target.value)}/></label>
      <button disabled={busy||active||!name.trim()}>Preparar adoção do acervo</button>
    </form>
    {runs.length>1&&<label>Proposta de adoção<select value={selected} onChange={e=>setSelected(e.target.value)}>{runs.map(r=><option key={r.id} value={r.id}>{r.name} · {states[r.state]||r.state}</option>)}</select></label>}
    {run&&<>
      <p><span className="global-pill">{states[run.state]||run.state}</span> · {run.items} arquivos · {formatBytes(run.bytes)}</p>
      <p><strong>{run.name}</strong> — {run.destination}</p>
      <p>{run.replacing} locais anteriores {run.state==="completed"?"foram":"serão"} substituídos no catálogo. {run.skipped} arquivos recuperados ficaram fora desta proposta.</p>
      <p>Os arquivos anteriores permanecem nos discos. O histórico da adoção registra seus locais. Para liberar espaço em uma fonte, faça uma nova conferência em Liberar espaço.</p>
      {run.lastError&&<p className="source-media-warning">{run.lastError}</p>}
      {run.state==="running"&&<p role="status">{run.checked} de {run.items} arquivos conferidos · {run.failed} pendências. O acervo anterior continua em uso até a conferência terminar.</p>}
      {run.state==="completed"&&<p role="status">{run.current?"A Biblioteca já usa os arquivos recuperados. As tags, os álbuns e as decisões continuam ligados às mesmas mídias.":"Esta adoção faz parte do histórico. Os locais principais foram alterados depois; consulte os locais atuais na Biblioteca."}</p>}
      {run.state==="ready"&&<label className="global-filter"><input type="checkbox" checked={approved} onChange={e=>setApproved(e.target.checked)}/>Conferi os locais e autorizo usar estes arquivos como acervo principal.</label>}
      <div className="global-actions">
        {run.state==="ready"&&<button className="primary" disabled={busy||active||!approved} onClick={()=>void act(()=>globalApi.startAdoption(run.id,true))}>Aprovar e adotar acervo</button>}
        {run.state==="running"&&<button disabled={busy} onClick={()=>void act(()=>globalApi.pause(run.id))}>Pausar adoção</button>}
        {["paused","interrupted","incomplete"].includes(run.state)&&<button disabled={busy||active} onClick={()=>void act(()=>globalApi.startAdoption(run.id,false))}>Conferir novamente e retomar adoção</button>}
      </div>
      <div className="archive-items">{page.items.map(item=><article key={item.id}>
        <div><strong>{item.filename}</strong><span className="global-pill">{item.state==="checked"?"Conferido nesta tentativa":item.state==="failed"?"Precisa conferir":"A conferir"}</span></div>
        <p>Novo local: {item.destination}</p><small>{item.previous?`Local anterior: ${item.previous}`:"Sem local principal anterior"}</small>
        {item.lastError&&<p className="source-media-warning">{item.lastError}</p>}
      </article>)}</div>
      <div className="global-pagination"><button disabled={cursors.length===1} onClick={()=>setCursors(v=>v.slice(0,-1))}>Locais anteriores</button><span>Página {cursors.length}</span><button disabled={page.next==null} onClick={()=>setCursors(v=>[...v,page.next!])}>Mais locais</button></div>
    </>}
  </section>;
}
