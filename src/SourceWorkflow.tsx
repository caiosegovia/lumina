import { useEffect, useRef, useState } from "react";
import { ArrowRight, Check, Images } from "lucide-react";
import { globalApi, type CurationPage, type CurationPreview, type GlobalContent } from "./globalApi";
import { ContentThumbnail } from "./SourceMediaDetails";
import ModalFrame from "./ModalFrame";
import { formatBytes } from "./format";

// Suggestions are a selection only. Decisions are written after a server-validated preview.
export default function SourceWorkflow({sourceId, revision, onChanged, onOpen, onCopy}: {
  sourceId: string; revision: string; onChanged: () => void;
  onOpen: (content: GlobalContent) => void; onCopy: () => void;
}) {
  const [page, setPage] = useState<CurationPage>({revision:0, items:[], scanned:0});
  const [cursors, setCursors] = useState([0]);
  const [selected, setSelected] = useState<Set<number>>(new Set());
  const seeded = useRef({key:"", ids:new Set<number>()});
  const [preview, setPreview] = useState<CurationPreview>();
  const [filter, setFilter] = useState("all");
  const [busy, setBusy] = useState(false), [loading, setLoading] = useState(true);
  const [error, setError] = useState(""), [message, setMessage] = useState("");
  const cursor = cursors.at(-1)!;
  useEffect(() => {
    let live = true; setLoading(true);
    globalApi.curationQueue(sourceId, cursor, "all").then(next => {
      if (!live) return;
      setPage(next); setError("");
      const key = `${sourceId}:${cursor}:${next.revision}`;
      const suggestions = next.items.filter(simple).map(i => i.captureId);
      if (key !== seeded.current.key) {
        setSelected(new Set(suggestions));
        seeded.current = {key, ids:new Set(next.items.map(i=>i.captureId))};
      } else {
        // Scans can discover more captures without changing the decision revision.
        // Suggest new arrivals while retaining the user's unchecked choices.
        const arrivals = suggestions.filter(id=>!seeded.current.ids.has(id));
        if (arrivals.length) setSelected(current=>new Set([...current,...arrivals]));
        next.items.forEach(i=>seeded.current.ids.add(i.captureId));
      }
    }).catch(e => {if(live)setError(String(e));}).finally(() => {if(live)setLoading(false);});
    return () => {live=false;};
  }, [sourceId, cursor, revision]);
  function simple(item: CurationPage["items"][number]) {
    return ["single","copies"].includes(item.reason) && item.effects.length > 0 &&
      !item.requiresVisualConfirmation && item.effects.every(e => e.decision === "preserve");
  }
  const simples = page.items.filter(simple);
  const known = page.items.filter(i=>!i.effects.length&&!i.nextStep);
  const exceptions = page.items.filter(i=>!simple(i)&&!known.includes(i));
  const items = filter==="simple"?simples:filter==="known"?known:filter==="review"?exceptions:page.items;
  async function prepare() {
    if (busy) return; setBusy(true); setError("");
    try { setPreview(await globalApi.curationPreview(sourceId, [...selected])); }
    catch(e){setError(String(e));} finally {setBusy(false);}
  }
  async function approve() {
    if (!preview || busy) return;
    // If a new relation appeared since the suggestion, require the detailed comparator.
    if (preview.items.some(i=>!simple(i))) {setError("Este conjunto mudou. Volte às fotos e revise as versões antes de aprovar.");return;}
    setBusy(true); setError("");
    try {
      await globalApi.approveCuration({expectedRevision:preview.revision,sourceId,
        captureIds:preview.items.map(i=>i.captureId),signature:preview.signature,visuallyConfirmed:false});
      setPreview(undefined); setSelected(new Set());
      setMessage("Escolhas salvas. Agora confira o destino e o plano de cópia. Os originais continuam na fonte.");
      onChanged();
    } catch(e){setError(String(e));} finally {setBusy(false);}
  }
  return <section className="source-flow" aria-label="Resultado da fonte" aria-busy={loading}>
    {error&&<p className="source-media-warning" role="alert">{error}</p>}
    {message&&<p className="review-feedback" role="status">{message}</p>}
    <div className="source-next-step">
      <div><strong>{selected.size ? `${selected.size} captura(s) simples selecionada(s)` : "Confira suas fotos e continue quando quiser"}</strong>
        <p>As escolhas conhecidas são mantidas. Versões incertas podem ficar para depois.</p></div>
      <div className="global-actions"><button disabled={busy||loading||!selected.size} onClick={()=>void prepare()}>Conferir escolhas</button><button className="primary" onClick={onCopy}>Conferir cópia <ArrowRight/></button></div>
    </div>
    <div className="photo-tabs" role="group" aria-label="Filtrar resultado desta página">
      {[["all","Todas",page.items.length],["simple","Simples",simples.length],["known","Escolhas conhecidas",known.length],["review","Revisar",exceptions.length]].map(([id,label,count])=><button key={id} aria-pressed={filter===id} onClick={()=>setFilter(String(id))}>{label} <small>{count}</small></button>)}
    </div>
    <p className="result-caption">Resultados desta página · {page.scanned} capturas consultadas{page.next!=null?" · há mais resultados nas próximas páginas":""}</p>
    <div className="source-photo-grid">{items.map(item=><article key={item.captureId} className="source-photo">
      {simple(item)&&<label className="photo-selection"><input type="checkbox" aria-label={`Incluir ${item.anchor.filename}`} checked={selected.has(item.captureId)} disabled={busy} onChange={e=>setSelected(prev=>{const next=new Set(prev);e.target.checked?next.add(item.captureId):next.delete(item.captureId);return next;})}/></label>}
      <button className="photo-open" onClick={()=>onOpen(item.anchor)}><ContentThumbnail content={item.anchor}/><strong>{item.anchor.filename}</strong><small>{simple(item)?"Nova escolha sugerida":known.includes(item)?<><Check/>Escolha mantida</>:"Revisar versões"} · {item.versions} versão(ões)</small></button>
    </article>)}</div>
    {!items.length&&<div className="photo-empty"><Images/><h2>{loading?"Preparando as fotos…":"Nenhuma captura neste grupo"}</h2><p>{loading?"Você pode continuar usando o Lumina durante a análise.":"Escolha outro grupo ou atualize a análise da fonte."}</p></div>}
    <div className="global-pagination"><button disabled={busy||loading||cursors.length===1} onClick={()=>setCursors(v=>v.slice(0,-1))}>Página anterior</button><span>Página {cursors.length}</span><button disabled={busy||loading||page.next==null} onClick={()=>setCursors(v=>[...v,page.next!])}>Próxima página</button></div>
    {preview&&<ModalFrame label="Conferir escolhas simples" onClose={()=>{if(!busy)setPreview(undefined);}} className="global-app review-backdrop"><section className="review-comparator">
      <h1>Conferir escolhas</h1><p>Preservar {preview.preserve} versões de {preview.items.length} capturas · {formatBytes(preview.preserveBytes)}.</p>
      <p>Esta aprovação registra suas escolhas no catálogo. Nenhum arquivo será copiado ou removido agora.</p>
      <ul>{preview.items.map(i=><li key={i.captureId}>{i.anchor.filename} · {i.effects.length} versão(ões)</li>)}</ul>
      <p>As demais capturas ficam como estavam. O plano seguinte reúne as versões preservadas desta fonte, incluindo escolhas anteriores, e exige uma confirmação própria.</p>
      {error&&<p role="alert">{error}</p>}
      <div className="global-actions"><button disabled={busy} onClick={()=>setPreview(undefined)}>Voltar às fotos</button><button className="primary" disabled={busy||preview.items.some(i=>!simple(i))} onClick={()=>void approve()}>Aprovar escolhas</button></div>
    </section></ModalFrame>}
  </section>;
}
