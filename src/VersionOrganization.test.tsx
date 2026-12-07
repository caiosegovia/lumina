import {cleanup,render,screen,waitFor,within} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import {afterEach,beforeEach,expect,it,vi} from "vitest";
import VersionOrganization from "./VersionOrganization";
import {globalApi,type VersionOrganizationState} from "./globalApi";
const content={id:2,filename:"edit.jpg",bytes:10,sha256:"b",copies:3};
const options={revision:7,tags:[{id:1,name:"Birds"},{id:2,name:"Edited"}],albums:[{id:"manual",name:"Trip",smart:false},{id:"smart",name:"Automatic",smart:true}],devices:[]};
let state:VersionOrganizationState;
beforeEach(()=>{state={revision:7,contentId:2,captureId:10,tags:[{id:1,inherited:true,effective:true}],albums:[]};vi.spyOn(globalApi,"versionOrganization").mockImplementation(async()=>state);vi.spyOn(globalApi,"editVersionOrganization").mockResolvedValue(8);});
afterEach(()=>{cleanup();vi.restoreAllMocks();});
const mount=()=>render(<VersionOrganization content={content} options={options} revision={7} onChanged={vi.fn()}/>);
it("exclui uma tag herdada só desta versão e permite retornar à herança",async()=>{
 const user=userEvent.setup();mount();await screen.findByText("Herdada da captura");state={...state,revision:8,tags:[{id:1,inherited:true,effective:false,exception:false}]};
 await user.click(screen.getByRole("button",{name:"Remover desta versão"}));expect(globalApi.editVersionOrganization).toHaveBeenCalledWith(expect.objectContaining({expectedRevision:7,contentId:2,kind:"tag",tagId:1,mode:"exclude"}));await screen.findByText("Removida nesta versão");
 await user.click(screen.getByRole("button",{name:"Usar regra da captura"}));expect(globalApi.editVersionOrganization).toHaveBeenLastCalledWith(expect.objectContaining({expectedRevision:8,mode:"inherit"}));
});
it("inclui tags e álbuns manuais, sem oferecer coleções automáticas",async()=>{
 const user=userEvent.setup();mount();await screen.findByLabelText("Tag para esta versão");await user.selectOptions(screen.getByLabelText("Tag para esta versão"),"2");await user.click(screen.getByRole("button",{name:"Adicionar tag a esta versão"}));expect(globalApi.editVersionOrganization).toHaveBeenCalledWith(expect.objectContaining({tagId:2,mode:"include"}));
 const select=await screen.findByLabelText("Álbum para esta versão");expect(within(select).queryByRole("option",{name:"Automatic"})).not.toBeInTheDocument();await user.selectOptions(select,"manual");await user.click(screen.getByRole("button",{name:"Adicionar esta versão ao álbum"}));expect(globalApi.editVersionOrganization).toHaveBeenLastCalledWith(expect.objectContaining({albumId:"manual",kind:"album",mode:"include"}));
});
it("mantém um erro de revisão visível e recarrega antes de tentar de novo",async()=>{
 vi.mocked(globalApi.editVersionOrganization).mockRejectedValue(Error("A revisão mudou"));const user=userEvent.setup();mount();await user.click(await screen.findByRole("button",{name:"Remover desta versão"}));expect(await screen.findByRole("alert")).toHaveTextContent("A revisão mudou");expect(screen.queryByText(/Organização desta versão salva/)).not.toBeInTheDocument();state={...state,revision:12};await user.click(screen.getByRole("button",{name:"Recarregar organização da versão"}));await user.click(await screen.findByRole("button",{name:"Remover desta versão"}));expect(globalApi.editVersionOrganization).toHaveBeenLastCalledWith(expect.objectContaining({expectedRevision:12}));
});
it("descarta resposta atrasada ao trocar de versão",async()=>{
 let finish!:(s:VersionOrganizationState)=>void;vi.mocked(globalApi.versionOrganization).mockImplementationOnce(()=>new Promise(resolve=>{finish=resolve;}));const view=mount();state={...state,contentId:3,tags:[]};view.rerender(<VersionOrganization content={{...content,id:3,filename:"other.jpg"}} options={options} revision={7} onChanged={vi.fn()}/>);await screen.findByText("Nenhuma tag associada a esta versão.");finish({...state,contentId:2,tags:[{id:1,inherited:true,effective:true}]});await waitFor(()=>expect(screen.queryByText("Herdada da captura")).not.toBeInTheDocument());
});
