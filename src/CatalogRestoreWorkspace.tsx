import {useEffect,useState} from "react";
import {api} from "./api";
import {globalApi,type CatalogRestore} from "./globalApi";
import {formatDate} from "./format";
import ModalFrame from "./ModalFrame";

export default function CatalogRestoreWorkspace(){
  const [path,setPath]=useState(""),[plan,setPlan]=useState<CatalogRestore>();
  const [busy,setBusy]=useState(false),[error,setError]=useState(""),[approved,setApproved]=useState(false);
  const [damaged,setDamaged]=useState(false);
  useEffect(()=>{let live=true;globalApi.pendingCatalogRestore().then(p=>{if(live&&p)setPlan(p);}).catch(e=>{if(live&&"__TAURI_INTERNALS__" in window){setError(String(e));setDamaged(true);}});return()=>{live=false;};},[]);
  const act=async(work:()=>Promise<unknown>)=>{if(busy)return;setBusy(true);setError("");try{await work();}catch(e){setError(String(e));}finally{setBusy(false);}};
  return <section className="protection-card" aria-label="Restaurar organização do catálogo"><h3>Restaurar organização e decisões</h3>
    <p>Escolha uma versão anterior do catálogo ou um pacote salvo em outro disco. Prepare e confira o resumo antes de aprovar. Fotos e vídeos não são alterados por esta restauração.</p>
    {error&&<p className="source-media-warning" role="alert">{error}</p>}
    {damaged&&<button disabled={busy} onClick={()=>void act(async()=>{await globalApi.cancelCatalogRestore();setDamaged(false);})}>Descartar preparação pendente</button>}
    <form className="global-registration" onSubmit={e=>{e.preventDefault();void act(async()=>{setPlan(undefined);setApproved(false);setPlan(await globalApi.prepareCatalogRestore(path));});}}>
      <label>Pacote para restaurar<input required value={path} disabled={busy||plan?.pendingRestart} onChange={e=>{setPath(e.target.value);setPlan(undefined);setApproved(false);}}/></label>
      <div className="global-actions"><button type="button" disabled={busy||plan?.pendingRestart} onClick={()=>void act(async()=>{const p=await api.chooseFolder();if(p){setPath(p);setPlan(undefined);setApproved(false);}})}>Escolher versão do catálogo</button><button disabled={busy||!path.trim()||plan?.pendingRestart}>Preparar restauração do catálogo</button></div>
    </form>
    {plan&&!plan.pendingRestart&&<div className="review-feedback"><p><strong>Backup de {formatDate(plan.backupDate)}</strong></p><p>{plan.contents} conteúdos · {plan.captures} capturas · {plan.decisions} decisões de preservação.</p>
      <p>Ao reabrir o Lumina, tags, álbuns e decisões voltarão a essa versão. O banco anterior será preservado; se estiver íntegro, também será criado um backup versionado. Planos pendentes e roteiros de exclusão precisarão de nova conferência; nenhuma tarefa de mídia será retomada automaticamente.</p>
      {plan.warning&&<p className="source-media-warning">{plan.warning}</p>}
      <label className="global-filter"><input type="checkbox" checked={approved} disabled={busy} onChange={e=>setApproved(e.target.checked)}/>Conferi esta versão e quero usá-la na próxima abertura.</label>
      <button disabled={busy||!approved} onClick={()=>void act(async()=>setPlan(await globalApi.approveCatalogRestore(plan.id)))}>Aprovar restauração na próxima abertura</button>
    </div>}
    {plan?.pendingRestart&&<ModalFrame label="Restauração pronta para aplicar" onClose={()=>{}} className="desktop-exit-overlay"><div><h2>Restauração pronta</h2><p>O catálogo atual foi preservado. Saia do Lumina e abra-o novamente para usar a versão de {formatDate(plan.backupDate)}.</p>{plan.rollback&&<p className="cleanup-path">Cópia de segurança: {plan.rollback}</p>}<button className="primary" disabled={busy} onClick={()=>void act(()=>globalApi.quitDesktop())}>Sair para aplicar a restauração</button><button disabled={busy} onClick={()=>void act(async()=>{await globalApi.cancelCatalogRestore();setPlan(undefined);setApproved(false);})}>Cancelar restauração e manter catálogo atual</button></div></ModalFrame>}
  </section>;
}
