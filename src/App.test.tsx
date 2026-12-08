import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import App from "./App";
import { api } from "./api";
import type { DashboardStats } from "./types";
const emptyDashboard=():DashboardStats=>({totalAssets:0,photos:0,videos:0,bytes:0,protected:0,pending:0,duplicateGroups:0,duplicateBytes:0,reclaimableBytes:0,errors:0,offlineSources:0,masterAvailableBytes:0,backupAvailableBytes:0,types:[],years:[],months:[],protection:[],cameras:[],formats:[],sources:[],insights:[],snapshotGeneratedAt:new Date().toISOString(),stale:false,timings:[]});

describe("fluxo principal do aplicativo", () => {
  afterEach(() => { cleanup(); vi.restoreAllMocks(); localStorage.clear(); });
  it("interrompe a inicialização e permite reparar caminhos persistidos inválidos", async () => {
    const user = userEvent.setup();
    const configured={id:"lib",name:"Acervo",masterPath:"Z:\\Acervo",backupPath:"Y:\\Replica",createdAt:new Date().toISOString()};
    vi.spyOn(api,"getLibrary").mockResolvedValue(configured);
    vi.spyOn(api,"libraryStartupStatus").mockResolvedValue({state:"needs_repair",issues:["O acervo mestre não está acessível.","A pasta de réplica não está acessível."]});
    const repair=vi.spyOn(api,"createLibrary").mockResolvedValue({...configured,masterPath:"D:\\Acervo",backupPath:"E:\\Replica"});
    vi.spyOn(api,"chooseFolder").mockResolvedValueOnce("D:\\Acervo").mockResolvedValueOnce("E:\\Replica");
    render(<App/>);
    expect(await screen.findByText("Reconecte sua biblioteca")).toBeInTheDocument();
    expect(screen.getByRole("alert")).toHaveTextContent("acervo mestre");
    expect(screen.queryByText(/memórias ·/)).not.toBeInTheDocument();
    const selectors=screen.getAllByRole("button",{name:/Selecionar/});
    await user.click(selectors[0]);
    await user.click(selectors[1]);
    await user.click(screen.getByRole("button",{name:/Validar e continuar/}));
    await waitFor(()=>expect(repair).toHaveBeenCalledWith("Acervo","D:\\Acervo","E:\\Replica"));
  });
  it("cria a biblioteca, abre o painel e conclui o assistente de importação", async () => {
    const user = userEvent.setup();
    render(<App />);

    await user.click(await screen.findByRole("button",{name:"Biblioteca anterior"}));
    expect(await screen.findByText("Crie sua biblioteca")).toBeInTheDocument();
    const master = screen.getByLabelText("Pasta-mestre");
    const backup = screen.getByLabelText("Pasta de backup");
    await user.clear(master);
    await user.type(master, "D:\\Lumina\\Originais");
    await user.clear(backup);
    await user.type(backup, "G:\\Meu Drive\\Lumina Backup");
    await user.click(screen.getByRole("button", { name: /Criar biblioteca/ }));

    expect(await screen.findByText(/memórias ·/)).toBeInTheDocument();
    expect(screen.getByText("COMPOSIÇÃO")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Importar mídia" }));
    expect(await screen.findByText("Escolha uma fonte")).toBeInTheDocument();
    const chooseFolder = vi.spyOn(api, "chooseFolder").mockResolvedValue("E:\\Fotos da câmera");
    await user.click(screen.getByRole("button", { name: /Escolher pasta/ }));
    expect(chooseFolder).toHaveBeenCalledOnce();
    expect(screen.getByDisplayValue("E:\\Fotos da câmera")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: /Analisar fonte/ }));
    expect(await screen.findByText("Pronto para consolidar")).toBeInTheDocument();
    expect(screen.getByText("391")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: /Consolidar 391 itens/ }));
    expect(await screen.findByRole("progressbar", { name: "Progresso geral da importação" })).toBeInTheDocument();
    expect(screen.getByRole("progressbar", { name: "Progresso da etapa" })).toBeInTheDocument();
    expect(screen.getByText(/Acervo:/)).toBeInTheDocument();
    expect(screen.getByText(/Réplica:/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Pausar" }));
    expect(await screen.findByText("Importação pausada")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Retomar" }));
    expect(await screen.findByText("Suas mídias foram verificadas.", {}, { timeout: 5000 })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Ver atividade" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Ver mídias importadas" }));
    await waitFor(() => expect(screen.queryByText("IMPORTAÇÃO CONCLUÍDA")).not.toBeInTheDocument());

    await user.click(screen.getByRole("button", { name: "Biblioteca" }));
    const mediaName = await screen.findByText("IMG_2401.JPG");
    await user.click(mediaName);
    expect(await screen.findByText("SHA-256")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Fechar detalhes" }));
    const search = screen.getByPlaceholderText("Nome, equipamento, tag, álbum ou lugar");
    await user.type(search, "DJI");
    await user.keyboard("{Enter}");
    await waitFor(() => expect(screen.queryByText("IMG_2401.JPG")).not.toBeInTheDocument());

    await user.click(screen.getByRole("button", { name: "Descobrir" }));
    expect(await screen.findByRole("heading", { name: "Descobrir" })).toBeInTheDocument();
    expect(screen.queryByText("Visualmente parecidas")).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Fontes" }));
    expect(await screen.findByText("De onde vêm suas mídias")).toBeInTheDocument();
    expect(await screen.findByText("HD Fotos Antigas")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Duplicatas" }));
    expect(await screen.findByText("Duplicatas exatas")).toBeInTheDocument();
    expect(await screen.findAllByText("3 cópias")).toHaveLength(2);
    expect(screen.queryByLabelText(/Comparação de/)).not.toBeInTheDocument();
    const duplicateGroup=screen.getAllByRole("button",{name:/3 cópias/})[0];
    expect(duplicateGroup).toHaveAttribute("aria-expanded","false");
    await user.click(duplicateGroup);
    expect(duplicateGroup).toHaveAttribute("aria-expanded","true");
    expect(screen.getByLabelText(/Comparação de/)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Álbuns" }));
    expect(await screen.findByText("Portfólio")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Atividade" }));
    expect(await screen.findByText(/Análise concluída/)).toBeInTheDocument();
    await user.click(screen.getByText("Diagnósticos e relatórios"));
    await user.click(screen.getByRole("button", { name: "Exportar relatório completo" }));
    expect(await screen.findByRole("status")).toHaveTextContent("report.jsonl");

    await user.click(screen.getByRole("button", { name: "Proteção" }));
    expect(await screen.findByText("Proteção e armazenamento")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Exportar diagnóstico" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: /Verificar agora/ }));
    expect(await screen.findByText("Verificação iniciada em segundo plano. Acompanhe, pause ou cancele em Atividade.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Limpar cache" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("18 miniaturas removidas"));
    await user.click(screen.getByRole("button", { name: "Reconstruir miniaturas" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("18 miniaturas geradas · 0 falhas"));

    const failure = vi.spyOn(api, "startAnalysis").mockRejectedValueOnce(new Error("Fonte indisponível"));
    await user.click(screen.getByRole("button", { name: /Nova importação/ }));
    await user.click(screen.getByRole("button", { name: /Analisar fonte/ }));
    expect(await screen.findByText(/Fonte indisponível/)).toBeInTheDocument();
    failure.mockRestore();
  }, 15000);

  it("oferece retomar ou descartar um trabalho interrompido", async () => {
    const user = userEvent.setup();
    vi.spyOn(api, "getLibrary").mockResolvedValue({id:"lib",name:"Teste",masterPath:"D:\\Lumina",backupPath:"G:\\Backup",createdAt:new Date().toISOString()});
    vi.spyOn(api, "dashboard").mockResolvedValue(emptyDashboard());
    vi.spyOn(api, "recoverableJobs").mockResolvedValue([{jobId:"job-1",sourcePath:"E:\\DCIM",state:"interrupted",stage:"hashing",interruptionReason:"Fechamento inesperado",updatedAt:new Date().toISOString()}]);
    const discard = vi.spyOn(api, "discardJob").mockResolvedValue();
    render(<App/>);
    expect(await screen.findByText("Uma importação foi interrompida")).toBeInTheDocument();
    expect(screen.getByText("Fechamento inesperado")).toBeInTheDocument();
    await user.click(screen.getByRole("button",{name:"Descartar trabalho"}));
    await waitFor(()=>expect(discard).toHaveBeenCalledWith("job-1"));
    expect(screen.queryByText("Uma importação foi interrompida")).not.toBeInTheDocument();
  });

  it("cancela uma consolidação e mantém um diagnóstico compreensível", async () => {
    const user=userEvent.setup();
    vi.spyOn(api,"getLibrary").mockResolvedValue({id:"lib",name:"Teste",masterPath:"D:\\Lumina",backupPath:"G:\\Backup",createdAt:new Date().toISOString()});
    vi.spyOn(api,"dashboard").mockResolvedValue(emptyDashboard());
    vi.spyOn(api,"recoverableJobs").mockResolvedValue([]);
    render(<App/>);
    await screen.findByText(/memórias ·/);
    await user.click(screen.getByRole("button",{name:/Nova importação/}));
    await user.click(screen.getByRole("button",{name:/Analisar fonte/}));
    await screen.findByText("Pronto para consolidar");
    await user.click(screen.getByRole("button",{name:/Consolidar 391 itens/}));
    await screen.findByRole("progressbar",{name:"Progresso geral da importação"});
    await user.click(screen.getByRole("button",{name:"Cancelar importação"}));
    expect(await screen.findByText(/Importação cancelada/)).toBeInTheDocument();
    expect(screen.getByText(/Arquivos já verificados permanecem seguros/)).toBeInTheDocument();
  },10000);

  it("permite fechar a análise e continuar navegando", async()=>{
    const user=userEvent.setup();
    vi.spyOn(api,"getLibrary").mockResolvedValue({id:"lib",name:"Teste",masterPath:"D:\\Lumina",backupPath:"G:\\Backup",createdAt:new Date().toISOString()});
    vi.spyOn(api,"dashboard").mockResolvedValue(emptyDashboard());
    vi.spyOn(api,"recoverableJobs").mockResolvedValue([]);
    render(<App/>);
    await screen.findByText(/memórias ·/);
    await user.click(screen.getByRole("button",{name:/Nova importação/}));
    await user.click(screen.getByRole("button",{name:/Analisar fonte/}));
    const continueButton=await screen.findByRole("button",{name:"Continuar navegando"});
    await user.click(continueButton);
    expect(screen.queryByText("Analisando em segundo plano…")).not.toBeInTheDocument();
    expect(screen.getByText(/memórias ·/)).toBeInTheDocument();
  });

  it("apresenta capacidade consolidada, composição e tendência mensal sem bloquear o snapshot", async()=>{
    vi.spyOn(api,"getLibrary").mockResolvedValue({id:"lib",name:"Teste",masterPath:"D:\\Lumina",backupPath:"G:\\Backup",createdAt:new Date().toISOString()});
    vi.spyOn(api,"recoverableJobs").mockResolvedValue([]);
    const dashboard:DashboardStats={...emptyDashboard(),totalAssets:12,photos:10,videos:2,bytes:12_000,types:[{key:"photo",items:10,bytes:8_000},{key:"video",items:2,bytes:4_000}],months:[{key:"2026-08",items:7,bytes:7_000},{key:"2026-07",items:5,bytes:5_000}],storage:{masterTotalBytes:100_000,masterUsedBytes:40_000,masterFreeBytes:60_000,libraryBytes:12_000,cacheBytes:321,temporaryBytes:0,backupTotalBytes:200_000,backupUsedBytes:20_000,backupFreeBytes:180_000,pendingBackupBytes:12_000,projectedBackupFreeBytes:158_000,reserveBytes:10_000,estimatedAdditionalItems:60,averageAssetBytes:1_000,p90AssetBytes:2_000,backupAvailable:true},technical:{enriched:12,complete:10,partial:2,preservation:0,unknown:0,mismatches:0,codecKnown:2,codecMissing:0,thumbnailsReady:11,thumbnailsPending:1,thumbnailsFailed:0,metadataComplete:10,reviewItems:0,reviewBytes:0},codecs:[{key:"h264",items:2,bytes:4_000}]};
    vi.spyOn(api,"dashboard").mockResolvedValue(dashboard);
    vi.spyOn(api,"refreshDashboard").mockResolvedValue(dashboard);
    render(<App/>);
    expect(await screen.findByText("Onde suas memórias estão e quanto ainda cabe")).toBeInTheDocument();
    expect(screen.getByText("Memórias preservadas")).toBeInTheDocument();
    expect(screen.getByText("Fotos e vídeos")).toBeInTheDocument();
    expect(screen.getByText("Tamanho médio de arquivo")).toBeInTheDocument();
    expect(screen.queryByText("QUALIDADE DO INVENTÁRIO")).not.toBeInTheDocument();
    expect(screen.getByText("Volume capturado nos últimos 12 meses ativos")).toBeInTheDocument();
    expect(screen.getByText("h264")).toBeInTheDocument();
  });
  it("gera insights amostrais e completos por período sem alterar o catálogo",async()=>{
    const user=userEvent.setup();
    vi.spyOn(api,"getLibrary").mockResolvedValue({id:"lib",name:"Teste",masterPath:"D:\\Lumina",backupPath:"G:\\Backup",createdAt:new Date().toISOString()});
    vi.spyOn(api,"recoverableJobs").mockResolvedValue([]);
    const dashboard={...emptyDashboard(),totalAssets:100,photos:80,videos:20,years:[{key:"2025",items:100,bytes:1_000}]};
    vi.spyOn(api,"dashboard").mockResolvedValue(dashboard);vi.spyOn(api,"refreshDashboard").mockResolvedValue(dashboard);
    const generate=vi.spyOn(api,"generateInsights").mockImplementation(async request=>({scopeKey:request.year?String(request.year):"all",mode:request.mode,sampledItems:request.mode==="sample"?24:100,totalItems:100,coveragePercent:request.mode==="sample"?24:100,generatedAt:new Date().toISOString(),durationMs:9,cached:request.mode==="full",cards:[{kind:"composition",title:"Composição do período",detail:"80 fotos e 20 vídeos",value:100,action:"library",confidence:request.mode==="full"?"alta":"indicativa"}]}));
    render(<App/>);expect(await screen.findByText("INSIGHTS SOB SEU CONTROLE")).toBeInTheDocument();
    await user.selectOptions(screen.getByLabelText("Ano dos insights"),"2025");
    await user.click(screen.getByRole("button",{name:/Análise completa/}));
    await waitFor(()=>expect(generate).toHaveBeenLastCalledWith({mode:"full",year:2025,month:undefined}));
    expect(await screen.findByText("Resultado em cache")).toBeInTheDocument();expect(screen.getByText("confiança alta")).toBeInTheDocument();
  });
  it("compara dois anos no mesmo mês sob demanda e explica que a diferença é B menos A",async()=>{
    const user=userEvent.setup();
    vi.spyOn(api,"getLibrary").mockResolvedValue({id:"lib",name:"Teste",masterPath:"D:\\Lumina",backupPath:"G:\\Backup",createdAt:new Date().toISOString()});
    vi.spyOn(api,"recoverableJobs").mockResolvedValue([]);
    const dashboard={...emptyDashboard(),years:[{key:"2025",items:80,bytes:800},{key:"2026",items:100,bytes:1000}]};
    vi.spyOn(api,"dashboard").mockResolvedValue(dashboard);vi.spyOn(api,"refreshDashboard").mockResolvedValue(dashboard);
    const generate=vi.spyOn(api,"generateInsights").mockImplementation(async request=>{
      const current=request.year===2026;
      return {scopeKey:String(request.year)+"-"+String(request.month).padStart(2,"0"),mode:request.mode,sampledItems:50,totalItems:current?100:80,coveragePercent:50,generatedAt:new Date().toISOString(),durationMs:12,cached:false,cards:[
        {kind:"composition",title:"Composição",detail:current?"40 fotos e 10 vídeos":"30 fotos e 20 vídeos",value:50,action:"library",confidence:"indicativa"},
        {kind:"protection",title:"Proteção pendente",detail:"itens sem réplica verificada",value:current?10:20,action:"protection",confidence:"indicativa"},
        {kind:"review",title:"Curadoria pendente",detail:"itens marcados",value:current?5:2,action:"review",confidence:"indicativa"},
        {kind:"location",title:"Cobertura geográfica",detail:"itens com GPS",value:current?25:15,action:"discover",confidence:"indicativa"},
        {kind:"equipment",title:"Equipamento predominante",detail:current?"Canon":"DJI",value:current?20:16,action:"library",confidence:"indicativa"},
      ]};
    });
    render(<App/>);await screen.findByText("INSIGHTS SOB SEU CONTROLE");
    await user.selectOptions(screen.getByLabelText("Ano dos insights"),"2026");
    await user.selectOptions(screen.getByLabelText("Mês dos insights"),"1");
    await user.selectOptions(screen.getByLabelText("Ano para comparar"),"2025");
    await user.click(screen.getByRole("button",{name:"Comparar períodos"}));
    await waitFor(()=>expect(generate).toHaveBeenCalledTimes(2));
    expect(generate.mock.calls.map(([request])=>request)).toEqual([
      {mode:"sample",year:2026,month:1},
      {mode:"sample",year:2025,month:1},
    ]);
    expect(await screen.findByRole("heading",{name:"janeiro de 2026 × janeiro de 2025"})).toBeInTheDocument();
    expect(screen.getByText("Diferença B − A: +20,0 p.p.")).toBeInTheDocument();
    expect(screen.getByText("Diferença B − A: -20 itens")).toBeInTheDocument();
    expect(screen.getByText("Canon")).toBeInTheDocument();expect(screen.getByText("DJI")).toBeInTheDocument();
    await user.selectOptions(screen.getByLabelText("Precisão da comparação"),"full");
    await user.click(screen.getByRole("button",{name:"Comparar períodos"}));
    await waitFor(()=>expect(generate).toHaveBeenCalledTimes(4));
    expect(generate.mock.calls.slice(2).map(([request])=>request)).toEqual([
      {mode:"full",year:2026,month:1},
      {mode:"full",year:2025,month:1},
    ]);
    expect(await screen.findByText("Completa · cobertura 50.0% / 50.0%")).toBeInTheDocument();
  });
  it("alterna e persiste os temas claro, escuro e do Windows", async()=>{
    const user=userEvent.setup();
    vi.spyOn(api,"getLibrary").mockResolvedValue({id:"lib",name:"Teste",masterPath:"D:\\Lumina",backupPath:"G:\\Backup",createdAt:new Date().toISOString()});
    vi.spyOn(api,"recoverableJobs").mockResolvedValue([]);
    vi.spyOn(api,"dashboard").mockResolvedValue(emptyDashboard());
    render(<App/>);
    await screen.findByRole("button",{name:"Usar tema escuro"});
    await user.click(screen.getByRole("button",{name:"Usar tema escuro"}));
    expect(document.documentElement).toHaveAttribute("data-theme","dark");
    expect(localStorage.getItem("lumina-theme")).toBe("dark");
    expect(screen.getByRole("button",{name:"Usar tema escuro"})).toHaveAttribute("aria-pressed","true");
    await user.click(screen.getByRole("button",{name:"Usar tema claro"}));
    expect(document.documentElement).toHaveAttribute("data-theme","light");
    await user.click(screen.getByRole("button",{name:"Seguir tema do Windows"}));
    expect(localStorage.getItem("lumina-theme")).toBe("system");
    expect(screen.getByRole("button",{name:"Seguir tema do Windows"})).toHaveAttribute("aria-pressed","true");
  });
});
