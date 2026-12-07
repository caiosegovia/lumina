import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import ContentReview from "./ContentReview";
import { globalApi, type GlobalContent, type GlobalReview } from "./globalApi";

const content: GlobalContent = { id: 1, filename: "original.jpg", bytes: 2400, sha256: "a".repeat(64), copies: 5, family: "photo" };
const target = { ...content, id: 2, filename: "edicao.jpg" };
let state: GlobalReview;
const props = () => ({ content, choosing: false, onChoose: vi.fn(), onCompared: vi.fn(), onCloseComparison: vi.fn() });
beforeEach(() => {
  vi.spyOn(globalApi,"burstEvidence").mockResolvedValue({revision:4,status:"uncertain",captureIds:[1,2],canGroup:false,reasons:[],cautions:[]});
  state = { revision: 4, decision: "pending", related: { items: [] }, indexed: 0, eligible: 2, canUndo: false };
  vi.spyOn(globalApi, "review").mockImplementation(async () => ({ ...state }));
  vi.spyOn(globalApi, "reviewHistory").mockResolvedValue({ items: [] });
  vi.spyOn(globalApi, "versionProposal").mockResolvedValue({revision:4,canReplace:false,reasons:[],cautions:[],attributes:[]});
  vi.spyOn(globalApi, "changeReview").mockImplementation(async change => { state = { ...state, revision: 5, decision: change.decision || state.decision, canUndo: true, comparisonRelation: change.relation }; return 5; });
  vi.spyOn(globalApi, "undoReview").mockImplementation(async () => { state = { ...state, revision: 6, decision: "pending", canUndo: false }; return 6; });
  vi.spyOn(globalApi, "prepare").mockResolvedValue({ inspection: {version:1,family:"photo",state:"decoded",validationTool:"test",validationDetail:"Imagem lida",metadataState:"extracted",previewState:"ready",fields:[],tools:[],warnings:[],inspectedAt:"2026-11-22T12:00:00Z",occurrenceId:1},kind:"image" });
  vi.spyOn(globalApi, "release").mockResolvedValue();
});
afterEach(() => { cleanup(); vi.restoreAllMocks(); });
describe("revisão persistente", () => {
  it("atualiza o histórico e desfazer quando a capa ou agrupamento muda fora do painel", async () => {
    const p=props();const view=render(<ContentReview {...p} externalRevision={4}/>);
    await waitFor(()=>expect(screen.getByRole("button",{name:"Desfazer última escolha"})).toBeDisabled());
    state={...state,revision:5,canUndo:true};view.rerender(<ContentReview {...p} externalRevision={5}/>);
    await waitFor(()=>expect(screen.getByRole("button",{name:"Desfazer última escolha"})).toBeEnabled());
  });
  it("salva a decisão com revisão do banco e mantém o conteúdo aberto, permitindo desfazer", async () => {
    const user = userEvent.setup(); render(<ContentReview {...props()} />);
    await waitFor(() => expect(screen.getByRole("button", { name: "Preservar no acervo" })).toBeEnabled());
    await user.click(screen.getByRole("button", { name: "Preservar no acervo" }));
    expect(globalApi.changeReview).toHaveBeenCalledWith({ expectedRevision: 4, contentId: 1, decision: "preserve" });
    await waitFor(() => expect(screen.getByRole("button", { name: /Preservar no acervo/ })).toHaveAttribute("aria-pressed", "true"));
    await user.click(screen.getByRole("button", { name: "Desfazer última escolha" }));
    expect(globalApi.undoReview).toHaveBeenCalledWith(1, 5);
    expect(await screen.findByText("Última escolha desfeita e registrada no histórico.")).toBeInTheDocument();
  });
  it("não mostra sucesso quando o banco rejeita uma revisão atrasada", async () => {
    vi.mocked(globalApi.changeReview).mockRejectedValue(Error("A revisão mudou"));
    const user = userEvent.setup(); render(<ContentReview {...props()} />);
    await waitFor(() => expect(screen.getByRole("button", { name: "Não incluir no acervo" })).toBeEnabled());
    await user.click(screen.getByRole("button", { name: "Não incluir no acervo" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("A revisão mudou");
    expect(screen.queryByText(/Escolha salva/)).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Pendente de decisão/ })).toHaveAttribute("aria-pressed", "true");
  });
  it("expõe a incerteza e abre uma candidata sem mudar a preservação", async () => {
    const user = userEvent.setup(), p = props();
    state.related.items = [{ content: target, decision: "pending", distance: 2, reasons: ["A semelhança não prova que seja a mesma captura."] }];
    render(<ContentReview {...p} />);
    await user.click(await screen.findByRole("button", { name: /edicao.jpg.*Comparar/ }));
    expect(p.onCompared).toHaveBeenCalledWith(target); expect(globalApi.changeReview).not.toHaveBeenCalled();
    expect(screen.getByText("A semelhança não prova que seja a mesma captura.")).toBeInTheDocument();
  });
  it("vincula manualmente sem aprovar descarte e consulta a relação mesmo fora da página de sugestões", async () => {
    const user = userEvent.setup(); render(<ContentReview {...props()} target={target} />);
    const dialog = await screen.findByRole("dialog", { name: "Comparar versões" });
    await waitFor(() => expect(within(dialog).getByRole("button", { name: "Vincular como versões" })).toBeEnabled());
    await user.click(within(dialog).getByRole("button", { name: "Vincular como versões" }));
    expect(globalApi.changeReview).toHaveBeenCalledWith({ expectedRevision: 4, contentId: 1, otherId: 2, relation: "linked" });
    expect(await within(dialog).findByText("Versões vinculadas")).toBeInTheDocument();
    expect(globalApi.review).toHaveBeenCalledWith(1, 0, 2);
  });
  it("interrompe a indexação ao sair da tela, sem disparar o próximo lote", async () => {
    let finish!: (value: { processed: number; skipped: number; next: number }) => void;
    const index = vi.spyOn(globalApi, "indexReview").mockImplementation(() => new Promise(resolve => { finish = resolve; }));
    const user = userEvent.setup(); const view = render(<ContentReview {...props()} />);
    await user.click(screen.getByRole("button", { name: "Atualizar sugestões" }));
    view.unmount(); finish({ processed: 50, skipped: 0, next: 50 });
    await Promise.resolve(); expect(index).toHaveBeenCalledTimes(1);
  });
});
