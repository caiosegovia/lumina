import {useEffect,useState} from "react";
import {globalApi,type CatalogMetadataState,type MetadataField} from "./globalApi";
import {formatDate} from "./format";
export default function MetadataEditor({contentId,fields,onChanged}:{contentId:number;fields:MetadataField[];onChanged:()=>void}){
  const [state,setState]=useState<CatalogMetadataState>(),[busy,setBusy]=useState(false),[error,setError]=useState(""),[message,setMessage]=useState("");
  const [date,setDate]=useState(()=>String(fields.find(f=>f.key==="capturedAt")?.value||""));
  const [lat,setLat]=useState(()=>String(fields.find(f=>f.key==="latitude")?.value??"")),[lon,setLon]=useState(()=>String(fields.find(f=>f.key==="longitude")?.value??""));
  useEffect(()=>{let live=true;globalApi.metadataState(contentId).then(next=>{if(live)setState(next);}).catch(e=>{if(live)setError(String(e));});return()=>{live=false;};},[contentId]);
  const save=async(field:"capturedAt"|"location"|"reconciled",value:unknown|null)=>{
    if(!state||busy)return;setBusy(true);setError("");setMessage("");
    try{setState(await globalApi.changeMetadata({expectedRevision:state.revision,contentId,field,value}));setMessage(value==null?"Ajuste removido. Voltamos às informações da fonte.":"Ajuste salvo no catálogo. O arquivo original permanece intacto.");onChanged();}
    catch(e){setError(String(e));try{setState(await globalApi.metadataState(contentId));}catch{/* Keep the original failure visible. */}}finally{setBusy(false);}
  };
  const takeoutDate=fields.find(f=>f.key==="takeoutCapturedAt"),takeoutLat=fields.find(f=>f.key==="takeoutLatitude"),takeoutLon=fields.find(f=>f.key==="takeoutLongitude");
  const latitude=Number(lat.replace(",",".")),longitude=Number(lon.replace(",","."));
  const locationValid=lat.trim()!==""&&lon.trim()!==""&&Number.isFinite(latitude)&&Number.isFinite(longitude)&&latitude>=-90&&latitude<=90&&longitude>=-180&&longitude<=180;
  return <section className="metadata-editor" aria-label="Ajustar data e localização"><p>Os ajustes valem para este conteúdo e suas cópias idênticas. Dados da câmera e do Takeout continuam preservados; outras versões da captura mantêm suas informações.</p>
    {error&&<p className="source-media-warning" role="alert">{error}</p>}{message&&<p role="status">{message}</p>}
    <form onSubmit={e=>{e.preventDefault();void save("capturedAt",date.trim());}}><label>Data e horário de captura<input value={date} onChange={e=>setDate(e.target.value)} placeholder="2024-02-03T12:00:00-03:00"/></label><p className="global-muted">Use ano-mês-diaThora:minuto:segundo. Acrescente o fuso quando conhecido; o Lumina não o inventará.</p><div className="global-actions"><button disabled={busy||!state||!date.trim()}>Salvar data no catálogo</button>{takeoutDate&&<button type="button" onClick={()=>setDate(String(takeoutDate.value))}>Usar data do Google Fotos no formulário</button>}{state?.overrides.some(o=>o.field==="capturedAt")&&<button type="button" disabled={busy} onClick={()=>void save("capturedAt",null)}>Restaurar data da fonte</button>}</div></form>
    <form onSubmit={e=>{e.preventDefault();void save("location",{latitude,longitude});}}><div className="global-actions"><label>Latitude do catálogo<input inputMode="decimal" value={lat} onChange={e=>setLat(e.target.value)}/></label><label>Longitude do catálogo<input inputMode="decimal" value={lon} onChange={e=>setLon(e.target.value)}/></label></div><div className="global-actions"><button disabled={busy||!state||!locationValid}>Salvar GPS no catálogo</button>{takeoutLat&&takeoutLon&&<button type="button" onClick={()=>{setLat(String(takeoutLat.value));setLon(String(takeoutLon.value));}}>Usar GPS do Google Fotos no formulário</button>}{state?.overrides.some(o=>o.field==="location")&&<button type="button" disabled={busy} onClick={()=>void save("location",null)}>Restaurar GPS da fonte</button>}</div></form>
    {state?.overrides.some(o=>o.field==="reconciled")&&<button disabled={busy} onClick={()=>void save("reconciled",null)}>Remover informações reunidas de outras versões</button>}
    {state&&state.history.length>0&&<details><summary>Histórico dos ajustes</summary>{state.history.map(event=><p key={event.id}>{event.field==="capturedAt"?"Data":event.field.startsWith("reconciled")?"Conciliação entre versões":"GPS"} · {formatDate(event.createdAt)} · {event.after==null?"Ajuste removido":event.field.startsWith("reconciled")?`${Object.keys(event.after as object).length} campo(s) reunido(s), com origem registrada`:JSON.stringify(event.after)}</p>)}</details>}
  </section>;
}
