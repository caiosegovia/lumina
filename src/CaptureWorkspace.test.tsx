import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import CaptureWorkspace from "./CaptureWorkspace";
import { globalApi, type CaptureSummary } from "./globalApi";
const original={id:1,sha256:"a".repeat(64),filename:"original.jpg",bytes:24000,copies:5,family:"photo",decision:"pending" as const};
const edition={...original,id:2,filename:"edicao.jpg"};
const captures:CaptureSummary[]=[{id:10,preferred:original,versions:2,copies:7,pending:2,preserved:0},{id:20,preferred:{...original,id:3,filename:"outra.jpg"},versions:1,copies:1,pending:1,preserved:0}];
beforeEach(()=>{
 vi.spyOn(globalApi,"captures").mockResolvedValue({items:captures});
 vi.spyOn(globalApi,"capture").mockResolvedValue({id:10,preferred:1,revision:7,members:{items:[original,edition]},legacyConflicts:0});
 vi.spyOn(globalApi,"review").mockResolvedValue({revision:7,decision:"pending",related:{items:[]},indexed:0,eligible:2,canUndo:false});vi.spyOn(globalApi,"reviewHistory").mockResolvedValue({items:[]});
 vi.spyOn(globalApi,"prepare").mockResolvedValue({kind:"image",inspection:{version:1,family:"photo",state:"decoded",validationTool:"test",validationDetail:"Imagem lida",metadataState:"extracted",previewState:"ready",fields:[],tools:[],warnings:[],inspectedAt:"2026-11-22T12:00:00Z",occurrenceId:1}});vi.spyOn(globalApi,"release").mockResolvedValue();
 vi.spyOn(globalApi,"batchPreview").mockResolvedValue({revision:7,captures:2,contents:3,bytes:72000,previouslyPreserved:0,previouslyExcluded:1,examples:["original.jpg","edicao.jpg","outra.jpg"]});vi.spyOn(globalApi,"batchChange").mockResolvedValue(8);vi.spyOn(globalApi,"organize").mockResolvedValue(8);
});
afterEach(()=>{cleanup();vi.restoreAllMocks();});
it("abre uma captura com versões selecionáveis e distingue capa de preservação",async()=>{
 const user=userEvent.setup();render(<CaptureWorkspace sourceId="card" revision="0" onChanged={vi.fn()}/>);
 await user.click(await screen.findByRole("button",{name:/original.jpg.*2 versão/}));
 const versions=await screen.findByRole("group",{name:"Versões desta captura"});
 await user.click(within(versions).getByRole("button",{name:/edicao.jpg/}));
 await user.click(screen.getByRole("button",{name:"Usar esta versão como capa"}));
 expect(globalApi.organize).toHaveBeenCalledWith({expectedRevision:7,contentId:2,action:"cover",captureIds:[]});expect(globalApi.batchChange).not.toHaveBeenCalled();
});
it("confere o alcance de um lote antes de aplicar a escolha",async()=>{
 const user=userEvent.setup();render(<CaptureWorkspace revision="0" onChanged={vi.fn()}/>);
 await user.click(await screen.findByLabelText("Selecionar capturas desta página"));
 await user.click(screen.getByRole("button",{name:"Preservar todas as versões"}));
 const dialog=await screen.findByRole("dialog",{name:"Confirmar escolha em lote"});
 expect(dialog).toHaveTextContent("3 versões de 2 capturas");expect(globalApi.batchChange).not.toHaveBeenCalled();
 await user.click(within(dialog).getByRole("button",{name:"Aplicar escolha às versões"}));
 expect(globalApi.batchChange).toHaveBeenCalledWith(7,[10,20],"preserve");await waitFor(()=>expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
});
it("propõe burst como agrupamento de capturas com confirmação própria",async()=>{
 const user=userEvent.setup();render(<CaptureWorkspace revision="0" onChanged={vi.fn()}/>);
 await user.click(await screen.findByLabelText("Selecionar capturas desta página"));await user.click(screen.getByRole("button",{name:"Agrupar como burst"}));
 const dialog=await screen.findByRole("dialog",{name:"Confirmar burst"});expect(globalApi.organize).not.toHaveBeenCalled();
 await user.click(within(dialog).getByRole("button",{name:"Agrupar e preservar capturas"}));expect(globalApi.organize).toHaveBeenCalledWith({expectedRevision:7,contentId:1,captureIds:[10,20],action:"burst"});
});
it("limpa a seleção ao trocar de fila sem perder a referência aberta",async()=>{
 const user=userEvent.setup();render(<CaptureWorkspace sourceId="card" revision="0" onChanged={vi.fn()}/>);
 await user.click(await screen.findByLabelText("Selecionar capturas desta página"));await user.click(screen.getByRole("button",{name:"Pendentes"}));
 await waitFor(()=>expect(globalApi.captures).toHaveBeenLastCalledWith("card",0,"pending"));expect(screen.queryByRole("button",{name:"Preservar todas as versões"})).not.toBeInTheDocument();
});
