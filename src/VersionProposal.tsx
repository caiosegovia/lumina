import {lazy,Suspense,useEffect,useState} from "react";
import {globalApi,type GlobalContent,type VersionProposal as Proposal,type Preservation} from "./globalApi";
const MetadataMerge=lazy(()=>import("./MetadataMerge"));

const value=(v:unknown)=>v==null?"Não informado":typeof v==="string"?v:JSON.stringify(v);
export default function VersionProposal({left,right,revision,decisions,onPreserve,onChanged}:{left:GlobalContent;right:GlobalContent;revision?:number;decisions:[Preservation|undefined,Preservation|undefined];onPreserve:(id:number)=>void;onChanged:()=>void}) {
  const [proposal,setProposal]=useState<Proposal>();
  const [refresh,setRefresh]=useState(0),[error,setError]=useState("");
  const [busy,setBusy]=useState(false),[confirmed,setConfirmed]=useState(false);
  const [message,setMessage]=useState("");
  const [merging,setMerging]=useState(false);
  useEffect(()=>{
    let live=true;setProposal(undefined);setConfirmed(false);setError("");
    globalApi.versionProposal(left.id,right.id).then(p=>{if(live)setProposal(p);}).catch(e=>{if(live)setError(String(e));});
    return ()=>{live=false;};
  },[left.id,right.id,revision,refresh]);
  const preferred=proposal?.preferred===left.id?left:proposal?.preferred===right.id?right:undefined;
  const previous=proposal?.previous===left.id?left:proposal?.previous===right.id?right:undefined;
  const preferredDecision=preferred?.id===left.id?decisions[0]:decisions[1];
  const replace=async()=>{
    if(!proposal?.canReplace||!previous||!preferred||!confirmed||busy)return;
    setBusy(true);setError("");setMessage("");
    try{
      await globalApi.replaceVersion(proposal.revision,previous.id,preferred.id,true);
      setConfirmed(false);setMessage("Substituição registrada. A versão indicada será exibida na Biblioteca; o arquivo anterior permanece no disco. A escolha pode ser desfeita no histórico da revisão.");
      onChanged();setRefresh(v=>v+1);
    }catch(e){setError(String(e));setConfirmed(false);}finally{setBusy(false);}
  };
  return <section className="version-proposal" aria-label="Atributos e proposta de versões">
    <h2>Atributos para sua decisão</h2>
    {!proposal&&!error&&<p role="status">Reunindo os atributos das duas versões…</p>}
    {error&&<p role="alert" className="source-media-warning">{error}</p>}
    {message&&<p role="status">{message}</p>}
    {proposal&&<>
      <table className="version-attributes"><caption>Comparação dos dados registrados</caption><thead><tr><th>Atributo</th><th>{left.filename}</th><th>{right.filename}</th></tr></thead>
        <tbody>{proposal.attributes.map(a=><tr key={a.key}><th scope="row">{a.label}</th><td>{value(a.left)}{a.leftEstimated&&" (estimativa)"}</td><td>{value(a.right)}{a.rightEstimated&&" (estimativa)"}</td></tr>)}</tbody>
      </table>
      {proposal.visual&&<section className="version-visual-evidence" aria-label="Indícios visuais das prévias"><h3>{proposal.visual.label}</h3><p>{proposal.visual.detail}</p><p className="global-muted">Análise aproximada de prévias reduzidas. A comparação dos pixels originais e a confirmação da sua escolha continuam necessárias.</p></section>}
      <details open={merging} onToggle={e=>setMerging(e.currentTarget.open)}><summary>Reunir metadados entre estas versões</summary>{merging&&<Suspense fallback={<p role="status">Carregando conciliação de metadados…</p>}><MetadataMerge key={`${left.id}-${right.id}`} left={left} right={right} revision={revision} onChanged={()=>{setRefresh(v=>v+1);onChanged();}}/></Suspense>}</details>
      {preferred&&<p><span className="global-pill">Mais resolução para conferir</span> <strong>{preferred.filename}</strong></p>}
      <ul>{proposal.reasons.map(r=><li key={r}>{r}</li>)}</ul>
      <ul className="global-muted">{proposal.cautions.map(r=><li key={r}>{r}</li>)}</ul>
      {preferred&&!proposal.canReplace&&preferredDecision!=="preserve"&&<button disabled={busy} onClick={()=>onPreserve(preferred.id)}>Preservar a versão indicada</button>}
      {proposal.canReplace&&previous&&preferred&&<>
        <p>Ao aprovar, <strong>{preferred.filename}</strong> passa a representar a captura e <strong>{previous.filename}</strong> fica marcado para não incluir entre as versões preservadas na Biblioteca. O arquivo anterior permanece no disco e sua remoção exige conferência manual.</p>
        <label className="global-filter"><input type="checkbox" checked={confirmed} disabled={busy} onChange={e=>setConfirmed(e.target.checked)}/>Conferi que as duas versões mantêm o mesmo conteúdo, recorte e tratamento.</label>
        <button className="primary" disabled={busy||!confirmed} onClick={()=>void replace()}>Substituir versão atual no catálogo</button>
      </>}
    </>}
    <button disabled={busy} onClick={()=>setRefresh(v=>v+1)}>Atualizar atributos e proposta</button>
  </section>;
}
