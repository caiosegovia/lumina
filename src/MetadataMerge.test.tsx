import {cleanup,render,screen,waitFor} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import {afterEach,beforeEach,expect,it,vi} from "vitest";
import MetadataMerge from "./MetadataMerge";
import {globalApi,type GlobalContent,type MetadataMergeProposal} from "./globalApi";
const left:GlobalContent={id:1,sha256:"a".repeat(64),filename:"reduzida.jpg",copies:2,bytes:1000};
const right={...left,id:2,filename:"original.jpg"};let proposal:MetadataMergeProposal;
beforeEach(()=>{
  proposal={revision:7,target:right,donor:left,signature:"proof",manualFields:[],fields:[{key:"location",label:"Localização (GPS)",value:{latitude:0,longitude:-46.6},sources:[{key:"latitude",label:"Latitude",value:0,source:"EXIF GPS",estimated:false}],conflict:false,suggested:true},{key:"model",label:"Equipamento",current:"DJI Mini 3",value:"DJI Mini 2",sources:[],conflict:true,suggested:false}]};
  vi.spyOn(globalApi,"metadataMergeProposal").mockImplementation(async()=>proposal);
  vi.spyOn(globalApi,"metadataState").mockResolvedValue({revision:7,overrides:[],history:[]});
  vi.spyOn(globalApi,"mergeMetadata").mockResolvedValue(8);vi.spyOn(globalApi,"undoMetadataMerge").mockResolvedValue(8);
});
afterEach(()=>{cleanup();vi.restoreAllMocks();});
it("seleciona apenas os complementos e pede escolha explícita nos conflitos",async()=>{
  const user=userEvent.setup(),changed=vi.fn();render(<MetadataMerge left={left} right={right} onChanged={changed}/>);
  expect(await screen.findByLabelText("Localização (GPS)")).toBeChecked();expect(screen.getByLabelText("Equipamento")).not.toBeChecked();expect(screen.getByText(/Informações diferentes/)).toBeInTheDocument();
  await user.click(screen.getByRole("button",{name:"Aplicar campos selecionados no catálogo"}));
  expect(globalApi.mergeMetadata).toHaveBeenCalledWith({expectedRevision:7,target:2,donor:1,fields:["location"],signature:"proof"});await waitFor(()=>expect(changed).toHaveBeenCalled());
});
it("permite resolver o conflito e inverter a direção sem alterar arquivos",async()=>{
  const user=userEvent.setup();render(<MetadataMerge left={left} right={right} onChanged={vi.fn()}/>);
  await user.click(await screen.findByLabelText("Equipamento"));await user.click(screen.getByRole("button",{name:"Aplicar campos selecionados no catálogo"}));
  expect(globalApi.mergeMetadata).toHaveBeenCalledWith(expect.objectContaining({fields:["location","model"]}));
  await user.selectOptions(screen.getByLabelText("Aplicar informações em"),"1");await waitFor(()=>expect(globalApi.metadataMergeProposal).toHaveBeenLastCalledWith(1,2));
});
it("deixa o erro de evidência visível e retira a seleção até nova revisão",async()=>{
  vi.mocked(globalApi.mergeMetadata).mockRejectedValue(Error("Os metadados mudaram"));const user=userEvent.setup();render(<MetadataMerge left={left} right={right} onChanged={vi.fn()}/>);
  await user.click(await screen.findByRole("button",{name:"Aplicar campos selecionados no catálogo"}));expect(await screen.findByRole("alert")).toHaveTextContent("Os metadados mudaram");expect(screen.getByRole("button",{name:"Aplicar campos selecionados no catálogo"})).toBeDisabled();
});
it("oferece desfazer apenas quando a última alteração foi uma conciliação",async()=>{
  vi.mocked(globalApi.metadataState).mockResolvedValue({revision:7,overrides:[],history:[{id:1,field:"reconciled",createdAt:"now"}]});
  const user=userEvent.setup();render(<MetadataMerge left={left} right={right} onChanged={vi.fn()}/>);
  await user.click(await screen.findByRole("button",{name:"Desfazer última conciliação"}));expect(globalApi.undoMetadataMerge).toHaveBeenCalledWith(2,7);
});
