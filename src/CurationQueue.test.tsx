import {cleanup,render,screen,within,waitFor} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import {afterEach,beforeEach,expect,it,vi} from "vitest";
import CurationQueue from "./CurationQueue";
import {globalApi,type CurationSuggestion,type CurationPreview,type GlobalContent} from "./globalApi";
const content:GlobalContent={id:1,sha256:"a".repeat(64),filename:"reduzida.jpg",copies:20,bytes:1000,decision:"preserve",family:"photo"};
let row:CurationSuggestion,preview:CurationPreview;
beforeEach(()=>{
  row={captureId:10,anchor:content,reason:"resolution",explanation:["A versão indicada tem mais pixels."],cautions:["Compare o conteúdo antes de substituir."],versions:3,copies:20,alreadyExcluded:0,effects:[{content,decision:"exclude"}],cover:2,requiresVisualConfirmation:true,signature:"row-signature"};
  row.replacement={...content,id:2,filename:"original.jpg"};
  preview={revision:7,items:[row],preserve:0,retire:1,preserveBytes:0,signature:"preview-signature"};
  vi.spyOn(globalApi,"curationQueue").mockImplementation(async()=>({revision:7,items:[row],scanned:50,next:50}));
  vi.spyOn(globalApi,"curationPreview").mockImplementation(async()=>preview);
  vi.spyOn(globalApi,"approveCuration").mockResolvedValue(8);
});
afterEach(()=>{cleanup();vi.restoreAllMocks();});
const props=()=>({sourceId:"card",revision:"v1",onChanged:vi.fn(),onOpen:vi.fn()});
it("explica a proposta, mostra os efeitos e exige confirmação de cada substituição",async()=>{
  const user=userEvent.setup(),p=props();render(<CurationQueue {...p}/>);
  await user.click(await screen.findByLabelText("Selecionar proposta reduzida.jpg"));
  await user.click(screen.getByRole("button",{name:"Conferir 1 proposta(s)"}));
  const dialog=await screen.findByRole("dialog",{name:"Conferir propostas do lote"});
  const button=within(dialog).getByRole("button",{name:"Aprovar propostas do lote"});expect(button).toBeDisabled();
  expect(dialog).toHaveTextContent("arquivo mantido no disco");expect(globalApi.approveCuration).not.toHaveBeenCalled();
  expect(dialog).toHaveTextContent("original.jpg permanece preservado e será a capa");
  await user.click(within(dialog).getByRole("checkbox"));await user.click(button);
  expect(globalApi.approveCuration).toHaveBeenCalledWith({expectedRevision:7,sourceId:"card",captureIds:[10],signature:"preview-signature",visuallyConfirmed:true});
  await waitFor(()=>expect(p.onChanged).toHaveBeenCalled());
});
it("preserva os pendentes sem uma confirmação de substituição e mantém erros visíveis",async()=>{
  row.requiresVisualConfirmation=false;row.effects=[{content:{...content,decision:"pending"},decision:"preserve"}];preview.preserve=1;preview.retire=0;
  vi.mocked(globalApi.approveCuration).mockRejectedValue(Error("Os atributos mudaram"));
  const user=userEvent.setup();render(<CurationQueue {...props()}/>);
  await user.click(await screen.findByLabelText("Selecionar propostas disponíveis nesta página"));await user.click(screen.getByRole("button",{name:"Conferir 1 proposta(s)"}));
  const dialog=await screen.findByRole("dialog",{name:"Conferir propostas do lote"});await user.click(within(dialog).getByRole("button",{name:"Aprovar propostas do lote"}));
  expect(await within(dialog).findByRole("alert")).toHaveTextContent("Os atributos mudaram");expect(dialog).toBeInTheDocument();
});
it("permite voltar ao detalhe sem aprovar e limpa seleção ao trocar de motivo",async()=>{
  const user=userEvent.setup(),p=props();render(<CurationQueue {...p}/>);
  await user.click(await screen.findByRole("button",{name:"Abrir captura para conferir"}));expect(p.onOpen).toHaveBeenCalledWith(content);
  await user.click(screen.getByLabelText("Selecionar proposta reduzida.jpg"));await user.selectOptions(screen.getByLabelText("Revisar por motivo"),"edits");
  await waitFor(()=>expect(globalApi.curationQueue).toHaveBeenLastCalledWith("card",0,"edits"));expect(screen.getByRole("button",{name:"Conferir proposta(s)"})).toBeDisabled();expect(globalApi.approveCuration).not.toHaveBeenCalled();
});
it("mantém acesso à próxima página mesmo quando o bloco filtrado está vazio",async()=>{
  vi.mocked(globalApi.curationQueue).mockResolvedValue({revision:7,items:[],scanned:50,next:50});
  const user=userEvent.setup();render(<CurationQueue {...props()}/>);
  await user.click(await screen.findByRole("button",{name:"Próximas sugestões"}));await waitFor(()=>expect(globalApi.curationQueue).toHaveBeenLastCalledWith("card",50,"all"));
});
it("descarta uma aprovação aberta quando chega outra revisão",async()=>{
  const user=userEvent.setup(),p=props();const view=render(<CurationQueue {...p}/>);
  await user.click(await screen.findByLabelText("Selecionar proposta reduzida.jpg"));await user.click(screen.getByRole("button",{name:"Conferir 1 proposta(s)"}));await screen.findByRole("dialog");
  vi.mocked(globalApi.curationQueue).mockResolvedValue({revision:8,items:[row],scanned:50,next:50});
  view.rerender(<CurationQueue {...p} revision="v2"/>);await waitFor(()=>expect(screen.queryByRole("dialog")).not.toBeInTheDocument());expect(globalApi.approveCuration).not.toHaveBeenCalled();
});
it("mantém a revisão aberta enquanto o inventário avança sem mudar decisões",async()=>{
  const user=userEvent.setup(),p=props();const view=render(<CurationQueue {...p}/>);
  await user.click(await screen.findByLabelText("Selecionar proposta reduzida.jpg"));await user.click(screen.getByRole("button",{name:"Conferir 1 proposta(s)"}));await screen.findByRole("dialog");
  const calls=vi.mocked(globalApi.curationQueue).mock.calls.length;
  view.rerender(<CurationQueue {...p} revision="inventory-progress"/>);await waitFor(()=>expect(globalApi.curationQueue).toHaveBeenCalledTimes(calls+1));expect(screen.getByRole("dialog",{name:"Conferir propostas do lote"})).toBeInTheDocument();
});
