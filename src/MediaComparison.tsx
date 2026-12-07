import { useRef, useState, type ReactNode } from "react";
import VideoAnalysis from "./VideoAnalysis";
import ModalFrame from "./ModalFrame";
import { globalMediaUrl, type GlobalContent, type Preservation } from "./globalApi";
import { fieldValue, useSourcePreview } from "./SourceMediaDetails";
import { formatBytes } from "./format";

export const decisionLabels: Record<Preservation, string> = { preserve: "Preservar no acervo", exclude: "Não incluir no acervo", pending: "Pendente de decisão" };
export function DecisionButtons({ value, disabled, onChange }: { value?: Preservation; disabled: boolean; onChange: (value: Preservation) => void }) {
  return <div className="review-decisions" role="group" aria-label="Escolha de preservação">
    {(["preserve", "exclude", "pending"] as const).map(choice => <button key={choice} disabled={disabled || !value} aria-pressed={value === choice} onClick={() => onChange(choice)}>{value === choice && <span aria-hidden="true">✓ </span>}{decisionLabels[choice]}</button>)}
  </div>;
}

export default function MediaComparison({ left, right, decisions, busy, onDecision, onClose, children }: {
  left: GlobalContent; right: GlobalContent; decisions: [Preservation | undefined, Preservation | undefined]; busy: boolean;
  onDecision: (id: number, value: Preservation) => void; onClose: () => void; children: ReactNode;
}) {
  const a = useSourcePreview(left), b = useSourcePreview(right);
  const previews = [a, b];
  const videos = useRef<Array<HTMLVideoElement | null>>([]);
  const [zoom, setZoom] = useState(1);
  const [pan, setPan] = useState({ x: 0, y: 0 });
  const drag = useRef<{ x: number; y: number }>();
  const [duration, setDuration] = useState(0);
  const [time, setTime] = useState(0);
  const [playing, setPlaying] = useState(false);
  const [videoError, setVideoError] = useState("");
  const videoPair = left.family === "video" && right.family === "video";
  const imagePair = a.prepared?.kind === "image" && b.prepared?.kind === "image";
  const pause = () => { videos.current.forEach(v => v?.pause()); setPlaying(false); };
  const seek = (value: number) => { videos.current.forEach(v => { if (v && v.readyState >= 1) v.currentTime = value; }); setTime(value); };
  const play = async () => {
    if (playing) { pause(); return; }
    setVideoError("");
    if (time >= duration - .05) seek(0);
    try { await Promise.all(videos.current.map(v => { if (!v) throw Error("Aguarde a abertura dos dois vídeos."); return v.play(); })); setPlaying(true); }
    catch { pause(); setVideoError("Não foi possível iniciar os dois vídeos. Confira as prévias e tente novamente."); }
  };
  const clamp = (value: number) => Math.max(-(1 - 1 / zoom) / 2, Math.min((1 - 1 / zoom) / 2, value));
  return <ModalFrame label="Comparar versões" onClose={onClose} className="global-app review-backdrop">
    <section className="review-comparator">
      <header className="global-title"><div><h1>Comparar versões</h1><p>Compare o conteúdo e os atributos. Cada versão tem sua própria escolha de preservação.</p></div><button onClick={onClose}>Fechar comparação</button></header>
      {imagePair && <div className="review-tools"><label>Zoom sincronizado <input aria-label="Zoom sincronizado" type="range" min="1" max="4" step=".25" value={zoom} onChange={e => { setZoom(Number(e.target.value)); setPan({ x: 0, y: 0 }); }} /></label><span>{Math.round(zoom * 100)}% da prévia</span><button onClick={() => { setZoom(1); setPan({ x: 0, y: 0 }); }}>Ajustar à tela</button><small>Arraste uma imagem ou use as setas para mover as duas. Recortes podem exigir outra região para comparar.</small></div>}
      {videoPair && <div className="review-tools"><button disabled={!duration || previews.some(p => p.playbackError || p.prepared?.kind !== "video")} onClick={() => void play()}>{playing ? "Pausar os dois" : "Reproduzir os dois"}</button><label>Posição sincronizada<input aria-label="Posição sincronizada" type="range" min="0" max={duration || 1} step=".04" value={time} disabled={!duration} onChange={e => seek(Number(e.target.value))} /></label><span>{time.toFixed(1)} / {duration.toFixed(1)} s</span><small>Vídeos sem áudio nesta comparação. A reprodução conjunta usa o intervalo comum das durações.</small></div>}
      {videoError && <p role="status" className="source-media-warning">{videoError}</p>}
      <div className="review-pair">
        {[left, right].map((item, index) => {
          const preview = previews[index], report = preview.prepared?.inspection;
          return <section className="review-version" key={item.id} aria-label={`${index === 0 ? "Esquerda" : "Direita"}: ${item.filename}`}>
            <h2>{item.filename}</h2><p>{formatBytes(item.bytes)} · {item.copies} {item.copies === 1 ? "local" : "cópias idênticas"}</p>
            <div className="review-viewport" tabIndex={imagePair ? 0 : undefined} role={imagePair ? "group" : undefined} aria-label={imagePair ? `Mover prévia de ${item.filename}` : undefined}
              onKeyDown={e => { if (!imagePair || !["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"].includes(e.key)) return; e.preventDefault(); setPan(p => ({ x: clamp(p.x + (e.key === "ArrowLeft" ? .03 : e.key === "ArrowRight" ? -.03 : 0)), y: clamp(p.y + (e.key === "ArrowUp" ? .03 : e.key === "ArrowDown" ? -.03 : 0)) })); }}
              onPointerDown={e => { if (!imagePair) return; e.currentTarget.setPointerCapture(e.pointerId); drag.current = { x: e.clientX, y: e.clientY }; }}
              onPointerMove={e => { if (!drag.current || !imagePair) return; const box = e.currentTarget.getBoundingClientRect(); const dx = (e.clientX - drag.current.x) / box.width / zoom, dy = (e.clientY - drag.current.y) / box.height / zoom; drag.current = { x: e.clientX, y: e.clientY }; setPan(p => ({ x: clamp(p.x + dx), y: clamp(p.y + dy) })); }}
              onPointerUp={() => { drag.current = undefined; }} onPointerCancel={() => { drag.current = undefined; }}>
              {!preview.prepared && !preview.error && <p role="status">Preparando prévia…</p>}
              {preview.prepared?.kind === "image" && !preview.playbackError && <img draggable={false} alt={`Comparação de ${item.filename}`} src={globalMediaUrl("preview", item.id)} style={{ transform: `scale(${zoom}) translate(${pan.x * 100}%, ${pan.y * 100}%)` }} onError={() => preview.setPlaybackError(true)} />}
              {preview.prepared?.kind === "video" && preview.prepared.ticket && <video ref={element => { videos.current[index] = element; }} muted playsInline preload="auto" aria-label={`Comparação de ${item.filename}`} src={globalMediaUrl("video", preview.prepared.ticket)} controls={!videoPair}
                onLoadedMetadata={() => { const values = videos.current.map(v => v?.duration || 0); if (values.length === 2 && values.every(v => Number.isFinite(v) && v > 0)) setDuration(Math.min(...values)); }}
                onTimeUpdate={e => { if (!videoPair || index !== 0) return; const now = e.currentTarget.currentTime; setTime(Math.min(now, duration)); const peer = videos.current[1]; if (peer && peer.readyState >= 1 && Math.abs(peer.currentTime - now) > .15) peer.currentTime = now; if (duration && now >= duration) pause(); }}
                onEnded={pause} onError={() => { preview.setPlaybackError(true); pause(); }} />}
              {(preview.error || preview.prepared?.unavailableReason || preview.playbackError) && <p role="status">{preview.error || preview.prepared?.unavailableReason || "O visualizador não conseguiu exibir esta mídia; isso não prova corrupção."}<button onClick={preview.retry}>Tentar abrir novamente</button></p>}
            </div>
            <DecisionButtons value={decisions[index]} disabled={busy} onChange={value => onDecision(item.id, value)} />
            <dl className="source-metadata">{report?.fields.filter(f => ["width", "height", "capturedAt", "model", "software", "duration", "codec", "frameRate", "bitrate"].includes(f.key)).map(f => <div key={f.key}><dt>{f.label}{f.estimated ? " (estimativa)" : ""}</dt><dd>{fieldValue(f)}</dd></div>)}</dl>
          </section>;
        })}
      </div>
      {videoPair&&<VideoAnalysis key={`${left.id}:${right.id}`} pair={[left.id,right.id]}/>}
      {children}
    </section>
  </ModalFrame>;
}
