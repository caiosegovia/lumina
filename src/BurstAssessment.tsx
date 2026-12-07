import {useEffect,useState} from "react";
import {globalApi,type BurstEvidence} from "./globalApi";
export default function BurstAssessment({left,right,revision,onChanged}:{left:number;right:number;revision?:number;onChanged:()=>void}){
 const [evidence,setEvidence]=useState<BurstEvidence>(),[busy,setBusy]=useState(false),[error,setError]=useState(""),[refresh,setRefresh]=useState(0),[confirm,setConfirm]=useState(false);
 useEffect(()=>{let live=true;setEvidence(undefined);setConfirm(false);setError("");globalApi.burstEvidence(left,right).then(s=>{if(live)setEvidence(s);}).catch(e=>{if(live)setError(String(e));});return()=>{live=false;};},[left,right,revision,refresh]);
 const act=async(work:()=>Promise<unknown>)=>{if(busy)return;setBusy(true);setError("");try{await work();setRefresh(v=>v+1);onChanged();}catch(e){setError(String(e));setConfirm(false);}finally{setBusy(false);}};
 return <section className="protection-card burst-assessment" aria-label="Sugestão de sequência de fotos"><h3>Sequência de fotos</h3>
  {error&&<p role="alert" className="source-media-warning">{error}<button onClick={()=>setRefresh(v=>v+1)}>Atualizar indícios de sequência</button></p>}
  {!evidence&&!error&&<p role="status">Consultando indícios de sequência…</p>}
  {evidence&&<><p><strong>{evidence.status==="suggested"?"Possível burst: capturas distintas de uma sequência":evidence.status==="rejected"?"Sugestão de burst dispensada":"Sem indícios suficientes para sugerir um burst"}</strong></p>
   <ul>{evidence.reasons.map(r=><li key={r}>{r}</li>)}</ul>{evidence.cautions.map(c=><p className="global-muted" key={c}>{c}</p>)}
   {evidence.status==="uncertain"&&<p className="global-muted">Atualize as sugestões para indexar as prévias. Para ler novos marcadores da câmera, atualize a análise da fonte. Horários iguais sem posição de sequência não comprovam um burst.</p>}
   <div className="global-actions">{evidence.status==="suggested"&&<button disabled={busy} onClick={()=>void act(()=>globalApi.dismissBurst(left,right,evidence.revision,true))}>Dispensar sugestão de burst</button>}{evidence.status==="rejected"&&<button disabled={busy} onClick={()=>void act(()=>globalApi.dismissBurst(left,right,evidence.revision,false))}>Reconsiderar sugestão de burst</button>}{evidence.canGroup&&!confirm&&<button disabled={busy} onClick={()=>setConfirm(true)}>Conferir agrupamento deste par</button>}</div>
   {confirm&&evidence.canGroup&&<div className="burst-confirmation"><h4>Conferir duas capturas como burst</h4><p>As duas capturas continuarão distintas. Uma versão de cada captura será preservada; escolhas anteriores de não incluir precisam ser revistas antes. A captura da esquerda será a capa inicial. Nenhum arquivo será copiado ou apagado.</p><div className="global-actions"><button className="primary" disabled={busy} onClick={()=>void act(()=>globalApi.organize({expectedRevision:evidence.revision,contentId:left,action:"burst",captureIds:evidence.captureIds}))}>Confirmar burst de duas capturas</button><button disabled={busy} onClick={()=>setConfirm(false)}>Cancelar agrupamento</button></div></div>}
  </>}
 </section>;
}
