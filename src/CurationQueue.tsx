import { useEffect, useState } from "react";
import { globalApi, type CurationPage, type CurationPreview, type CurationReason, type GlobalContent } from "./globalApi";
import { ContentThumbnail } from "./SourceMediaDetails";
import ModalFrame from "./ModalFrame";
import { formatBytes } from "./format";

export const curationLabels: Record<CurationReason, string> = {
  all: "Todos os motivos", copies: "Cópias idênticas", single: "Sem versões vinculadas",
  edits: "Possíveis edições", complementary: "RAW e versões complementares",
  resolution: "Mais resolução disponível", uncertain: "Precisa comparar", burst: "Capturas de bursts",
};
export default function CurationQueue({sourceId,revision,onChanged,onOpen}:{sourceId?:string;revision:string;onChanged:()=>void;onOpen:(content:GlobalContent)=>void}) {
  const [reason,setReason]=useState<CurationReason>("all"),[cursors,setCursors]=useState([0]);
  const [page,setPage]=useState<CurationPage>({revision:0,items:[],scanned:0});
  const [selected,setSelected]=useState<Set<number>>(new Set()),[preview,setPreview]=useState<CurationPreview>();
  const [confirmed,setConfirmed]=useState<Set<number>>(new Set());
  const [busy,setBusy]=useState(false),[loading,setLoading]=useState(true),[refresh,setRefresh]=useState(0);
  const [error,setError]=useState(""),[message,setMessage]=useState("");
  useEffect(()=>{setCursors([0]);setSelected(new Set());setPreview(undefined);setConfirmed(new Set());},[sourceId]);
  useEffect(()=>{let live=true;setLoading(true);setError("");globalApi.curationQueue(sourceId,cursors.at(-1)!,reason).then(p=>{if(live)setPage(p);}).catch(e=>{if(live)setError(String(e));}).finally(()=>{if(live)setLoading(false);});return()=>{live=false;};},[sourceId,cursors,reason,revision,refresh]);
  // Inventory progress may refresh the page every second. Keep the user's
  // review open; only a changed decision revision clears the approval. Cached
  // metadata changes are additionally checked by the server's preview digest.
  useEffect(()=>{setSelected(new Set());setPreview(undefined);setConfirmed(new Set());},[page.revision]);
  const actionable=page.items.filter(i=>i.effects.length>0);
  const prepare=async()=>{setBusy(true);setError("");try{setPreview(await globalApi.curationPreview(sourceId,[...selected]));setConfirmed(new Set());}catch(e){setError(String(e));}finally{setBusy(false);}};
  const approve=async()=>{
    if(!preview)return;setBusy(true);setError("");
    try{await globalApi.approveCuration({expectedRevision:preview.revision,sourceId,captureIds:preview.items.map(i=>i.captureId),signature:preview.signature,visuallyConfirmed:preview.items.filter(i=>i.requiresVisualConfirmation).every(i=>confirmed.has(i.captureId))});setPreview(undefined);setSelected(new Set());setMessage("Propostas aprovadas. As escolhas e os motivos estão no histórico; a última aprovação pode ser desfeita por inteiro.");setRefresh(v=>v+1);onChanged();}
    catch(e){setError(String(e));setConfirmed(new Set());}finally{setBusy(false);}
  };
  const toggle=(id:number,checked:boolean)=>setSelected(old=>{const next=new Set(old);if(checked)next.add(id);else next.delete(id);return next;});
  return <section className="curation-queue" aria-label="Sugestões explicadas" aria-busy={loading}>
    <label className="global-filter">Revisar por motivo<select value={reason} disabled={busy} onChange={e=>{setReason(e.target.value as CurationReason);setCursors([0]);setSelected(new Set());}}>{Object.entries(curationLabels).map(([key,label])=><option key={key} value={key}>{label}</option>)}</select></label>
    <p>Revise por fonte; as sugestões incluem versões encontradas nas outras fontes já analisadas.</p>
    <p className="global-muted">{page.items.length} resultado(s) entre {page.scanned} captura(s) consultada(s) nesta página.{reason!=="all"&&page.next!=null&&" O filtro pode encontrar outras sugestões nas próximas páginas."}</p>
    {error&&<p role="alert">{error}</p>}{message&&<p role="status" className="review-feedback">{message}</p>}
    <div className="capture-batchbar"><label className="global-filter"><input type="checkbox" checked={actionable.length>0&&actionable.every(i=>selected.has(i.captureId))} disabled={busy||loading||!actionable.length} onChange={e=>setSelected(new Set(e.target.checked?actionable.map(i=>i.captureId):[]))}/>Selecionar propostas disponíveis nesta página</label><button disabled={busy||loading||!selected.size} onClick={()=>void prepare()}>Conferir {selected.size||""} proposta(s)</button></div>
    {page.items.map(item=><article className="curation-card" key={item.captureId}>
      <header><input type="checkbox" aria-label={`Selecionar proposta ${item.anchor.filename}`} checked={selected.has(item.captureId)} disabled={busy||loading||!item.effects.length} onChange={e=>toggle(item.captureId,e.target.checked)}/><ContentThumbnail content={item.anchor}/><div><strong>{item.anchor.filename}</strong><small>{item.versions} versão(ões) · {item.copies} local(is)</small><span className="global-pill">{curationLabels[item.reason]}</span></div></header>
      <p><strong>{item.requiresVisualConfirmation?"Proposta: substituir a versão atual no catálogo":item.effects.length?`Proposta: preservar ${item.effects.length} versão(ões) pendente(s)`:"Nenhuma escolha nova neste momento"}</strong></p>
      {item.replacement&&<p>Versão indicada: <strong>{item.replacement.filename}</strong></p>}
      {item.nextStep&&!item.effects.length&&<p className="source-media-warning">{item.nextStep}</p>}
      <details><summary>Por que esta sugestão?</summary><ul>{item.explanation.map((text,i)=><li key={i}>{text}</li>)}</ul><ul>{item.cautions.map((text,i)=><li key={i}>{text}</li>)}</ul></details>
      <button onClick={()=>onOpen(item.anchor)}>Abrir captura para conferir</button>
    </article>)}
    {!page.items.length&&<p className="global-empty">{loading?"Consultando sugestões…":page.next!=null?"Nenhuma sugestão deste motivo neste bloco. Continue pelas próximas capturas.":"Nenhuma sugestão deste motivo neste bloco final."}</p>}
    <div className="global-pagination"><button disabled={busy||loading||cursors.length===1} onClick={()=>{setCursors(v=>v.slice(0,-1));setSelected(new Set());}}>Sugestões anteriores</button><span>Página {cursors.length}</span><button disabled={busy||loading||page.next==null} onClick={()=>{setCursors(v=>[...v,page.next!]);setSelected(new Set());}}>Próximas sugestões</button></div>
    {preview&&<ModalFrame label="Conferir propostas do lote" onClose={()=>{if(!busy)setPreview(undefined);}} className="global-app review-backdrop"><section className="review-comparator curation-preview">
      <h1>Conferir propostas do lote</h1><p>{preview.items.length} captura(s): preservar {preview.preserve} versão(ões) pendente(s), com {formatBytes(preview.preserveBytes)} de conteúdo único, e substituir {preview.retire} versão(ões) no catálogo.</p>
      <p>A aprovação registra escolhas. As etapas de cópia e envio continuam separadas; os arquivos anteriores permanecem no disco.</p>
      {preview.items.map(item=><article className="curation-card" key={item.captureId}>
        <h2>{item.anchor.filename}</h2><span className="global-pill">{curationLabels[item.reason]}</span>
        <ul>{item.explanation.map((text,i)=><li key={i}>{text}</li>)}</ul>
        <ul>{item.effects.map(effect=><li key={effect.content.id}><strong>{effect.content.filename}</strong>: {effect.decision==="preserve"?"preservar no acervo":"retirar da escolha de preservação; arquivo mantido no disco"}</li>)}</ul>
        {item.cover!=null&&<p>{item.replacement ? <><strong>{item.replacement.filename}</strong> permanece preservado e será a capa desta captura.</> : "A versão de maior resolução será a capa desta captura."}</p>}
        <details><summary>Cuidados desta proposta</summary><ul>{item.cautions.map((text,i)=><li key={i}>{text}</li>)}</ul></details>
        <button disabled={busy} onClick={()=>{setPreview(undefined);onOpen(item.anchor);}}>Voltar à comparação desta captura</button>
        {item.requiresVisualConfirmation&&<label className="global-filter"><input type="checkbox" checked={confirmed.has(item.captureId)} onChange={e=>setConfirmed(old=>{const next=new Set(old);if(e.target.checked)next.add(item.captureId);else next.delete(item.captureId);return next;})}/>Conferi conteúdo, recorte e tratamento de {item.anchor.filename}; aprovo esta substituição.</label>}
      </article>)}
      {busy&&<p role="status">Conferindo os arquivos centralizados e registrando o lote… Aguarde a conclusão.</p>}{error&&<p role="alert">{error}</p>}<div className="global-actions"><button disabled={busy||preview.items.some(i=>i.requiresVisualConfirmation&&!confirmed.has(i.captureId))} onClick={()=>void approve()}>Aprovar propostas do lote</button>{error&&<button disabled={busy} onClick={()=>void prepare()}>Atualizar resumo do lote</button>}<button disabled={busy} onClick={()=>setPreview(undefined)}>Voltar às sugestões</button></div>
    </section></ModalFrame>}
  </section>;
}
