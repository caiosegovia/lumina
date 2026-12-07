import { api } from "./api";
import type { JobProgress } from "./types";

export function abortableDelay(milliseconds:number, signal:AbortSignal) {
  return new Promise<void>((resolve,reject)=>{
    if(signal.aborted){reject(new DOMException("Observação encerrada","AbortError"));return;}
    const abort=()=>{clearTimeout(timer);reject(new DOMException("Observação encerrada","AbortError"));};
    const timer=setTimeout(()=>{signal.removeEventListener("abort",abort);resolve();},milliseconds);
    signal.addEventListener("abort",abort,{once:true});
  });
}

export async function waitForJob(id:string, states:string[], signal:AbortSignal, update:(progress:JobProgress)=>void):Promise<JobProgress> {
  while(!signal.aborted){
    const progress=await api.jobProgress(id);
    if(signal.aborted)break;
    update(progress);
    if(states.includes(progress.state))return progress;
    await abortableDelay(250,signal);
  }
  throw new DOMException("Observação encerrada","AbortError");
}
