import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";
import GlobalSources from "./GlobalSources";
import { api } from "./api";
import { globalApi, type GlobalSource, type GlobalStatus, type InventoryRun } from "./globalApi";

const status: GlobalStatus = { id: "local", path: "C:\\Perfil\\Lumina\\global-catalog\\catalog.sqlite", sources: 2, contents: 2, occurrences: 3, duplicateGroups: 1, additionalCopies: 1 };
const run: InventoryRun = { id: "run-1", sourceId: "card", state: "completed", processed: 1, bytes: 1200, excluded: 0, errors: 0, pending: 0, startedAt: "2026-11-21T12:00:00Z" };
const roots: GlobalSource[] = [{ id: "card", name: "Cartão real", path: "D:\\DCIM", run }, { id: "disk", name: "HD real", path: "E:\\Fotos" }];
const content = { id: 1, filename: "original.jpg", sha256: "a".repeat(64), bytes: 1200, copies: 2 };

beforeEach(() => {
  vi.spyOn(globalApi,"libraryOptions").mockResolvedValue({revision:0,tags:[],albums:[],devices:[]});
  vi.spyOn(globalApi,"knownLibrary").mockResolvedValue({items:[]});
  vi.spyOn(globalApi,"curationQueue").mockResolvedValue({revision:0,items:[],scanned:0});
  vi.spyOn(globalApi,"taskNotices").mockResolvedValue({unread:0,page:{items:[]}});
  localStorage.clear();
  localStorage.setItem("lumina-global-view", "inventory");
  vi.spyOn(globalApi, "status").mockResolvedValue(status);
  vi.spyOn(globalApi, "sources").mockResolvedValue(roots);
  vi.spyOn(globalApi, "contents").mockResolvedValue({ items: [content] });
  vi.spyOn(globalApi, "prepare").mockResolvedValue({ inspection: {version:1,family:"photo",state:"decoded",validationTool:"test",validationDetail:"Imagem decodificada",metadataState:"extracted",previewState:"ready",fields:[],tools:[],warnings:[],inspectedAt:"2026-11-21T12:00:00Z",occurrenceId:1},kind:"image" });
  vi.spyOn(globalApi, "release").mockResolvedValue();
  vi.spyOn(globalApi, "review").mockResolvedValue({ revision: 0, decision: "pending", related: { items: [] }, indexed: 0, eligible: 0, canUndo: false });
  vi.spyOn(globalApi, "reviewHistory").mockResolvedValue({ items: [] });
  vi.spyOn(globalApi, "locations").mockResolvedValue({ items: [
    { id: 1, sourceName: "Cartão real", path: "D:\\DCIM\\original.jpg", state: "observed", lastSeenAt: "2026-11-21T12:00:00Z" },
    { id: 2, sourceName: "HD real", path: "E:\\Fotos\\renamed.jpeg", state: "observed", lastSeenAt: "2026-11-21T12:00:00Z" },
  ] });
});
afterEach(() => { cleanup(); vi.restoreAllMocks(); localStorage.clear(); });

