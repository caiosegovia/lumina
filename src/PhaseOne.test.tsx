import { useState } from "react";
import { cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import App from "./App";
import { api } from "./api";
import ModalFrame from "./ModalFrame";
import LibraryHealthIndicator from "./LibraryHealthIndicator";
import ActivityCenter from "./ActivityCenter";
import { waitForJob } from "./jobObserver";
import type { DashboardStats, JobProgress, JobOverview } from "./types";

const library={id:"phase1",name:"Teste",masterPath:"D:\\Synthetic\\Master",backupPath:"E:\\Synthetic\\Replica",createdAt:"2026-01-01T00:00:00Z"};
const dashboard:DashboardStats={totalAssets:0,photos:0,videos:0,bytes:0,protected:0,pending:0,duplicateGroups:0,duplicateBytes:0,reclaimableBytes:0,errors:0,offlineSources:0,masterAvailableBytes:0,backupAvailableBytes:0,types:[],years:[],months:[],protection:[],cameras:[],formats:[],sources:[],insights:[],snapshotGeneratedAt:"2026-01-01T00:00:00Z",stale:false,timings:[]};
function configured() {
  vi.spyOn(api,"getLibrary").mockResolvedValue(library);
  vi.spyOn(api,"libraryStartupStatus").mockResolvedValue({state:"ready",issues:[]});
  vi.spyOn(api,"jobs").mockResolvedValue([]);
  vi.spyOn(api,"recoverableJobs").mockResolvedValue([]);
}
afterEach(()=>{cleanup();vi.restoreAllMocks();vi.useRealTimers();});

describe("recuperação e acessibilidade da fase 1",()=>{
  it("atualiza o acervo exibido após migrar e mantém falhas recuperáveis",async()=>{
    configured();const user=userEvent.setup();let current=library;
    vi.mocked(api.getLibrary).mockImplementation(async()=>current);
    vi.spyOn(api,"dashboard").mockResolvedValue(dashboard);
    vi.spyOn(window,"confirm").mockReturnValue(true);
    const migrate=vi.spyOn(api,"migrateMaster").mockImplementation(async newMaster=>{
      const oldMaster=current.masterPath;current={...current,masterPath:newMaster};
      return{id:"m",oldMaster,newMaster,state:"completed",processedItems:1,totalItems:1,processedBytes:1,totalBytes:1};
    });
    render(<App/>);await screen.findByText(/0 memórias/);
    await user.click(screen.getByRole("button",{name:"Proteção"}));
    const destination=await screen.findByLabelText("Novo destino do acervo");
    await user.clear(destination);await user.type(destination,"F:\\NovoAcervo");
    await user.click(screen.getByRole("button",{name:"Migrar com verificação"}));
    expect(await screen.findByText(/Migração concluída: 1 arquivos/)).toBeInTheDocument();
    expect(screen.getAllByText("F:\\NovoAcervo").length).toBeGreaterThan(0);expect(migrate).toHaveBeenCalledOnce();
  });
  it("mostra verificação como operação própria e não abre o assistente de importação",async()=>{
    const user=userEvent.setup(),open=vi.fn();
    vi.spyOn(api,"getLibrary").mockResolvedValue(library);
    vi.spyOn(api,"events").mockResolvedValue([]);
    vi.spyOn(api,"backgroundWork").mockResolvedValue([]);
    const job:JobOverview={operation:"verification",jobId:"v",sourceName:"Réplica",sourcePath:"lumina://verification",state:"completed",stage:"completed",processedItems:2,totalItems:2,processedBytes:20,totalBytes:20,overallPercent:100,imported:0,duplicates:0,excluded:0,failed:0,createdAt:"2026-01-01T00:00:00Z",updatedAt:"2026-01-01T00:01:00Z"};
    render(<ActivityCenter jobs={[job]} openJob={open}/>);
    await user.click(screen.getByRole("button",{name:/Histórico recente/}));
    expect(screen.getByText("Verificação da réplica concluída")).toBeInTheDocument();
    await user.click(screen.getByText("Detalhes da operação"));
    expect(within(screen.getByText("Detalhes da operação").closest("details")!).getByText(/não confirma upload em nuvem/)).toBeVisible();expect(open).not.toHaveBeenCalled();
    expect(screen.queryByText("lumina://verification")).not.toBeInTheDocument();
  });
  it.each(["verification","source_sync","protection"] as const)("retoma %s após falha sem reenviar itens de importação",async(operation)=>{
    const user=userEvent.setup();
    vi.spyOn(api,"getLibrary").mockResolvedValue(library);
    vi.spyOn(api,"events").mockResolvedValue([]);
    vi.spyOn(api,"backgroundWork").mockResolvedValue([]);
    const resume=vi.spyOn(api,"resumeJob").mockResolvedValue(undefined);
    const retry=vi.spyOn(api,"retryFailed");
    const job:JobOverview={operation,jobId:"v",sourceName:"Réplica",sourcePath:operation==="source_sync"?"E:\\DCIM":`lumina://${operation==="protection"?"maintenance":"verification"}`,state:"failed",stage:"verification_error",processedItems:0,totalItems:2,processedBytes:0,totalBytes:20,overallPercent:0,imported:0,duplicates:0,excluded:0,failed:0,createdAt:"2026-01-01T00:00:00Z",updatedAt:"2026-01-01T00:01:00Z"};
    render(<ActivityCenter jobs={[job]} openJob={vi.fn()}/>);
    await user.click(screen.getByRole("button",{name:"Reprocessar falhas"}));
    expect(resume).toHaveBeenCalledWith("v");expect(retry).not.toHaveBeenCalled();
    expect(await screen.findByRole("status")).toHaveTextContent("Operação reenviada");
  });
  it("recupera a inicialização após falha de consulta",async()=>{
    configured();const user=userEvent.setup();
    vi.mocked(api.getLibrary).mockRejectedValueOnce(new Error("Unidade indisponível"));
    vi.spyOn(api,"dashboard").mockResolvedValue(dashboard);
    render(<App/>);
    expect(await screen.findByRole("alert")).toHaveTextContent("Não foi possível abrir a biblioteca");
    await user.click(screen.getByRole("button",{name:"Tentar novamente"}));
    expect(await screen.findByText(/0 memórias/)).toBeInTheDocument();
  });
  it("oferece recuperação quando a visão geral falha sem snapshot",async()=>{
    configured();const user=userEvent.setup();
    vi.spyOn(api,"dashboard").mockRejectedValue(new Error("Consulta indisponível"));
    vi.spyOn(api,"refreshDashboard").mockResolvedValue(dashboard);
    render(<App/>);
    expect(await screen.findByRole("alert")).toHaveTextContent("Não foi possível carregar a visão geral");
    await user.click(screen.getByRole("button",{name:"Tentar novamente"}));
    expect(await screen.findByText(/0 memórias/)).toBeInTheDocument();
  });
  it("nunca anuncia saúde quando a consulta falha e permite repetir",async()=>{
    const user=userEvent.setup(),open=vi.fn();
    vi.spyOn(api,"libraryHealth").mockRejectedValueOnce(new Error("offline")).mockResolvedValue({overall:"attention",generatedAt:"2026-01-01T00:00:00Z",checks:[]});
    render(<LibraryHealthIndicator revision="" open={open}/>);
    expect(screen.queryByText("Biblioteca saudável")).not.toBeInTheDocument();
    await user.click(await screen.findByRole("button",{name:/Saúde indisponível/}));
    await user.click(await screen.findByRole("button",{name:"Biblioteca requer atenção"}));
    expect(open).toHaveBeenCalledOnce();
  });
  it("contém Tab no diálogo, fecha por Escape e restaura o acionador",async()=>{
    function Harness(){const[open,setOpen]=useState(false);return <><button onClick={()=>setOpen(true)}>Abrir</button><button>Fundo</button>{open&&<ModalFrame label="Teste" onClose={()=>setOpen(false)}><input aria-label="Nome"/><button onClick={()=>setOpen(false)}>Fechar</button></ModalFrame>}</>;}
    const user=userEvent.setup();render(<Harness/>);
    const opener=screen.getByRole("button",{name:"Abrir"});await user.click(opener);
    const dialog=screen.getByRole("dialog",{name:"Teste"});
    expect(within(dialog).getByLabelText("Nome")).toHaveFocus();
    for(let index=0;index<6;index++){await user.tab();expect(dialog.contains(document.activeElement)).toBe(true);}
    await user.keyboard("{Escape}");expect(screen.queryByRole("dialog")).not.toBeInTheDocument();expect(opener).toHaveFocus();
    expect(document.querySelector("[inert]")).toBeNull();
  });
  it("encerra o observador ao fechar a tela sem cancelar o trabalho",async()=>{
    vi.useFakeTimers();
    const progress=vi.spyOn(api,"jobProgress").mockResolvedValue({jobId:"j",state:"analyzing"} as JobProgress);
    const cancel=vi.spyOn(api,"controlImport");
    const controller=new AbortController(),update=vi.fn();
    const done=waitForJob("j",["ready"],controller.signal,update).catch(error=>error.name);
    await vi.advanceTimersByTimeAsync(250);expect(progress).toHaveBeenCalledTimes(2);
    controller.abort();expect(await done).toBe("AbortError");
    await vi.advanceTimersByTimeAsync(2000);expect(progress).toHaveBeenCalledTimes(2);expect(cancel).not.toHaveBeenCalled();
  });
});
