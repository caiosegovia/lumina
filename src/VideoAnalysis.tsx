import {useEffect,useState} from "react";
import {globalApi,type VideoJob,type VideoReport} from "./globalApi";
const states:Record<string,string>={running:"Analisando vídeos",completed:"Análise concluída",paused:"Análise pausada",interrupted:"Análise interrompida",incomplete:"Análise com pendências"};
const evidence:Record<string,string>={close:"Semelhante",different:"Diferença",uncertain:"Inconclusivo",absent:"Sem áudio"};
export default function VideoAnalysis({pair,sourceId}:{pair?:readonly[number,number];sourceId?:string}){
 const left=pair?.[0],right=pair?.[1];
 const [jobs,setJobs]=useState<VideoJob[]>([]),[report,setReport]=useState<VideoReport|null>(null);
 const [busy,setBusy]=useState(false),[error,setError]=useState(""),[refresh,setRefresh]=useState(0);
 useEffect(()=>{let live=true,timer:ReturnType<typeof setTimeout>;setReport(null);setJobs([]);setError("");
  const load=async()=>{try{
   const all=await globalApi.videoJobs();
   const result=left!=null&&right!=null?await globalApi.videoReport(left,right):null;
   if(live){setJobs(all);setReport(result);timer=setTimeout(load,all.some(j=>j.state==="running")?1000:5000);}
  }catch(e){if(live){setError(String(e));timer=setTimeout(load,5000);}}};void load();return()=>{live=false;clearTimeout(timer);};
 },[left,right,sourceId,refresh]);
 const visible=jobs.filter(j=>left!=null&&right!=null?(j.leftId===left&&j.rightId===right||j.leftId===right&&j.rightId===left):j.leftId==null&&(j.sourceId||undefined)===sourceId);
 const job=visible[0];
 const act=async(work:()=>Promise<unknown>)=>{if(busy)return;setBusy(true);setError("");try{await work();setRefresh(v=>v+1);}catch(e){setError(String(e));}finally{setBusy(false);}};
 return <section className="protection-card video-analysis" aria-label={pair?"Evidências temporais dos vídeos":"Análise dos vídeos das fontes"}>
  <h3>{pair?"Comparar imagem e áudio dos vídeos":"Encontrar possíveis versões de vídeos"}</h3>
  <p>Oito momentos distribuídos por vídeo e trechos de áudio ajudam a encontrar diferenças ou possíveis recompressões. A amostragem não confere o vídeo inteiro nem autoriza substituir versões.</p>
  {error&&<p role="alert" className="source-media-warning">{error}</p>}
  <div className="global-actions"><button disabled={busy||jobs.some(j=>j.state==="running")} onClick={()=>void act(()=>left!=null&&right!=null?globalApi.compareVideos(left,right):globalApi.indexVideos(sourceId))}>{pair?report?"Conferir análise dos dois vídeos":"Analisar os dois vídeos":"Analisar vídeos deste contexto"}</button></div>
  {job&&<article className="video-job"><p role="status">{states[job.state]||job.state} · {job.completed} de {job.items} vídeos · {job.samples} de {job.items*8} momentos{job.failed>0?` · ${job.failed} falha(s)`:""}</p>
   {job.lastError&&<p className="source-media-warning">{job.lastError}</p>}
   <div className="global-actions">{job.state==="running"&&<button disabled={busy} onClick={()=>void act(()=>globalApi.pause(job.id))}>Pausar análise de vídeos</button>}{["paused","interrupted","incomplete"].includes(job.state)&&<button disabled={busy} onClick={()=>void act(()=>globalApi.resumeVideos(job.id))}>Retomar análise de vídeos</button>}</div>
  </article>}
  {report&&<div className="video-evidence"><h4>{report.label}</h4><p>Durações: {report.leftDuration.toFixed(3)} s / {report.rightDuration.toFixed(3)} s.</p><ul>{report.reasons.map(reason=><li key={reason}>{reason}</li>)}</ul>
   <div className="video-evidence-table"><table><caption>Momentos amostrados</caption><thead><tr><th scope="col">Esquerda / direita</th><th scope="col">Imagem</th><th scope="col">Áudio</th></tr></thead><tbody>{report.observations.map((o,i)=><tr key={i}><th scope="row">{o.leftAt.toFixed(1)} / {o.rightAt.toFixed(1)} s</th><td>{evidence[o.visual]||o.visual}</td><td>{evidence[o.audio]||o.audio}</td></tr>)}</tbody></table></div>
   {report.cautions.map(reason=><p className="global-muted" key={reason}>{reason}</p>)}
  </div>}
  {!pair&&<p className="global-muted">A análise usa arquivos acessíveis nas fontes ou no acervo. Abra a revisão de um vídeo para consultar candidatos. Vídeos curtos, pouco detalhados ou com silêncio podem permanecer inconclusivos.</p>}
 </section>;
}