const inventory=async(user:ReturnType<typeof userEvent.setup>)=>{
 await user.click(screen.getByText("Detalhes da fonte",{selector:"summary"}));
 await user.click(screen.getByRole("button",{name:"Arquivos e locais"}));
};
describe("catálogo global no aplicativo", () => {
  it("mantém busca e seleção da Biblioteca ao visitar Fontes e voltar",async()=>{
    localStorage.setItem("lumina-global-view","library");
    vi.mocked(globalApi.knownLibrary).mockResolvedValue({items:[{captureId:1,preferred:content,versions:1,archivedVersions:0,pendingVersions:1,favorite:false,tags:[]}]});
    const user=userEvent.setup();render(<GlobalSources initial={status}/>);
    await screen.findByRole("checkbox",{name:"Selecionar na biblioteca original.jpg"});
    await user.type(screen.getByLabelText("Nome, equipamento ou local"),"original");
    await user.click(screen.getByRole("button",{name:"Buscar na biblioteca"}));
    await user.click(screen.getByRole("checkbox",{name:"Selecionar na biblioteca original.jpg"}));
    const nav=within(screen.getByRole("navigation",{name:"Navegação principal"}));
    await user.click(nav.getByRole("button",{name:"Fontes"}));
    await user.click(nav.getByRole("button",{name:"Biblioteca"}));
    expect(screen.getByLabelText("Nome, equipamento ou local")).toHaveValue("original");
    expect(screen.getByRole("checkbox",{name:"Selecionar na biblioteca original.jpg"})).toBeChecked();
  });
  it("recarrega a fonte já selecionada sem esvaziar o inventário nem iniciar análise", async () => {
    localStorage.setItem("lumina-global-source", "card");
    const start=vi.spyOn(globalApi,"start").mockResolvedValue("unused");
    const user=userEvent.setup();render(<GlobalSources initial={status}/>);
    await screen.findByRole("button",{name:/original.jpg.*2 cópias idênticas/});
    const calls=vi.mocked(globalApi.contents).mock.calls.length;
    await user.click(screen.getByRole("button",{name:/Cartão real.*Análise concluída/}));
    await inventory(user);
    expect(await screen.findByRole("button",{name:/original.jpg.*2 cópias idênticas/})).toBeInTheDocument();
    expect(vi.mocked(globalApi.contents).mock.calls.length).toBeGreaterThan(calls);
    expect(start).not.toHaveBeenCalled();
  });
  it("permite escolher manualmente outra versão em qualquer fonte sem perder a referência", async () => {
    const user=userEvent.setup();
    render(<GlobalSources initial={status}/>);
    await user.click(await screen.findByRole("button",{name:/Cartão real/}));
    await inventory(user);
    await user.click(await screen.findByRole("button",{name:/original.jpg.*2 cópias idênticas/}));
    await user.click(screen.getByRole("button",{name:"Escolher outro arquivo para comparar"}));
    await waitFor(()=>expect(globalApi.contents).toHaveBeenLastCalledWith(undefined,0,false));
    expect(screen.getByRole("heading",{name:"original.jpg"})).toBeInTheDocument();
    expect(screen.getByText("Escolha outro arquivo entre todas as fontes analisadas. A referência continua aberta ao lado.")).toBeInTheDocument();
  });
  it("abre o catálogo local sem consultar ou configurar uma biblioteca antiga", async () => {
    const legacy = vi.spyOn(api, "getLibrary");
    render(<App />);
    expect(await screen.findByRole("navigation",{name:"Navegação principal"})).toBeInTheDocument();
    expect(screen.getByRole("button",{name:"Biblioteca anterior"})).toBeInTheDocument();
    expect(await screen.findByRole("button", { name: /Cartão real/ })).toBeInTheDocument();
    expect(legacy).not.toHaveBeenCalled();
    expect(screen.queryByLabelText("Pasta-mestre")).not.toBeInTheDocument();
  });

  it("cria o catálogo e analisa a pasta após confirmação sem exigir destino", async () => {
    const user = userEvent.setup();
    vi.spyOn(globalApi, "create").mockResolvedValue(status);
    const register = vi.spyOn(globalApi, "register").mockResolvedValue("disk");
    const start = vi.spyOn(globalApi, "start").mockResolvedValue("run-new");
    render(<GlobalSources initial={null} />);
    await user.click(screen.getByRole("button", { name: "Adicionar fotos e vídeos" }));
    await user.type(screen.getByLabelText("Nome da fonte"), "HD real");
    await user.type(screen.getByLabelText("Pasta a analisar"), "E:\\Fotos");
    expect(start).not.toHaveBeenCalled();
    await user.click(screen.getByRole("button", { name: "Analisar pasta" }));
    await waitFor(() => expect(register).toHaveBeenCalledWith("E:\\Fotos", "HD real"));
    await waitFor(()=>expect(start).toHaveBeenCalledWith("disk"));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("mostra um conteúdo por grupo e permite conferir todos os locais sem executar cópias", async () => {
    const user = userEvent.setup();
    const copy = vi.spyOn(api, "startAnalysis");
    render(<GlobalSources initial={status} />);
    await user.click(await screen.findByRole("button", { name: /Cartão real/ }));
    await inventory(user);
    await user.click(screen.getByLabelText("Mostrar apenas conteúdos com cópias idênticas"));
    await waitFor(() => expect(globalApi.contents).toHaveBeenLastCalledWith("card", 0, true));
    await user.click(await screen.findByRole("button", { name: /original.jpg.*2 cópias idênticas/ }));
    const detail = screen.getByRole("region", { name: "Locais do conteúdo" });
    expect(await within(detail).findByText("E:\\Fotos\\renamed.jpeg")).toBeInTheDocument();
    expect(within(detail).getByText("D:\\DCIM\\original.jpg")).toBeInTheDocument();
    expect(copy).not.toHaveBeenCalled();
    expect(screen.queryByRole("button", { name: /Copiar|Excluir|Enviar/ })).not.toBeInTheDocument();
    // The chosen group stays open across a snapshot refresh.
    await user.click(screen.getByRole("button", { name: "Usar tema escuro" }));
    expect(within(detail).getByRole("heading", { name: "original.jpg" })).toBeInTheDocument();
  });

  it("troca páginas sem acumular o acervo e limpa o detalhe ao trocar fonte", async () => {
    const user = userEvent.setup();
    vi.mocked(globalApi.contents).mockImplementation(async (_source, after) => after === 0
      ? { items: [content], next: 1 }
      : { items: [{ ...content, id: 2, filename: "outra.jpg" }] });
    render(<GlobalSources initial={status} />);
    await user.click(await screen.findByRole("button", { name: /original.jpg/ }));
    await user.click(screen.getByRole("button", { name: "Próxima" }));
    expect(await screen.findByRole("button", { name: /outra.jpg/ })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /original.jpg/ })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: /HD real.*Ainda não analisada/ }));
    await inventory(user);
    expect(screen.getByText(/Selecione um conteúdo/)).toBeInTheDocument();
    expect(within(screen.getByRole("region",{name:"Conteúdos da fonte"})).getByText("Página 1")).toBeVisible();
  });

  it("mantém falhas visíveis, sem transformar erro de consulta em resultados fictícios", async () => {
    vi.mocked(globalApi.contents).mockRejectedValue(new Error("Catálogo indisponível"));
    render(<GlobalSources initial={status} />);
    expect(await screen.findByRole("alert")).toHaveTextContent("Catálogo indisponível");
    expect(screen.queryByRole("button", { name: /original.jpg/ })).not.toBeInTheDocument();
  });
});
