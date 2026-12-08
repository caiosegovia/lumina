import { lazy, Suspense, useEffect, useState } from "react";
import { globalApi, type BatchPreview, type CaptureDetail, type CaptureSummary, type CatalogPage, type GlobalContent, type OrganizationChange, type Preservation } from "./globalApi";
import SourceMediaDetails, { ContentThumbnail } from "./SourceMediaDetails";
import ContentReview from "./ContentReview";
import { decisionLabels } from "./MediaComparison";
import ModalFrame from "./ModalFrame";
const CurationQueue = lazy(() => import("./CurationQueue"));
import { formatBytes } from "./format";

function ContentPicker({ close, choose }: { close: () => void; choose: (content: GlobalContent) => void }) {
  const [page, setPage] = useState<CatalogPage<GlobalContent>>({ items: [] });
  const [cursors, setCursors] = useState([0]); const [error, setError] = useState("");
  useEffect(() => { let live = true; globalApi.contents(undefined, cursors.at(-1)!, false).then(next => { if (live) setPage(next); }).catch(e => { if (live) setError(String(e)); }); return () => { live = false; }; }, [cursors]);
  return <ModalFrame label="Escolher arquivo para comparar" onClose={close} className="global-app review-backdrop"><section className="review-comparator"><header className="global-title"><div><h1>Escolher arquivo para comparar</h1><p>Todas as fontes analisadas. A referência permanece aberta.</p></div><button onClick={close}>Cancelar escolha</button></header>{error && <p role="alert">{error}</p>}{page.items.map(item => <button key={item.id} className="global-content" onClick={() => choose(item)}><ContentThumbnail content={item} /><span className="global-content-name"><strong>{item.filename}</strong><small>{formatBytes(item.bytes)} · {item.copies} local(is)</small></span><span>Comparar</span></button>)}<div className="global-pagination"><button disabled={cursors.length === 1} onClick={() => setCursors(v => v.slice(0, -1))}>Arquivos anteriores</button><button disabled={page.next == null} onClick={() => setCursors(v => [...v, page.next!])}>Mais arquivos</button></div></section></ModalFrame>;
}

