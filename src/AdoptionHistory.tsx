import {useEffect,useState} from "react";
import {globalApi} from "./globalApi";
import {formatDate} from "./format";
import AdoptionWorkspace from "./AdoptionWorkspace";

export default function AdoptionHistory(){
  const [recoveries,setRecoveries]=useState<Array<{id:string;destination:string;createdAt:string;items:number}>>([]);
  const [selected,setSelected]=useState(""),[error,setError]=useState("");
  useEffect(()=>{
    let live=true,timer:ReturnType<typeof setTimeout>;
    const load=async()=>{try{const rows=await globalApi.recoveredArchives();if(live){setRecoveries(rows);setSelected(id=>rows.some(r=>r.id===id)?id:rows[0]?.id||"");setError("");}}catch(e){if(live)setError(String(e));}finally{if(live)timer=setTimeout(load,5000);}};
    void load();return()=>{live=false;clearTimeout(timer);};
  },[]);
  if(!recoveries.length&&!error)return null;
  return <section className="protection-card adoption-history" aria-label="Recuperações concluídas">
    <h3>Recuperações concluídas</h3><p>Os arquivos já recuperados podem virar seu acervo principal. Esta etapa é local e pode ser feita com a conta Google desconectada. A lista mostra as 20 recuperações concluídas mais recentes.</p>
    {error&&<p role="alert">{error}</p>}
    {!!recoveries.length&&<label>Recuperação para adotar<select value={selected} onChange={e=>setSelected(e.target.value)}>{recoveries.map(r=><option key={r.id} value={r.id}>{formatDate(r.createdAt)} · {r.items} arquivos · {r.destination}</option>)}</select></label>}
    {selected&&<AdoptionWorkspace key={selected} recovery={selected}/>}
  </section>;
}
