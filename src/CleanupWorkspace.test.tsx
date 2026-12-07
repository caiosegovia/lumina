import {cleanup,render,screen,waitFor} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import {afterEach,beforeEach,expect,it,vi} from "vitest";
import CleanupWorkspace from "./CleanupWorkspace";
import {globalApi,type CleanupReport,type CleanupEntry} from "./globalApi";
import {api} from "./api";

let report:CleanupReport;
let entry:CleanupEntry;
beforeEach(()=>{
  report={id:"check",sourceId:"card",sourceName:"Cartão",scope:"D:\\Fotos",state:"completed",createdAt:"2026-11-22T12:00:00Z",checkedAt:"2026-11-22T12:30:00Z",files:3,processed:3,eligible:1,verified:1,physicalPending:0,cloudPending:1,decisionPending:0,notIncluded:1,changed:0,unknown:0,other:0,errors:0,missing:0,eligibleBytes:1000,stale:false};
  entry={id:1,filename:"lua.jpg",path:"D:\\Fotos\\lua.jpg",state:"eligible",bytes:1000,sha256:"a".repeat(64),primaryPath:"E:\\Acervo\\lua.jpg",remoteId:"remote-1",remoteVersion:"7",checkedAt:report.checkedAt};
  vi.spyOn(globalApi,"cleanupReports").mockImplementation(async()=>[{...report}]);
  vi.spyOn(globalApi,"cleanupEntries").mockImplementation(async()=>({items:[{...entry}]}));
  vi.spyOn(globalApi,"createCleanup").mockResolvedValue("check");
  vi.spyOn(globalApi,"resumeCleanup").mockResolvedValue();
  vi.spyOn(globalApi,"pause").mockResolvedValue();
  vi.spyOn(globalApi,"revealCleanupEntry").mockResolvedValue();
  vi.spyOn(globalApi,"exportCleanup").mockResolvedValue({path:"F:\\Relatorios\\pacote",rows:3});
  vi.spyOn(api,"chooseFolder").mockResolvedValue("F:\\Relatorios");
});
afterEach(()=>{cleanup();vi.restoreAllMocks();});
it("pede uma fonte e não inicia conferência ao abrir a tela",async()=>{
  render(<CleanupWorkspace/>);expect(screen.getByText(/Escolha um cartão/)).toBeVisible();expect(globalApi.cleanupReports).not.toHaveBeenCalled();expect(globalApi.createCleanup).not.toHaveBeenCalled();
});
it("mostra alcance, pendências e evidências sem oferecer exclusão",async()=>{
  const user=userEvent.setup();render(<CleanupWorkspace sourceId="card"/>);
  expect(await screen.findByText("Conferido para exclusão manual")).toBeVisible();expect(screen.getByText("D:\\Fotos")).toBeVisible();
  expect(screen.getByRole("img",{name:"1 de 3 arquivos conferidos para exclusão manual; 2 com pendências ou fora dos critérios"})).toBeVisible();
  await user.click(screen.getByText("Ver evidências e locais"));expect(screen.getByText("Cópia física: E:\\Acervo\\lua.jpg")).toBeVisible();expect(screen.getByText("Drive: remote-1 · versão 7")).toBeVisible();
  expect(screen.queryByRole("button",{name:/^Excluir/})).not.toBeInTheDocument();
  await user.click(screen.getByRole("button",{name:"Abrir localização de lua.jpg"}));expect(globalApi.revealCleanupEntry).toHaveBeenCalledWith("check",1);
});
it("incompleto ou desatualizado nunca apresenta provas anteriores como liberadas",async()=>{
  report.state="paused";report.eligible=1;render(<CleanupWorkspace sourceId="card"/>);
  await waitFor(()=>expect(screen.getByText("Aguardando conclusão da conferência")).toBeVisible());expect(screen.queryByText("Conferido para exclusão manual")).not.toBeInTheDocument();expect(screen.getByRole("button",{name:"Exportar roteiro e pendências"})).toBeDisabled();
  const user=userEvent.setup();await user.click(screen.getByRole("button",{name:"Retomar e conferir novamente"}));expect(globalApi.resumeCleanup).toHaveBeenCalledWith("check");
});
it("report desatualizado exige nova conferência e não exporta",async()=>{
  report.stale=true;report.state="stale";render(<CleanupWorkspace sourceId="card"/>);
  await screen.findAllByText("Precisa conferir novamente");expect(screen.queryByText("Conferido para exclusão manual")).not.toBeInTheDocument();expect(screen.getByRole("button",{name:"Exportar roteiro e pendências"})).toBeDisabled();
});
it("exporta somente após escolher pasta e mostra o pacote gerado",async()=>{
  const user=userEvent.setup();render(<CleanupWorkspace sourceId="card"/>);
  await user.click(await screen.findByRole("button",{name:"Exportar roteiro e pendências"}));expect(api.chooseFolder).toHaveBeenCalled();expect(globalApi.exportCleanup).toHaveBeenCalledWith("check","F:\\Relatorios");expect(await screen.findByText("F:\\Relatorios\\pacote")).toBeVisible();
});
it("leva cada pendência à etapa correspondente sem executar cópias ou uploads",async()=>{
  report.physicalPending=2;report.decisionPending=1;
  const navigate=vi.fn();const user=userEvent.setup();render(<CleanupWorkspace sourceId="card" onNavigate={navigate}/>);
  await user.click(await screen.findByRole("button",{name:"Planejar cópia física"}));
  await user.click(screen.getByRole("button",{name:"Abrir proteção no Drive"}));
  await user.click(screen.getByRole("button",{name:"Revisar escolhas"}));
  expect(navigate.mock.calls).toEqual([["archive"],["protection"],["review"]]);expect(globalApi.createCleanup).not.toHaveBeenCalled();
});
it("inicia por ação explícita e permite pausar a conferência ativa",async()=>{
  const user=userEvent.setup();report.state="running";report.eligible=0;render(<CleanupWorkspace sourceId="card"/>);
  await user.click(await screen.findByRole("button",{name:"Pausar conferência"}));expect(globalApi.pause).toHaveBeenCalledWith("check");
  report.state="completed";await waitFor(()=>expect(screen.getByRole("button",{name:"Conferir fonte e cópias"})).toBeEnabled());
  await user.click(screen.getByRole("button",{name:"Conferir fonte e cópias"}));expect(globalApi.createCleanup).toHaveBeenCalledWith("card");
});
it("pagina arquivos e mantém falhas de exportação visíveis",async()=>{
  vi.mocked(globalApi.cleanupEntries).mockImplementation(async(_id,after)=>after===0?{items:[entry],next:50}:{items:[{...entry,id:51,filename:"pendente.jpg",state:"cloud_pending"}]});
  vi.mocked(globalApi.exportCleanup).mockRejectedValue(Error("Um arquivo mudou desde a conferência"));
  const user=userEvent.setup();render(<CleanupWorkspace sourceId="card"/>);
  await screen.findByText("lua.jpg");await user.click(screen.getByRole("button",{name:"Mais arquivos"}));expect(await screen.findByText("pendente.jpg")).toBeVisible();expect(globalApi.cleanupEntries).toHaveBeenCalledWith("check",50);
  await user.click(screen.getByRole("button",{name:"Exportar roteiro e pendências"}));expect(await screen.findByRole("alert")).toHaveTextContent("Um arquivo mudou");
});
