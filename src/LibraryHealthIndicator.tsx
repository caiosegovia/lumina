import { useEffect, useState } from "react";
import { api } from "./api";
import type { LibraryHealth } from "./types";

export default function LibraryHealthIndicator({ revision, open }: {revision:string;open:()=>void}) {
  const [health, setHealth] = useState<LibraryHealth>();
  const [error, setError] = useState(false);
  const [retry, setRetry] = useState(0);
  useEffect(() => {
    let live = true;
    const load = async () => {
      try {const value = await api.libraryHealth(); if(live){setHealth(value);setError(false);}}
      catch {if(live){setHealth(undefined);setError(true);}}
    };
    void load();
    const timer = setInterval(load, 30_000);
    return () => {live=false;clearInterval(timer);};
  }, [revision, retry]);
  const label = error ? "Saúde indisponível · tentar novamente" : !health ? "Consultando saúde…" : health.overall === "healthy" ? "Biblioteca saudável" : health.overall === "attention" ? "Biblioteca requer atenção" : "Biblioteca com erro";
  return <button type="button" className={`library-health ${health?.overall || "unknown"}`} aria-label={label} title={health ? `Consultado em ${new Date(health.generatedAt).toLocaleString("pt-BR")}. Abrir detalhes de saúde.` : label} onClick={() => error ? setRetry(value=>value+1) : open()}><i className={`status-dot ${health?.overall || "unknown"}`} aria-hidden="true"/>{label}</button>;
}
