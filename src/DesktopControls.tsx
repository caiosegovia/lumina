import {version as appVersion} from "../package.json";
import {useEffect,useState} from "react";
import {globalApi,type DesktopStatus} from "./globalApi";
import ModalFrame from "./ModalFrame";

export default function DesktopControls(){
  const [status,setStatus]=useState<DesktopStatus|null>(null);
  const [error,setError]=useState("");
  const [busy,setBusy]=useState(false),[refresh,setRefresh]=useState(0);
  const [profile,setProfile]=useState("");
  useEffect(()=>{if(!status)return;let live=true;globalApi.workSettings().then(settings=>{if(live)setProfile(settings.resourceProfile);}).catch(e=>{if(live)setError(String(e));});return()=>{live=false;};},[!!status]);
  useEffect(()=>{
    let live=true;
    let timer:ReturnType<typeof setTimeout>;
    const load=async()=>{
      try{
        const next=await globalApi.desktopStatus();
        if(live){setStatus(next);if(next)timer=setTimeout(load,next.exiting?250:1000);}
      }catch(e){if(live){setError(String(e));timer=setTimeout(load,3000);}}
    };
    void load();
    return()=>{live=false;clearTimeout(timer);};
  },[refresh]);
  const act=async(work:()=>Promise<void>)=>{
    if(busy)return;
    setBusy(true);setError("");
    try{await work();setRefresh(v=>v+1);}catch(e){setError(String(e));}finally{setBusy(false);}
  };
  if(!status&&!error)return null;
  return <section className="desktop-controls" aria-label="Execução em segundo plano">
    {status&&<><span className="global-pill" aria-label="Versão do aplicativo">Lumina {appVersion}</span><span className={`global-pill ${status.working?"running":""}`}>{status.working?"Tarefa em andamento":"Sem tarefas em execução"}</span>
      <small>{status.trayAvailable?"Fechar a janela mantém o Lumina na bandeja.":"Bandeja indisponível; fechar a janela encerra o Lumina."}{status.sleepPrevented&&" Suspensão automática evitada durante a tarefa; a tela pode apagar."}</small>
      <div className="global-actions"><button disabled={busy||!status.trayAvailable||status.exiting} onClick={()=>void act(()=>globalApi.hideDesktop())}>Ocultar na bandeja</button><button disabled={busy||status.exiting} onClick={()=>void act(()=>globalApi.quitDesktop())}>Sair do Lumina</button></div>
      {profile&&<label>Processamento<select aria-label="Modo de processamento" disabled={busy||status.exiting} value={profile} onChange={e=>{const value=e.target.value;void act(async()=>setProfile((await globalApi.setWorkSettings(value)).resourceProfile));}}><option value="economy">Discreto</option><option value="balanced">Equilibrado</option><option value="performance">Intenso</option></select></label>}
    </>}
    {error&&<p role="alert">{error}</p>}
    {status?.exiting&&<ModalFrame label="Encerrando o Lumina" onClose={()=>{}} className="desktop-exit-overlay"><div><h2>Encerrando o Lumina</h2><p role="status">Guardando o andamento das tarefas antes de sair…</p><p>As tarefas pausadas poderão ser retomadas quando você abrir o aplicativo novamente.</p></div></ModalFrame>}
  </section>;
}
