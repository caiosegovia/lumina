import {useEffect,useState} from "react";
import {globalApi,type GlobalContent,type MetadataMergeProposal,type CatalogMetadataState} from "./globalApi";
const display=(value:unknown)=>value==null?"Não informado":typeof value==="string"?value:JSON.stringify(value);
export default function MetadataMerge({left,right,revision,onChanged}:{left:GlobalContent;right:GlobalContent;revision?:number;onChanged:()=>void}){
  const [target,setTarget]=useState(right.id),[proposal,setProposal]=useState<MetadataMergeProposal>(),[state,setState]=useState<CatalogMetadataState>();
  const [selected,setSelected]=useState<Set<string>>(new Set()),[refresh,setRefresh]=useState(0),[busy,setBusy]=useState(false),[error,setError]=useState(""),[message,setMessage]=useState("");
  const donor=target===left.id?right.id:left.id;
  useEffect(()=>{let live=true;setError("");setProposal(undefined);setState(undefined);setSelected(new Set());
    Promise.all([globalApi.metadataMergeProposal(target,donor),globalApi.metadataState(target)]).then(([p,s])=>{if(live){setProposal(p);setState(s);setSelected(new Set(p.fields.filter(f=>f.suggested).map(f=>f.key)));}}).catch(e=>{if(live)setError(String(e));});return()=>{live=false;};
  },[target,donor,revision,refresh]);
  const act=async(work:()=>Promise<unknown>,message:string)=>{setBusy(true);setError("");try{await work();setMessage(message);setRefresh(v=>v+1);onChanged();}catch(e){setError(String(e));setSelected(new Set());}finally{setBusy(false);}};
  return <section className="metadata-merge" aria-label="Reunir metadados das versões">
    <p>Escolha a versão que receberá as informações no catálogo. O arquivo original continua intacto; cada campo registra a versão e os metadados de onde veio.</p>
    <label>Aplicar informações em<select value={target} disabled={busy} onChange={e=>{setTarget(Number(e.target.value));setMessage("");}}><option value={left.id}>{left.filename}</option><option value={right.id}>{right.filename}</option></select></label>
    {error&&<p role="alert">{error}</p>}{message&&<p role="status">{message}</p>}
    {proposal&&<><p>Informações oferecidas por <strong>{proposal.donor.filename}</strong>. Datas estimadas e atributos próprios do arquivo, como resolução, software e codec, não são transferidos.</p>
      {proposal.manualFields.length>0&&<p className="source-media-warning">Há ajustes manuais de data ou GPS no destino. Esses campos continuam com seus ajustes; remova o ajuste no detalhe do arquivo se quiser conciliá-los.</p>}
      {proposal.fields.map(field=><article className="curation-card" key={field.key}><label className="global-filter"><input type="checkbox" checked={selected.has(field.key)} disabled={busy} onChange={e=>setSelected(old=>{const next=new Set(old);if(e.target.checked)next.add(field.key);else next.delete(field.key);return next;})}/>{field.label}</label><p>Atual: {display(field.current)}<br/>Proposto: <strong>{display(field.value)}</strong></p>{field.conflict?<p className="source-media-warning">Informações diferentes: escolha explicitamente se deseja usar a proposta.</p>:<span className="global-pill">Completa informação ausente ou estimada</span>}<small>Origem: {field.sources.map(f=>f.source).join(" · ")}</small></article>)}
      {!proposal.fields.length&&<p>Nenhum campo adicional ou diferente disponível nesta direção.</p>}
      <div className="global-actions"><button disabled={busy||!selected.size} onClick={()=>void act(()=>globalApi.mergeMetadata({expectedRevision:proposal.revision,target,donor,fields:[...selected],signature:proposal.signature}),"Metadados reunidos no catálogo, com origem registrada.")}>Aplicar campos selecionados no catálogo</button>{state?.history[0]?.field==="reconciled"&&<button disabled={busy} onClick={()=>void act(()=>globalApi.undoMetadataMerge(target,state.revision),"Última conciliação desfeita. As informações anteriores foram restauradas.")}>Desfazer última conciliação</button>}</div>
    </>}
    <button disabled={busy} onClick={()=>setRefresh(v=>v+1)}>Atualizar informações para conciliar</button>
  </section>;
}
