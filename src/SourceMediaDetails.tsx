import { useEffect, useState } from "react";
import { FileImage, Film, LoaderCircle } from "lucide-react";
import { globalApi, globalMediaUrl, type GlobalContent, type MetadataField, type PreparedPreview } from "./globalApi";
import { formatCaptureDate, formatDate } from "./format";
import MetadataEditor from "./MetadataEditor";

export const mediaLabels: Record<string, string> = {
  decoded: "Imagem lida", sample_decoded: "Primeiro quadro conferido", structure_read: "Estrutura lida",
  invalid: "Mídia com problema", unsupported: "Suporte limitado", unknown: "Precisa conferir",
};

export function ContentThumbnail({ content }: { content: GlobalContent }) {
  const [failed, setFailed] = useState(false);
  useEffect(() => setFailed(false), [content.id, content.previewState]);
  return <span className="global-thumbnail" aria-hidden="true">
    {content.previewState === "ready" && !failed
      ? <img loading="lazy" alt="" src={globalMediaUrl("thumbnail", content.id)} onError={() => setFailed(true)} />
      : content.family === "video" ? <Film /> : <FileImage />}
  </span>;
}

export function fieldValue(field: MetadataField) {
  if (field.key === "capturedAt" && typeof field.value === "string") {
    return field.estimated ? formatDate(field.value) : formatCaptureDate(field.value);
  }
  if (field.key === "latitude" || field.key === "longitude") return Number(field.value).toLocaleString("pt-BR", { maximumFractionDigits: 6 });
  const number = Number(field.value);
  const decimal = (value: number) => value.toLocaleString("pt-BR", { maximumFractionDigits: 3 });
  if (Number.isFinite(number)) {
    if (field.key === "duration") return `${decimal(number)} s`;
    if (field.key === "width" || field.key === "height") return `${number.toLocaleString("pt-BR")} px`;
    if (field.key === "aperture") return `f/${decimal(number)}`;
    if (field.key === "focalLength") return `${decimal(number)} mm`;
    if (field.key === "altitude") return `${decimal(number)} m`;
    if (field.key === "exposure" && number > 0) return number < 1 && Math.abs(1 / number - Math.round(1 / number)) < 0.05 ? `1/${Math.round(1 / number)} s` : `${decimal(number)} s`;
    if (field.key === "bitrate" && number > 0) return `${decimal(number / 1000)} kb/s`;
  }
  if (field.key === "frameRate") {
    const [top, bottom] = String(field.value).split("/").map(Number);
    if (Number.isFinite(top / bottom) && bottom > 0) return `${decimal(top / bottom)} fps`;
  }
  return String(field.value);
}

export function useSourcePreview(content: GlobalContent) {
  const [prepared, setPrepared] = useState<PreparedPreview>();
  const [error, setError] = useState("");
  const [playbackError, setPlaybackError] = useState(false);
  const [retry, setRetry] = useState(0);
  useEffect(() => {
    let live = true;
    let ticket: string | undefined;
    let timer: ReturnType<typeof setTimeout>;
    setPrepared(undefined); setError(""); setPlaybackError(false);
    const release = (value: string) => { void globalApi.release(value).catch(() => {}); };
    const prepare = () => globalApi.prepare(content.id).then(next => {
      if (!live) { if (next.ticket) release(next.ticket); return; }
      ticket = next.ticket; setPrepared(next);
    }).catch(e => { if (live) { if (String(e).includes("PREVIEW_BUSY")) timer = setTimeout(() => void prepare(), 500); else setError(String(e)); } });
    void prepare();
    return () => { live = false; clearTimeout(timer); if (ticket) release(ticket); };
  }, [content.id, retry]);

  return { prepared, error, playbackError, setPlaybackError, retry: () => setRetry(v => v + 1) };
}

export default function SourceMediaDetails({ content, compact = false }: { content: GlobalContent; compact?: boolean }) {
  const [editing,setEditing]=useState(false);
  useEffect(()=>setEditing(false),[content.id]);
  const { prepared, error, playbackError, setPlaybackError, retry } = useSourcePreview(content);
  const report = prepared?.inspection;
  return <section className="source-media-details" aria-label="Prévia e metadados">
    {!prepared && !error && <p role="status"><LoaderCircle className="spin" /> Conferindo a fonte e preparando a mídia…</p>}
    {error && <div role="alert"><p>{error}</p><button onClick={retry}>Tentar abrir novamente</button></div>}
    {prepared && <>
      <span className={`global-pill media-${report!.state}`}>{mediaLabels[report!.state] || "Avaliação desconhecida"}</span>
      {prepared.kind === "image" && !playbackError && <img className="global-media-preview" src={globalMediaUrl("preview", content.id)} alt={`Prévia de ${content.filename}`} onError={() => setPlaybackError(true)} />}
      {prepared.kind === "video" && prepared.ticket && <video className="global-media-preview" aria-label={`Reproduzir ${content.filename}`} controls preload="metadata" src={globalMediaUrl("video", prepared.ticket)} poster={globalMediaUrl("thumbnail", content.id)} onError={() => setPlaybackError(true)} />}
      {prepared.sourceName && <p className="global-muted">Fonte usada para a prévia: {prepared.sourceName}</p>}
      {prepared.unavailableReason && <p className="source-media-warning" role="status">{prepared.unavailableReason}</p>}
      {playbackError && <p className="source-media-warning" role="status">Este visualizador não conseguiu exibir a mídia. Isso não altera a conferência registrada.<button onClick={retry}>Tentar abrir novamente</button></p>}
      <p className="global-muted">{report!.validationDetail}</p>
      {report!.metadataState !== "extracted" && <p className="source-media-warning">A extração de metadados não foi concluída. As informações disponíveis permanecem abaixo.</p>}
      <details open={!compact} className="source-metadata-origin"><summary>Metadados e leitura da fonte</summary>
      <dl className="source-metadata">
        {report!.fields.map(field => <div key={field.key}><dt>{field.label}{field.estimated && <span className="global-pill">Estimativa</span>}</dt><dd>{fieldValue(field)}</dd></div>)}
      </dl>
      {report!.warnings.length > 0 && <details className="source-media-warnings"><summary>{report!.warnings.length} aviso(s) de leitura</summary><ul>{report!.warnings.map((warning, i) => <li key={i}>{warning}</li>)}</ul></details>}
      <details className="source-metadata-origin"><summary>Origem das informações</summary>
        <p className="global-muted">Leitura registrada em {formatDate(report!.metadataReadAt || report!.inspectedAt)}. Os arquivos originais permanecem intactos.</p>
        <dl>{report!.fields.map(field => <div key={field.key}><dt>{field.label}</dt><dd>{field.source}</dd></div>)}</dl>
        <p className="global-muted">Validação: {report!.validationTool}</p>
        {report!.tools.map(tool => <p key={tool.key}>{tool.label}: {String(tool.value)}</p>)}
      </details>
      </details>
      <details onToggle={e=>setEditing(e.currentTarget.open)}><summary>Corrigir data ou GPS no catálogo</summary>{editing&&<MetadataEditor contentId={content.id} fields={report!.fields} onChanged={retry}/>}</details>
    </>}
  </section>;
}