export default function CaptureWorkspace({ sourceId, revision, onChanged, initialContent }: { sourceId?: string; revision: string; onChanged: () => void; initialContent?: GlobalContent }) {
  const [page, setPage] = useState<CatalogPage<CaptureSummary>>({ items: [] });
  const [suggestions, setSuggestions] = useState(false);
  const [lane, setLane] = useState("all"), [cursors, setCursors] = useState([0]);
  const [selected, setSelected] = useState<Set<number>>(new Set());
  const [anchor, setAnchor] = useState<number>(); const [version, setVersion] = useState<GlobalContent>();
  const [capture, setCapture] = useState<CaptureDetail>();
  const [memberCursors, setMemberCursors] = useState([0]), [burstCursors, setBurstCursors] = useState([0]);
  const [target, setTarget] = useState<GlobalContent>(), [picking, setPicking] = useState(false);
  const [refresh, setRefresh] = useState(0), [loading, setLoading] = useState(false), [busy, setBusy] = useState(false);
  const [error, setError] = useState(""), [message, setMessage] = useState("");
  const [batch, setBatch] = useState<{ preview: BatchPreview; decision: Preservation; ids: number[] }>();
  const [burstConfirm, setBurstConfirm] = useState<{ preview: BatchPreview; ids: number[]; anchor: number }>();
  useEffect(() => { setCursors([0]); setSelected(new Set()); setAnchor(undefined); setCapture(undefined); setVersion(undefined); setTarget(undefined); setBatch(undefined); setBurstConfirm(undefined); }, [sourceId]);
  useEffect(()=>{if(initialContent){setAnchor(initialContent.id);setVersion(initialContent);setCapture(undefined);setTarget(undefined);setMemberCursors([0]);setBurstCursors([0]);}},[initialContent]);
  useEffect(() => {
    let live = true; setLoading(true);
    globalApi.captures(sourceId, cursors.at(-1)!, lane).then(next => { if (live) setPage(next); }).catch(e => { if (live) setError(String(e)); }).finally(() => { if (live) setLoading(false); });
    return () => { live = false; };
  }, [sourceId, cursors, lane, revision, refresh]);
  useEffect(() => {
    let live = true; if (anchor == null) return;
    globalApi.capture(anchor, memberCursors.at(-1)!, burstCursors.at(-1)!).then(next => {
      if (!live) return; setCapture(next);
      setVersion(current => current && next.members.items.some(c => c.id === current.id) ? next.members.items.find(c => c.id === current.id) : next.members.items.find(c => c.id === next.preferred) || next.members.items[0]);
    }).catch(e => { if (live) setError(String(e)); }); return () => { live = false; };
  }, [anchor, memberCursors, burstCursors, revision, refresh]);
  const changed = () => { setRefresh(v => v + 1); onChanged(); };
  const act = async (work: () => Promise<unknown>, done: string) => { if (busy) return; setBusy(true); setError(""); try { await work(); setMessage(done); changed(); } catch (e) { setError(String(e)); changed(); } finally { setBusy(false); } };
  const open = (item: CaptureSummary) => { setAnchor(item.preferred.id); setVersion(item.preferred); setCapture(undefined); setMemberCursors([0]); setBurstCursors([0]); setTarget(undefined); };
  const organize = (action: OrganizationChange["action"]) => { if (!capture || !version) return; void act(async () => { await globalApi.organize({ expectedRevision: capture.revision, contentId: version.id, action, captureIds: [] });if(action==="split"){setAnchor(version.id);setMemberCursors([0]);setBurstCursors([0]);} }, "Organização salva. Você pode consultar e desfazer a última ação no histórico."); };
  const preview = async (decision: Preservation) => { const ids = [...selected]; await act(async () => setBatch({ preview: await globalApi.batchPreview(ids), ids, decision }), "Confira o alcance da escolha antes de aplicar."); };
  return <section className="capture-workspace" aria-label="Revisão de capturas">
    <div className="review-lanes" role="group" aria-label="Modo de revisão"><button aria-pressed={suggestions} onClick={()=>setSuggestions(true)}>Sugestões e aprovação em lote</button><button aria-pressed={!suggestions} onClick={()=>setSuggestions(false)}>Todas as capturas e escolhas manuais</button></div>
    {!suggestions && <>
    <div className="review-lanes" role="group" aria-label="Filtrar capturas">{[["all", "Todas"], ["pending", "Pendentes"], ["copies", "Cópias idênticas"], ["versions", "Várias versões"], ["bursts", "Bursts"]].map(([value, label]) => <button key={value} aria-pressed={lane === value} onClick={() => { setLane(value); setCursors([0]); setSelected(new Set()); }}>{label}</button>)}</div>
    <p className="global-muted">Cada linha é uma captura, com acesso às versões e a todos os locais. Um burst reúne capturas diferentes, preservadas individualmente.</p>
    {error && <div className="source-media-warning" role="alert"><p>{error.replace("GROUP_CONFLICT: ", "")}</p><button onClick={() => { setError(""); changed(); }}>Atualizar resultados</button></div>}{message && <p role="status" className="review-feedback">{message}</p>}
    {selected.size > 0 && <div className="capture-batchbar"><strong>{selected.size} captura(s) selecionada(s)</strong><div className="global-actions"><button disabled={busy} onClick={() => void preview("preserve")}>Preservar todas as versões</button><button disabled={busy} onClick={() => void preview("exclude")}>Não incluir todas as versões</button><button disabled={busy} onClick={() => void preview("pending")}>Deixar todas pendentes</button><button disabled={busy || selected.size < 2} onClick={() => void act(async () => { const ids = [...selected]; const value = await globalApi.batchPreview(ids); setBurstConfirm({ preview: value, ids, anchor: page.items.find(c => c.id === ids[0])!.preferred.id }); }, "Confira as capturas do burst antes de confirmar.")}>Agrupar como burst</button><button onClick={() => setSelected(new Set())}>Limpar seleção</button></div></div>}
    </>}
    <div className="global-comparison">
      {suggestions ? <Suspense fallback={<p role="status">Carregando sugestões…</p>}><CurationQueue sourceId={sourceId} revision={`${revision}-${refresh}`} onChanged={changed} onOpen={content=>{setAnchor(content.id);setVersion(content);setCapture(undefined);setMemberCursors([0]);setBurstCursors([0]);setTarget(undefined);}}/></Suspense> : <section aria-label="Lista de capturas" aria-busy={loading}>
        <label className="global-filter"><input type="checkbox" checked={page.items.length > 0 && page.items.every(c => selected.has(c.id))} disabled={!page.items.length} onChange={e => setSelected(e.target.checked ? new Set(page.items.map(c => c.id)) : new Set())} />Selecionar capturas desta página</label>
        {page.items.map(item => <article className="capture-row" key={item.id}><input type="checkbox" aria-label={`Selecionar captura ${item.preferred.filename}`} checked={selected.has(item.id)} onChange={e => setSelected(previous => { const next = new Set(previous); if (e.target.checked) next.add(item.id); else next.delete(item.id); return next; })} /><button className={`global-content ${capture?.id === item.id ? "selected" : ""}`} aria-pressed={capture?.id === item.id} onClick={() => open(item)}><ContentThumbnail content={item.preferred} /><span className="global-content-name"><strong>{item.preferred.filename}</strong><small>{item.versions} versão(ões) · {item.copies} local(is)</small><span className="global-pill">{item.pending ? `${item.pending} versão(ões) pendente(s)` : item.preserved ? "Com preservação definida" : "Não incluir no acervo"}</span>{item.burst && <span className="global-pill">Burst</span>}</span><span>Abrir</span></button></article>)}
        {page.items.length === 0 && <p className="global-empty">{loading ? "Consultando capturas…" : "Nenhuma captura nesta fila das fontes analisadas."}</p>}
        <div className="global-pagination"><button disabled={cursors.length === 1 || loading} onClick={() => { setCursors(v => v.slice(0, -1)); setSelected(new Set()); }}>Capturas anteriores</button><span>Página {cursors.length}</span><button disabled={page.next == null || loading} onClick={() => { setCursors(v => [...v, page.next!]); setSelected(new Set()); }}>Mais capturas</button></div>
      </section>}
      <section className="global-detail" aria-label="Detalhe da captura">
        {!version ? <p className="global-empty">Abra uma captura para conferir as versões. Use a seleção para preparar escolhas em lote.</p> : <>
          <h2>{version.filename}</h2>
          {capture && <><div className="capture-versions" role="group" aria-label="Versões desta captura">{capture.members.items.map(item => <button key={item.id} aria-pressed={version.id === item.id} onClick={() => { setVersion(item); setTarget(undefined); }}><ContentThumbnail content={item} /><span><strong>{item.filename}</strong><small>{formatBytes(item.bytes)} · {item.copies} local(is)</small><span className="global-pill">{capture.preferred === item.id ? "Capa da captura" : "Outra versão"}</span><small>{decisionLabels[item.decision || "pending"]}</small></span></button>)}</div>
            {(capture.members.next != null || memberCursors.length > 1) && <div className="global-actions"><button disabled={memberCursors.length === 1} onClick={() => setMemberCursors(v => v.slice(0, -1))}>Versões anteriores</button><button disabled={capture.members.next == null} onClick={() => setMemberCursors(v => [...v, capture.members.next!])}>Mais versões</button></div>}
            <div className="global-actions"><button disabled={busy || capture.preferred === version.id} onClick={() => organize("cover")}>Usar esta versão como capa</button><button disabled={busy || (capture.members.items.length === 1 && !capture.members.next)} onClick={() => organize("split")}>Separar como outra captura</button></div>
            {capture.legacyConflicts > 0 && <p className="source-media-warning">Há vínculos antigos em conflito com separações manuais. Confira as relações antes de agrupar.</p>}
            {capture.burst && <details className="capture-burst"><summary>Burst · capturas preservadas individualmente</summary><p>A capa representa a sequência; as demais capturas continuam no acervo.</p>{capture.burst.captures.items.map(item => <button key={item.id} className="global-content" onClick={() => open(item)}><ContentThumbnail content={item.preferred} /><span>{item.preferred.filename}</span><span className="global-pill">{item.id === capture.burst!.preferred ? "Capa do burst" : "Outra captura"}</span></button>)}<div className="global-actions"><button disabled={burstCursors.length === 1} onClick={() => setBurstCursors(v => v.slice(0, -1))}>Capturas anteriores do burst</button><button disabled={capture.burst.captures.next == null} onClick={() => setBurstCursors(v => [...v, capture.burst!.captures.next!])}>Mais capturas do burst</button><button disabled={busy || capture.burst.preferred === capture.id} onClick={() => organize("burst_cover")}>Usar esta captura como capa do burst</button><button disabled={busy} onClick={() => organize("dissolve_burst")}>Desagrupar burst</button></div></details>}
          </>}
          {!target && <SourceMediaDetails key={`preview-${version.id}`} content={version} compact />}
          <ContentReview key={version.id} content={version} target={target} choosing={false} onChoose={() => setPicking(true)} onCompared={setTarget} onCloseComparison={() => setTarget(undefined)} onChanged={changed} externalRevision={capture?.revision} />
        </>}
      </section>
    </div>
    {picking && <ContentPicker close={() => setPicking(false)} choose={item => { if (item.id === version?.id) { setError("Escolha outro conteúdo para comparar."); return; } setTarget(item); setPicking(false); }} />}
    {batch && <ModalFrame label="Confirmar escolha em lote" onClose={() => { if (!busy) setBatch(undefined); }} className="global-app review-backdrop"><section className="review-comparator"><h1>Confirmar escolha em lote</h1><p><strong>{decisionLabels[batch.decision]}</strong> em {batch.preview.contents} versões de {batch.preview.captures} capturas, somando {formatBytes(batch.preview.bytes)} de conteúdo único.</p><p>{batch.preview.previouslyPreserved} versão(ões) já estavam marcadas para preservar; {batch.preview.previouslyExcluded} para não incluir. A escolha será aplicada a todas as versões destas capturas.</p><ul>{batch.preview.examples.map((name, index) => <li key={index}>{name}</li>)}</ul><div className="global-actions"><button disabled={busy} onClick={() => void act(async () => { await globalApi.batchChange(batch.preview.revision, batch.ids, batch.decision); setBatch(undefined); setSelected(new Set()); }, "Escolha em lote salva. O histórico permite desfazer o lote inteiro.")}>Aplicar escolha às versões</button><button disabled={busy} onClick={() => setBatch(undefined)}>Voltar à revisão</button></div>{error && <p role="alert">{error}</p>}</section></ModalFrame>}
    {burstConfirm && <ModalFrame label="Confirmar burst" onClose={() => { if (!busy) setBurstConfirm(undefined); }} className="global-app review-backdrop"><section className="review-comparator"><h1>Confirmar burst</h1><p>Agrupar {burstConfirm.preview.captures} capturas como uma sequência e preservar cada captura. As escolhas existentes sobre versões continuam disponíveis na revisão.</p><ul>{burstConfirm.preview.examples.map((name, i) => <li key={i}>{name}</li>)}</ul><div className="global-actions"><button disabled={busy} onClick={() => void act(async () => { await globalApi.organize({ expectedRevision: burstConfirm.preview.revision, contentId: burstConfirm.anchor, captureIds: burstConfirm.ids, action: "burst" }); setBurstConfirm(undefined); setSelected(new Set()); }, "Burst salvo. Todas as capturas continuam separadas, com preservação definida.")}>Agrupar e preservar capturas</button><button disabled={busy} onClick={() => setBurstConfirm(undefined)}>Voltar à seleção</button></div>{error && <p role="alert">{error}</p>}</section></ModalFrame>}
  </section>;
}
