import { useEffect, useRef, useState } from "react";
import { globalApi, type CatalogPage, type GlobalContent, type GlobalReview, type Preservation, type Relation, type ReviewChange, type ReviewEvent } from "./globalApi";
import { ContentThumbnail } from "./SourceMediaDetails";
import MediaComparison, { DecisionButtons, decisionLabels } from "./MediaComparison";
import { formatBytes, formatDate } from "./format";
import BurstAssessment from "./BurstAssessment";
import VersionProposal from "./VersionProposal";

const relationLabels: Record<string, string> = { linked: "Versões vinculadas", separate: "Capturas diferentes", unreviewed: "Relação pendente" };
const eventLabels: Record<string,string> = {decision:"Preservação",relation:"Relação entre versões",batch_decision:"Escolha em lote",cover:"Capa da captura",split:"Separação de captura",burst:"Agrupamento como burst",burst_cover:"Capa do burst",dissolve_burst:"Burst desagrupado",migration:"Atualização do catálogo"};
const valueLabel = (value?: string) => value ? decisionLabels[value as Preservation] || relationLabels[value] || value : "Sem escolha anterior";
const historyValue = (kind: string, oldValue?: string, newValue?: string) => {
  if (kind === "version_organization" || kind === "undo_version_organization") {
    try {const p=JSON.parse((kind.startsWith("undo_")?oldValue:newValue)||"{}");return `${p.kind==="tag"?"Tag":"Álbum"}: ${p.mode==="include"?"incluir nesta versão":p.mode==="exclude"?"remover desta versão":"usar regra da captura"}${kind.startsWith("undo_")?" (desfeito)":""}.`;}catch{return "Organização de uma versão";}
  }
  if (kind === "curation_batch" || kind === "undo_curation_batch") {
    try { const p = JSON.parse(kind.startsWith("undo_") ? oldValue || "{}" : newValue || "{}"); return `${kind.startsWith("undo_") ? "Lote desfeito" : "Lote aprovado"}: ${p.items?.length || 0} captura(s), ${p.preserve || 0} preservação(ões), ${p.retire || 0} substituição(ões).`; } catch { return "Propostas de preservação e substituição em lote"; }
  }
  return `${valueLabel(oldValue)} → ${valueLabel(newValue)}`;
};
eventLabels.version_organization="Organização desta versão";
eventLabels.burst_suggestion="Revisão de sugestão de burst";
eventLabels.version_replacement = "Substituição de versão";
eventLabels.curation_batch = "Aprovação de propostas em lote";

