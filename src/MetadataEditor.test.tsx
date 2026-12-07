import {cleanup,render,screen} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import {beforeEach,afterEach,expect,it,vi} from "vitest";
import MetadataEditor from "./MetadataEditor";
import {globalApi,type CatalogMetadataState} from "./globalApi";
const state:CatalogMetadataState={revision:4,overrides:[],history:[]};
beforeEach(()=>{vi.spyOn(globalApi,"metadataState").mockResolvedValue(state);vi.spyOn(globalApi,"changeMetadata").mockResolvedValue({...state,revision:5});});
afterEach(()=>{cleanup();vi.restoreAllMocks();});
it("usar uma data Takeout só preenche o formulário até salvar",async()=>{
 const changed=vi.fn();const user=userEvent.setup();render(<MetadataEditor contentId={7} fields={[{key:"takeoutCapturedAt",label:"Google",value:"2023-11-14T22:13:20+00:00",source:"Takeout",estimated:false}]} onChanged={changed}/>);await user.click(screen.getByRole("button",{name:"Usar data do Google Fotos no formulário"}));expect(globalApi.changeMetadata).not.toHaveBeenCalled();await user.click(screen.getByRole("button",{name:"Salvar data no catálogo"}));expect(globalApi.changeMetadata).toHaveBeenCalledWith({expectedRevision:4,contentId:7,field:"capturedAt",value:"2023-11-14T22:13:20+00:00"});expect(changed).toHaveBeenCalledOnce();
});
it("valida os dois campos GPS e aceita vírgula decimal",async()=>{
 const user=userEvent.setup();render(<MetadataEditor contentId={7} fields={[]} onChanged={vi.fn()}/>);expect(screen.getByRole("button",{name:"Salvar GPS no catálogo"})).toBeDisabled();await user.type(screen.getByLabelText("Latitude do catálogo"),"-22,9");await user.type(screen.getByLabelText("Longitude do catálogo"),"-47,1");await user.click(screen.getByRole("button",{name:"Salvar GPS no catálogo"}));expect(globalApi.changeMetadata).toHaveBeenCalledWith({expectedRevision:4,contentId:7,field:"location",value:{latitude:-22.9,longitude:-47.1}});
});
it("restaura a origem sem apagar arquivos e mantém conflito de revisão visível",async()=>{
 vi.mocked(globalApi.metadataState).mockResolvedValue({...state,overrides:[{field:"capturedAt",value:"2024-01-01T00:00:00",updatedAt:"2026-11-22T12:00:00Z"}]});vi.mocked(globalApi.changeMetadata).mockRejectedValue(Error("As escolhas mudaram; atualize"));const user=userEvent.setup();render(<MetadataEditor contentId={7} fields={[]} onChanged={vi.fn()}/>);await user.click(await screen.findByRole("button",{name:"Restaurar data da fonte"}));expect(globalApi.changeMetadata).toHaveBeenCalledWith({expectedRevision:4,contentId:7,field:"capturedAt",value:null});expect(await screen.findByRole("alert")).toHaveTextContent("As escolhas mudaram");
});
