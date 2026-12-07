import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import ArchiveWorkspace from "./ArchiveWorkspace";
import { globalApi, type ArchivePlan } from "./globalApi";
let plan:ArchivePlan;
beforeEach(()=>{
 plan={id:"plan",state:"ready",phase:"planning",createdAt:"2026-11-22T12:00:00Z",items:2,bytes:72000,newBytes:72000,verified:0,failed:0,blocked:0,pendingDecisions:3,excluded:1,destinations:[{name:"Acervo principal",items:2,bytes:72000}]};
 vi.spyOn(globalApi,"archiveVolumes").mockResolvedValue([{id:"disk",name:"Acervo principal",path:"E:\\Acervo",connected:true,available:1000000000}]);vi.spyOn(globalApi,"plans").mockImplementation(async()=>[{...plan}]);vi.spyOn(globalApi,"planItems").mockResolvedValue({items:[]});vi.spyOn(globalApi,"startPlan").mockResolvedValue();vi.spyOn(globalApi,"pause").mockResolvedValue();vi.spyOn(globalApi,"createPlan").mockResolvedValue("plan");
});afterEach(()=>{cleanup();vi.restoreAllMocks();});
it("preparar um plano não aprova nem inicia a cópia",async()=>{
 const user=userEvent.setup();render(<ArchiveWorkspace sourceId="card" onChanged={vi.fn()}/>);
 await user.click(await screen.findByRole("button",{name:"Preparar novo plano de cópia"}));expect(globalApi.createPlan).toHaveBeenCalledWith("card");expect(globalApi.startPlan).not.toHaveBeenCalled();
});
it("só copia depois da conferência explícita do plano",async()=>{
 const user=userEvent.setup();render(<ArchiveWorkspace onChanged={vi.fn()}/>);
 const copy=await screen.findByRole("button",{name:"Aprovar plano e copiar"});expect(copy).toBeDisabled();
 await user.click(screen.getByLabelText("Revisei o resumo, os arquivos e a distribuição entre os discos."));await user.click(copy);expect(globalApi.startPlan).toHaveBeenCalledWith("plan",true);
});
it("plano vazio não habilita cópia e explica o próximo passo",async()=>{
 plan.items=0;plan.newBytes=0;plan.destinations=[];render(<ArchiveWorkspace onChanged={vi.fn()}/>);
 expect(await screen.findByText(/Este plano está vazio/)).toBeInTheDocument();expect(screen.getByRole("button",{name:"Aprovar plano e copiar"})).toBeDisabled();
});
it("cópia física concluída mantém explícita a pendência remota",async()=>{
 plan.state="completed";plan.phase="copying";plan.verified=2;render(<ArchiveWorkspace onChanged={vi.fn()}/>);
 expect(await screen.findByText(/A proteção remota ainda precisa ser executada/)).toBeInTheDocument();expect(screen.queryByRole("button",{name:/Excluir|Liberar fonte/})).not.toBeInTheDocument();
});
it("falha de autorização ou plano antigo permanece visível sem anunciar sucesso",async()=>{
 vi.mocked(globalApi.startPlan).mockRejectedValue(Error("As decisões mudaram"));const user=userEvent.setup();render(<ArchiveWorkspace onChanged={vi.fn()}/>);await screen.findByRole("button",{name:"Aprovar plano e copiar"});await user.click(screen.getByLabelText("Revisei o resumo, os arquivos e a distribuição entre os discos."));await user.click(screen.getByRole("button",{name:"Aprovar plano e copiar"}));await waitFor(()=>expect(screen.getByRole("alert")).toHaveTextContent("As decisões mudaram"));
});