export default function ContentReview({ content, target, choosing, onChoose, onCompared, onCloseComparison, onChanged, externalRevision }: {
  content: GlobalContent; target?: GlobalContent; choosing: boolean; onChoose: () => void;
  onCompared: (content: GlobalContent) => void; onCloseComparison: () => void;
  onChanged?: () => void;
  externalRevision?: number;
}) {
  const [review, setReview] = useState<GlobalReview>();
  const [other, setOther] = useState<GlobalReview>();
  const [history, setHistory] = useState<CatalogPage<ReviewEvent>>({ items: [] });
  const [cursor, setCursor] = useState(0);
  const [historyCursor, setHistoryCursor] = useState(0);
  const [refresh, setRefresh] = useState(0);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [message, setMessage] = useState("");
  const [indexing, setIndexing] = useState(false);
  const stop = useRef(false), alive = useRef(true);
  useEffect(() => { alive.current = true; return () => { alive.current = false; stop.current = true; }; }, []);
  useEffect(() => {
    let live = true;
    setReview(undefined);
    Promise.all([globalApi.review(content.id, cursor, target?.id), globalApi.reviewHistory(content.id, historyCursor)]).then(([next, events]) => { if (live) { setReview(next); setHistory(events); } }).catch(e => { if (live) setError(String(e)); });
    return () => { live = false; };
  }, [content.id, cursor, historyCursor, refresh, target?.id, externalRevision]);
  useEffect(() => {
    let live = true;
    setOther(undefined);
    if (target) globalApi.review(target.id).then(next => { if (live) setOther(next); }).catch(e => { if (live) setError(String(e)); });
    return () => { live = false; };
  }, [target?.id, refresh, externalRevision]);

  const act = async (work: () => Promise<unknown>, message: string) => {
    if (!review || busy) return;
    setBusy(true); setError(""); setMessage("");
    try { await work(); if (alive.current) { setMessage(message); onChanged?.(); } }
    catch (e) { if (alive.current) setError(String(e)); }
    finally { if (alive.current) { setBusy(false); setHistoryCursor(0); setRefresh(v => v + 1); } }
  };
  const change = (value: Omit<ReviewChange, "expectedRevision">, message: string) => void act(() => globalApi.changeReview({ expectedRevision: review!.revision, ...value }), message);
  const decide = (id: number, decision: Preservation) => change({ contentId: id, decision }, "Escolha salva. O grupo continua aberto para você conferir.");
  const relate = (relation: Relation) => target && change({ contentId: content.id, otherId: target.id, relation }, "Relação salva. As escolhas de preservação continuam separadas.");
  const index = async () => {
    stop.current = false; setIndexing(true); setError(""); let after = 0, processed = 0, skipped = 0;
    try {
      do {
        const result = await globalApi.indexReview(after); processed += result.processed; skipped += result.skipped;
        if (!alive.current) return;
        setMessage(`${processed} prévias consultadas${skipped ? `; ${skipped} sem índice disponível` : ""}.`);
        if (result.next == null) break;
        after = result.next;
      } while (!stop.current);
    } catch (e) { if (alive.current) setError(String(e)); }
    finally { if (alive.current) { setIndexing(false); setRefresh(v => v + 1); setCursor(0); } }
  };
  const relation = review?.comparisonRelation;
  const feedback = <>{error && <div role="alert" className="source-media-warning"><p>{error}</p><button onClick={() => { setError(""); setRefresh(v => v + 1); }}>Atualizar revisão</button></div>}{message && <p role="status" className="review-feedback">{message}</p>}</>;
  return <section className="content-review" aria-label="Revisão do conteúdo">
    <h3>O que guardar</h3><p>Uma escolha vale para todas as cópias com os mesmos bytes, em qualquer fonte. Arquivos semelhantes têm escolhas próprias.</p>
    <span className={`global-pill decision-${review?.decision || "pending"}`}>{review ? decisionLabels[review.decision] : "Carregando revisão…"}</span>
    <DecisionButtons value={review?.decision} disabled={busy} onChange={value => decide(content.id, value)} />
    <p className="global-muted">A escolha prepara a organização do acervo. A aprovação do plano de cópia será uma etapa própria.</p>
    <div className="global-actions"><button disabled={!review || busy || !review.canUndo} onClick={() => void act(() => globalApi.undoReview(content.id, review!.revision), "Última escolha desfeita e registrada no histórico.")}>Desfazer última escolha</button><button onClick={onChoose} aria-pressed={choosing}>{choosing ? "Cancelar escolha do outro arquivo" : "Escolher outro arquivo para comparar"}</button></div>
    {choosing && <p role="status" className="source-media-warning">Clique em outro arquivo na lista ao lado. O conteúdo atual continuará como referência.</p>}
    {!target && feedback}
    <details className="review-history"><summary>Histórico deste conteúdo</summary>
      {history.items.length === 0 && <p className="global-muted">Nenhuma escolha registrada para este conteúdo.</p>}
      {history.items.map(event => <article key={event.id}><strong>{event.kind.startsWith("undo_") ? "Escolha desfeita" : eventLabels[event.kind] || "Organização"}</strong><p>{event.contentName}{event.otherName ? ` ↔ ${event.otherName}` : ""}</p><p>{historyValue(event.kind,event.oldValue,event.newValue)}</p><small>{formatDate(event.createdAt)}</small></article>)}
      <div className="global-actions"><button disabled={!historyCursor} onClick={() => setHistoryCursor(0)}>Mais recentes</button><button disabled={history.next == null} onClick={() => setHistoryCursor(history.next!)}>Escolhas anteriores</button></div>
    </details>
    <div className="review-related">
      <h3>Possíveis versões</h3><p>Sugestões para conferência visual. Uma foto parecida também pode ser outra captura.</p>
      <div className="global-actions"><button disabled={indexing} onClick={() => void index()}>Atualizar sugestões</button>{indexing && <button onClick={() => { stop.current = true; }}>Parar após o lote atual</button>}</div>
      {review && <p className="global-muted">{review.indexed} de {review.eligible} imagens com prévia indexadas. O índice usa prévias; recortes podem passar despercebidos. Para vídeos, analise imagem e áudio em Revisar capturas; os candidatos aparecem aqui. Você também pode escolher um par manualmente.</p>}
      {review?.related.items.map(item => <article className="review-candidate" key={item.content.id}>
        <button onClick={() => onCompared(item.content)}><ContentThumbnail content={item.content} /><span><strong>{item.content.filename}</strong><small>{formatBytes(item.content.bytes)} · {item.content.copies} local(is)</small></span><span>Comparar</span></button>
        <span className="global-pill">{item.relation ? relationLabels[item.relation] : "Semelhança a conferir"}</span><span className="global-pill">{decisionLabels[item.decision]}</span>
        <ul>{item.reasons.map(reason => <li key={reason}>{reason}</li>)}</ul>
      </article>)}
      {review?.related.items.length === 0 && <p className="global-muted">Nenhuma sugestão nesta página. Isso não prova que não existam outras versões. Você pode escolher dois arquivos para comparar e vincular.</p>}
      <div className="global-actions"><button disabled={!cursor} onClick={() => setCursor(0)}>Primeiras sugestões</button><button disabled={review?.related.next == null} onClick={() => setCursor(review!.related.next!)}>Mais sugestões</button></div>
    </div>
    {target && <MediaComparison key={`${content.id}:${target.id}`} left={content} right={target} decisions={[review?.decision, other?.decision]} busy={busy || !review || !other} onDecision={decide} onClose={onCloseComparison}>
      <VersionProposal left={content} right={target} revision={review?.revision} decisions={[review?.decision,other?.decision]} onPreserve={id=>decide(id,"preserve")} onChanged={()=>{setRefresh(v=>v+1);onChanged?.();}}/>
      {[content,target].every(c=>c.family==="photo"||c.family==="raw")&&<BurstAssessment left={content.id} right={target.id} revision={review?.revision} onChanged={()=>{setRefresh(v=>v+1);onChanged?.();}}/>}
      <section className="review-relationship"><h2>São versões da mesma captura?</h2><p>{relation ? relationLabels[relation] : "Compare os detalhes antes de vincular. Fotos de um burst continuam sendo capturas diferentes."}</p>
        <div className="global-actions"><button disabled={busy || !review} aria-pressed={relation === "linked"} onClick={() => relate("linked")}>Vincular como versões</button><button disabled={busy || !review} aria-pressed={relation === "separate"} onClick={() => relate("separate")}>São capturas diferentes</button><button disabled={busy || !review || !relation} onClick={() => relate("unreviewed")}>Reconsiderar relação</button></div>
        {feedback}
      </section>
    </MediaComparison>}
  </section>;
}
