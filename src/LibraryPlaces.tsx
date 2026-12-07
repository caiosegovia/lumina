import { useEffect, useId, useState } from "react";
import { globalApi, type GeoBounds, type LibraryGeography, type LibraryFilter } from "./globalApi";
import { worldLand } from "./worldLand";

const world: GeoBounds = { south: -90, north: 90, west: -180, east: 180 };
type Region = LibraryGeography["clusters"][number];
function viewport(lat: number, lon: number, height: number, width: number): GeoBounds {
  const h = Math.min(180, Math.max(.002, height)), w = Math.min(360, Math.max(.004, width));
  const south = Math.min(90 - h, Math.max(-90, lat - h / 2));
  const west = Math.min(180 - w, Math.max(-180, lon - w / 2));
  return { south, north: south + h, west, east: west + w };
}

export default function LibraryPlaces({ sourceId, revision, onFilter }: {
  sourceId?: string; revision: string; onFilter: (filter: LibraryFilter) => void;
}) {
  const [bounds, setBounds] = useState<GeoBounds>(world);
  const [data, setData] = useState<LibraryGeography>();
  const [selected, setSelected] = useState<Region>();
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(true), [retry, setRetry] = useState(0);
  const helpId = useId();
  useEffect(() => { setBounds(world); setSelected(undefined); }, [sourceId]);
  useEffect(() => { setSelected(undefined); }, [revision]);
  useEffect(() => {
    let live = true;
    setLoading(true); setData(undefined); setError("");
    globalApi.libraryGeography(bounds, sourceId)
      .then(value => { if (live) setData(value); })
      .catch(reason => { if (live) setError(String(reason)); })
      .finally(() => { if (live) setLoading(false); });
    return () => { live = false; };
  }, [bounds, sourceId, revision, retry]);
  const width = bounds.east - bounds.west, height = bounds.north - bounds.south, scale = width / 360;
  const move = (latitude: number, longitude: number) => {
    setSelected(undefined);
    setBounds(viewport((bounds.north + bounds.south) / 2 + latitude * height,
      (bounds.east + bounds.west) / 2 + longitude * width, height, width));
  };
  const zoom = (factor: number) => {
    setSelected(undefined);
    setBounds(viewport((bounds.north + bounds.south) / 2,
      (bounds.east + bounds.west) / 2, height * factor, width * factor));
  };
  const choose = (region: Region) => {
    setSelected(region);
    setBounds(viewport(region.latitude, region.longitude,
      Math.min(height, Math.max(2.5, (region.bounds.north - region.bounds.south) * 1.25)),
      Math.min(width, Math.max(5, (region.bounds.east - region.bounds.west) * 1.25))));
  };
  const apply = (area: GeoBounds, from?: string, through?: string) => {
    if (!loading && data && !error) onFilter({ text: "", favorites: false, hasGps: true, bounds: area, from, through });
  };
  return <section className="library-places" aria-label="Lugares do acervo" aria-busy={loading}>
    <h2>Lugares e períodos</h2>
    {loading && <p role="status">Consultando os lugares do acervo…</p>}
    {data && <p>Acervo centralizado{sourceId ? " desta fonte" : ""}: {data.located} captura(s) com GPS e {data.unlocated} sem GPS.</p>}
    <p id={helpId}>Amplie e mova o mapa com os controles ou com as setas quando ele estiver em foco. A lista de regiões oferece os mesmos pontos por teclado.</p>
    <div className="global-actions" role="group" aria-label="Navegar no mapa">
      <button disabled={width <= .004} onClick={() => zoom(.5)}>Ampliar mapa</button>
      <button disabled={width >= 360} onClick={() => zoom(2)}>Reduzir mapa</button>
      <button disabled={bounds.north >= 90} onClick={() => move(.25, 0)}>Mover para o norte</button>
      <button disabled={bounds.south <= -90} onClick={() => move(-.25, 0)}>Mover para o sul</button>
      <button disabled={bounds.west <= -180} onClick={() => move(0, -.25)}>Mover para o oeste</button>
      <button disabled={bounds.east >= 180} onClick={() => move(0, .25)}>Mover para o leste</button>
      <button onClick={() => { setBounds(world); setSelected(undefined); }}>Mapa completo</button>
      <button disabled={loading || !data?.clusters.length} onClick={() => apply(bounds)}>Ver capturas da área visível</button>
    </div>
    {error && <div role="alert"><p>Não foi possível consultar os lugares: {error}</p><button onClick={() => setRetry(value => value + 1)}>Tentar carregar lugares novamente</button></div>}
    <svg role="img" tabIndex={0} aria-describedby={helpId}
      aria-label="Mapa das capturas com GPS; use a lista de regiões para selecionar"
      viewBox={[(bounds.west + 180) * 2, (90 - bounds.north) * 2, width * 2, height * 2].join(" ")}
      onKeyDown={event => {
        const offsets: Record<string, [number, number]> = { ArrowUp: [.25, 0], ArrowDown: [-.25, 0], ArrowLeft: [0, -.25], ArrowRight: [0, .25] };
        if (offsets[event.key]) { event.preventDefault(); move(...offsets[event.key]); }
      }}>
      <rect x="0" y="0" width="720" height="360" className="map-water" />
      <path d={worldLand} className="map-land" />
      {[-120, -60, 0, 60, 120].map(x => <path key={"v" + x} d={"M" + (x + 180) * 2 + " 0V360"} className="map-grid" />)}
      {[-60, -30, 0, 30, 60].map(y => <path key={"h" + y} d={"M0 " + (90 - y) * 2 + "H720"} className="map-grid" />)}
      {data?.clusters.map((region, index) => <g key={index} onClick={() => choose(region)} className="map-point">
        <title>{region.label}: {region.captures} captura(s), {region.latitude.toFixed(4)}, {region.longitude.toFixed(4)}</title>
        <circle cx={(region.longitude + 180) * 2} cy={(90 - region.latitude) * 2} r={Math.max(4, Math.min(12, 3 + Math.log2(region.captures + 1))) * scale} />
      </g>)}
    </svg>
    <p className="global-muted">Mapa local: Natural Earth, domínio público. Os pontos usam os metadados do catálogo; não há envio de localização para serviços de mapas. A posição vem da versão principal preservada de cada captura.</p>
    {data && data.located === 0 && <p role="status">Nenhuma captura centralizada com GPS neste contexto. Você pode corrigir ou reunir a localização entre versões na revisão.</p>}
    {data && data.located > 0 && !data.clusters.length && <p role="status">Nenhuma captura com GPS nesta área. Reduza o mapa ou volte ao mapa completo.</p>}
    {selected && !loading && data && !error && <div className="review-feedback">
      <strong>{selected.label}</strong><p>{selected.captures} captura(s) · {selected.latitude.toFixed(5)}, {selected.longitude.toFixed(5)}</p>
      <button onClick={() => apply(selected.bounds)}>Ver capturas desta região</button>
    </div>}
    <div className="place-regions" role="group" aria-label="Regiões no mapa">
      {data?.clusters.map((region, index) => <button key={index} onClick={() => choose(region)}>
        {region.label}<small>{region.captures} captura(s) · {region.latitude.toFixed(3)}, {region.longitude.toFixed(3)}</small>
      </button>)}
    </div>
    <details><summary>Explorar períodos nesta área</summary>
      <p>Até 120 meses mais recentes com GPS nesta área, para reencontrar viagens e eventos. Nenhuma viagem é criada automaticamente. Escolher uma região ou período inicia uma busca na Biblioteca.</p>
      {data && !data.periods.length && <p>Não há períodos com data e GPS disponíveis nesta área.</p>}
      <div className="place-regions">{data?.periods.map(period => <button key={period.month} onClick={() => {
        const [year, month] = period.month.split("-").map(Number);
        const last = new Date(Date.UTC(year, month, 0)).getUTCDate();
        apply(bounds, period.month + "-01", period.month + "-" + last);
      }}>{period.month}{period.places ? " · " + period.places : ""}<small>{period.captures} captura(s)</small></button>)}</div>
    </details>
  </section>;
}
