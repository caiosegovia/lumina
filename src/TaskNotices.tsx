import {useEffect,useState} from "react";
import {globalApi,type TaskNoticeFeed} from "./globalApi";
import {formatDate} from "./format";
const names:Record<string,string>={inventory:"Análise da fonte",archive:"Plano e cópia física",drive:"Proteção no Drive",recovery:"Recuperação das mídias",cleanup:"Conferência para liberar espaço",discovery:"Busca de pastas",adoption:"Adoção do acervo",integrity:"Integridade do acervo",video:"Análise dos vídeos",catalog_backup:"Backup do catálogo"};
export default function TaskNotices(){
  const [feed,setFeed]=useState<TaskNoticeFeed>();const [before,setBefore]=useState(0),[refresh,setRefresh]=useState(0),[error,setError]=useState("");
  useEffect(()=>{let live=true,timer:ReturnType<typeof setTimeout>;const load=async()=>{try{const f=await globalApi.taskNotices(before);if(live){setFeed(f);timer=setTimeout(load,3000);}}catch(e){if(live){setError(String(e));timer=setTimeout(load,5000);}}};void load();return()=>{live=false;clearTimeout(timer);};},[before,refresh]);
  const mark=async()=>{if(!feed?.page.items.length)return;try{await globalApi.readTaskNotices(feed.page.items[0].id);setRefresh(v=>v+1);setError("");}catch(e){setError(String(e));}};
  if(!feed&&!error)return null;
  return <details className="task-notices"><summary>Avisos das tarefas{feed?` · ${feed.unread} não vistos`:""}</summary>
    <p>Resultados das etapas do catálogo. Abra a área correspondente para conferir os detalhes e resolver as pendências.</p>
    {error&&<p role="alert">{error}</p>}
    {feed&&<><button disabled={!feed.unread||!feed.page.items.length} onClick={()=>void mark()}>Marcar estes avisos e os anteriores como vistos</button>
      {feed.page.items.length===0&&<p>Nenhum aviso registrado.</p>}
      <ul>{feed.page.items.map(n=><li key={n.id}><strong>{names[n.kind]||"Tarefa"}</strong> · {n.state==="completed"?"Concluída":n.state==="ready"?"Pronta para sua aprovação":"Precisa da sua atenção"}{!n.readAt&&" · Novo"}<small>{formatDate(n.createdAt)}</small></li>)}</ul>
      <div className="global-actions"><button disabled={!before} onClick={()=>setBefore(0)}>Avisos recentes</button><button disabled={feed.page.next==null} onClick={()=>setBefore(feed.page.next!)}>Avisos anteriores</button></div></>}
  </details>;
}
