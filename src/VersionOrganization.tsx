import {useEffect,useState} from "react";
import {globalApi,type GlobalContent,type LibraryOptions,type VersionOrganizationState,type VersionAssociation} from "./globalApi";
export default function VersionOrganization({content,options,revision,onChanged}:{content:GlobalContent;options:LibraryOptions;revision:number;onChanged:()=>void}){
 const [state,setState]=useState<VersionOrganizationState>(),[tag,setTag]=useState(""),[album,setAlbum]=useState("");
 const [busy,setBusy]=useState(false),[error,setError]=useState(""),[notice,setNotice]=useState(""),[refresh,setRefresh]=useState(0);
 useEffect(()=>{let live=true;setState(undefined);setError("");globalApi.versionOrganization(content.id).then(s=>{if(live)setState(s);}).catch(e=>{if(live)setError(String(e));});return()=>{live=false;};},[content.id,revision,refresh]);
 const edit=async(kind:"tag"|"album",id:number|string,mode:"include"|"exclude"|"inherit")=>{
  if(busy||!state)return;setBusy(true);setError("");setNotice("");
  try{await globalApi.editVersionOrganization({expectedRevision:state.revision,contentId:content.id,kind,mode,tagId:kind==="tag"?Number(id):undefined,albumId:kind==="album"?String(id):undefined});setRefresh(v=>v+1);onChanged();setNotice("Organização desta versão salva. As outras versões mantêm suas próprias regras.");}
  catch(e){setError(String(e));}finally{setBusy(false);}
 };
 const row=<T extends number|string>(kind:"tag"|"album",item:VersionAssociation<T>,name:string)=><li key={item.id}><div><strong>{name}</strong><small>{item.exception===false?"Removida nesta versão":item.exception===true?"Incluída nesta versão": "Herdada da captura"}</small></div><div className="global-actions"><button disabled={busy} onClick={()=>void edit(kind,item.id,item.effective?"exclude":"include")}>{item.effective?"Remover desta versão":"Incluir nesta versão"}</button>{item.exception!=null&&<button disabled={busy} onClick={()=>void edit(kind,item.id,"inherit")}>Usar regra da captura</button>}</div></li>;
 return <section className="version-organization protection-card" aria-label={`Organização da versão ${content.filename}`}>
  <h3>Organização desta versão</h3><p>Tags e álbuns da captura são herdados. Aqui você pode abrir uma exceção para <strong>{content.filename}</strong>. Favoritos continuam compartilhados pela captura.</p>
  {error&&<p className="source-media-warning" role="alert">{error}<button onClick={()=>setRefresh(v=>v+1)}>Recarregar organização da versão</button></p>}{notice&&<p role="status">{notice}</p>}
  {!state&&!error&&<p role="status">Consultando organização desta versão…</p>}
  {state&&<><h4>Tags desta versão</h4>{state.tags.length?<ul aria-label="Associações de tags da versão">{state.tags.map(item=>row("tag",item,options.tags.find(t=>t.id===item.id)?.name||`Tag ${item.id}`))}</ul>:<p>Nenhuma tag associada a esta versão.</p>}
   <div className="global-actions"><label>Tag para esta versão<select value={tag} disabled={busy} onChange={e=>setTag(e.target.value)}><option value="">Escolha uma tag</option>{options.tags.map(t=><option key={t.id} value={t.id}>{t.name}</option>)}</select></label><button disabled={busy||!tag} onClick={()=>void edit("tag",Number(tag),"include")}>Adicionar tag a esta versão</button></div>
   <h4>Álbuns desta versão</h4>{state.albums.length?<ul aria-label="Associações de álbuns da versão">{state.albums.map(item=>row("album",item,options.albums.find(a=>a.id===item.id)?.name||"Álbum") )}</ul>:<p>Nenhum álbum manual associado a esta versão.</p>}
   <div className="global-actions"><label>Álbum para esta versão<select value={album} disabled={busy} onChange={e=>setAlbum(e.target.value)}><option value="">Escolha um álbum manual</option>{options.albums.filter(a=>!a.smart).map(a=><option key={a.id} value={a.id}>{a.name}</option>)}</select></label><button disabled={busy||!album} onClick={()=>void edit("album",album,"include")}>Adicionar esta versão ao álbum</button></div>
   <p className="global-muted">A busca encontra uma captura quando pelo menos uma versão preservada e centralizada atende aos filtros. Coleções por filtros seguem essa busca. As exceções acompanham esta versão ao vincular ou separar capturas.</p>
  </>}
 </section>;
}
