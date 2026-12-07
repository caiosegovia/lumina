import {cleanup,render,screen} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import {beforeEach,afterEach,expect,it,vi} from "vitest";
import SourceDiscoveryWorkspace from "./SourceDiscoveryWorkspace";
import {globalApi,type SourceDiscovery} from "./globalApi";
let run:SourceDiscovery;
beforeEach(()=>{run={id:"find",root:"D:\\",state:"completed",createdAt:"2026-11-22T12:00:00Z",folders:2,pending:0,media:5,bytes:5000,skipped:1,errors:0};vi.spyOn(globalApi,"discoveries").mockImplementation(async()=>[{...run}]);vi.spyOn(globalApi,"discoveryFolders").mockResolvedValue({items:[{id:1,path:"D:\\Fotos",name:"Fotos",media:5,bytes:5000,state:"done"}],next:50});vi.spyOn(globalApi,"createDiscovery").mockResolvedValue("find");vi.spyOn(globalApi,"register").mockResolvedValue("new-source");vi.spyOn(globalApi,"resumeDiscovery").mockResolvedValue();vi.spyOn(globalApi,"pause").mockResolvedValue();});
afterEach(()=>{cleanup();vi.restoreAllMocks();});
it("não inicia busca ao abrir; cadastro de uma pasta depende da escolha",async()=>{
 const registered=vi.fn();const user=userEvent.setup();render(<SourceDiscoveryWorkspace onRegistered={registered}/>);await screen.findByText("Fotos");expect(globalApi.createDiscovery).not.toHaveBeenCalled();expect(globalApi.register).not.toHaveBeenCalled();await user.click(screen.getByRole("button",{name:"Cadastrar pasta Fotos"}));expect(globalApi.register).toHaveBeenCalledWith("D:\\Fotos","Fotos");expect(registered).toHaveBeenCalledWith("new-source");
});
it("inicia somente a busca escolhida e pagina resultados",async()=>{
 const user=userEvent.setup();render(<SourceDiscoveryWorkspace onRegistered={vi.fn()}/>);await user.type(screen.getByLabelText("Disco ou pasta para procurar"),"D:\\");await user.click(screen.getByRole("button",{name:"Procurar pastas com mídias"}));expect(globalApi.createDiscovery).toHaveBeenCalledWith("D:\\");await user.click(await screen.findByRole("button",{name:"Mais pastas encontradas"}));expect(globalApi.discoveryFolders).toHaveBeenCalledWith("find",50);expect(globalApi.register).not.toHaveBeenCalled();
});
it("permite pausar e apresenta pastas inacessíveis",async()=>{
 run.state="running";run.errors=1;vi.mocked(globalApi.discoveryFolders).mockResolvedValue({items:[{id:2,path:"D:\\Inacessivel",name:"Inacessivel",media:0,bytes:0,state:"error",lastError:"Sem acesso à pasta"}]});const user=userEvent.setup();render(<SourceDiscoveryWorkspace onRegistered={vi.fn()}/>);await user.click(await screen.findByRole("button",{name:"Pausar busca"}));expect(globalApi.pause).toHaveBeenCalledWith("find");expect(await screen.findByText("Sem acesso à pasta")).toBeVisible();expect(screen.queryByRole("button",{name:/Cadastrar pasta/})).not.toBeInTheDocument();
});
