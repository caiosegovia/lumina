import {useEffect,useState} from "react";
import {globalApi,type CatalogPage,type DriveRun,type DriveRunItem} from "./globalApi";
import {formatBytes,formatDate} from "./format";
const states:Record<string,string>={building:"Preparando seleção",ready:"Pronto para conferir",running:"Enviando e conferindo",paused:"Pausado",interrupted:"Precisa retomar",incomplete:"Há pendências",completed:"Cópias remotas conferidas",stale:"Prepare uma nova seleção"};
export default function DriveWorkspace({sourceId}:{sourceId?:string}){
 const [runs,setRuns]=useState<DriveRun[]>([]),[selected,setSelected]=useState(""),[items,setItems]=useState<CatalogPage<DriveRunItem>>({items:[]}),[cursors,setCursors]=useState([0]);
 const [busy,setBusy]=useState(false),[error,setError]=useState(""),[refresh,setRefresh]=useState(0),[approved,setApproved]=useState(false);
 useEffect(()=>{let live=true;let timer:ReturnType<typeof setTimeout>;const load=async()=>{try{const next=await globalApi.driveRuns();if(live){setRuns(next);setSelected(id=>next.some(r=>r.id===id)?id:next[0]?.id||"");timer=setTimeout(load,next.some(r=>["running","building"].includes(r.state))?1000:5000);}}catch(e){if(live){setError(String(e));timer=setTimeout(load,5000);}}};void load();return()=>{live=false;clearTimeout(timer);};},[refresh]);
 const run=runs.find(r=>r.id===selected),snapshot=`${run?.state}:${run?.verified}:${run?.failed}:${run?.acknowledged}:${run?.items}`;
 useEffect(()=>{setApproved(false);setCursors([0]);},[selected]);
 useEffect(()=>{if(!selected)return;let live=true;globalApi.driveRunItems(selected,cursors.at(-1)!).then(next=>{if(live)setItems(next);}).catch(e=>{if(live)setError(String(e));});return()=>{live=false;};},[selected,cursors,snapshot,refresh]);
 const act=async(work:()=>Promise<unknown>)=>{if(busy)return;setBusy(true);setError("");try{await work();setRefresh(v=>v+1);}catch(e){setError(String(e));}finally{setBusy(false);}};
 const active=run&&["running","building"].includes(run.state);
 return <section className="drive-workspace" aria-label="Envio e conferência no Drive"><h4>Cópia de proteção das mídias</h4><p>A seleção inclui conteúdos preservados com cópia física registrada{sourceId?" na fonte escolhida":" em todo o acervo"}. Preparar não inicia o envio.</p>
  {error&&<p className="source-media-warning" role="alert">{error}</p>}
  <button className="primary" disabled={busy||!!active} onClick={()=>void act(async()=>{const id=await globalApi.createDriveRun(sourceId);setSelected(id);setApproved(false);})}>Preparar seleção para o Drive</button>
  {runs.length>0&&<label className="archive-plan-select">Seleções de envio<select value={selected} onChange={e=>setSelected(e.target.value)}>{runs.map(r=><option key={r.id} value={r.id}>{formatDate(r.createdAt)} · {states[r.state]||r.state}</option>)}</select></label>}
  {run&&<><div className="global-progress" role="status"><span className="global-pill">{states[run.state]||run.state}</span><span>{run.items} conteúdos · {formatBytes(run.bytes)} · {run.verified} cópias remotas conferidas</span>{run.lastError&&<p>{run.lastError}</p>}</div>
   <div className="archive-progress"><div><span className="verified" style={{width:`${run.bytes?Math.min(100,run.acknowledged/run.bytes*100):0}%`}}/><small>Bytes confirmados pelo Drive: {formatBytes(run.acknowledged)}</small></div><div><span className="verified" style={{width:`${run.items?run.verified/run.items*100:0}%`}}/><small>Arquivos com conteúdo conferido: {run.verified}/{run.items}</small></div></div>
   {run.state==="ready"&&run.items>0&&<label className="global-filter"><input type="checkbox" checked={approved} onChange={e=>setApproved(e.target.checked)}/>Revisei os conteúdos e autorizo enviar esta seleção ao Google Drive.</label>}
   <div className="global-actions">{active?<button disabled={busy} onClick={()=>void act(()=>globalApi.pause(run.id))}>Pausar envio ao Drive</button>:run.state==="ready"?<button className="primary" disabled={busy||!approved||run.items===0} onClick={()=>void act(()=>globalApi.startDriveRun(run.id,true))}>Aprovar e enviar ao Drive</button>:["paused","interrupted","incomplete"].includes(run.state)&&<button disabled={busy} onClick={()=>void act(()=>globalApi.startDriveRun(run.id,false))}>Retomar tarefa do Drive</button>}</div>
   {run.state==="ready"&&run.items===0&&<p>Não há conteúdos preservados com cópia física nesta seleção. Conclua primeiro a centralização na área Plano e cópia.</p>}
   <p className="global-muted">Bytes enviados não bastam para confirmar proteção. A conferência compara o SHA-256 informado pelo Drive ou lê o arquivo remoto por completo quando necessário. Esta tela não exclui arquivos das fontes.</p>
   <div className="archive-items">{items.items.map(item=><article key={item.id}><div><strong>{item.content.filename}</strong><span className="global-pill">{item.state==="verified"?"Cópia remota conferida":item.state==="failed"?"Precisa de intervenção":"A enviar ou conferir"}</span></div><p>{item.destination||"Destino será preparado após aprovação"}</p><small>{formatBytes(item.content.bytes)} · {formatBytes(item.acknowledged)} confirmados pelo Drive</small>{item.lastError&&<p className="source-media-warning">{item.lastError}</p>}</article>)}</div>
   <div className="global-pagination"><button disabled={cursors.length===1} onClick={()=>setCursors(v=>v.slice(0,-1))}>Itens anteriores do Drive</button><span>Página {cursors.length}</span><button disabled={items.next==null} onClick={()=>setCursors(v=>[...v,items.next!])}>Mais itens do Drive</button></div>
  </>}
 </section>;
}
