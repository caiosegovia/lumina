import {cleanup,render,screen} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import {afterEach,beforeEach,expect,it,vi} from "vitest";
import IntegrityWorkspace from "./IntegrityWorkspace";
import {globalApi,type MaintenanceStatus} from "./globalApi";
let status:MaintenanceStatus;
beforeEach(()=>{
 status={settings:{enabled:true,intervalDays:30,remote:false,notifications:true},runs:[]};
 vi.spyOn(globalApi,"maintenanceStatus").mockImplementation(async()=>structuredClone(status));
 vi.spyOn(globalApi,"setMaintenance").mockResolvedValue();vi.spyOn(globalApi,"startIntegrity").mockResolvedValue("check");vi.spyOn(globalApi,"resumeIntegrity").mockResolvedValue();vi.spyOn(globalApi,"pause").mockResolvedValue();
 vi.spyOn(globalApi,"integrityItems").mockResolvedValue({items:[]});
});
afterEach(()=>{cleanup();vi.restoreAllMocks();});
it("permite escolher periodicidade e nuvem sem iniciar tarefas ao salvar",async()=>{
 const user=userEvent.setup();render(<IntegrityWorkspace/>);
 await user.selectOptions(await screen.findByLabelText("Intervalo entre conferências"),"7");
 await user.click(screen.getByLabelText("Incluir a conferência das cópias do Drive"));
 await user.click(screen.getByRole("button",{name:"Salvar preferências de conferência e avisos"}));
 expect(globalApi.setMaintenance).toHaveBeenCalledWith({enabled:true,intervalDays:7,remote:true,notifications:true});expect(globalApi.startIntegrity).not.toHaveBeenCalled();
});
it("só confere o Drive quando incluído explicitamente",async()=>{
 const user=userEvent.setup();render(<IntegrityWorkspace/>);
 await user.click(await screen.findByRole("button",{name:"Conferir acervo agora"}));expect(globalApi.startIntegrity).toHaveBeenCalledWith(false);
 await user.click(screen.getByLabelText("Incluir a conferência das cópias do Drive"));await user.click(screen.getByRole("button",{name:"Conferir acervo agora e incluir Drive"}));expect(globalApi.startIntegrity).toHaveBeenLastCalledWith(true);
});
it("separa saúde física e remota e mantém a falha visível ao retomar",async()=>{
 status.runs=[{id:"check",state:"incomplete",remote:true,automatic:false,createdAt:"2026-11-22T12:00:00Z",items:1,verified:1,unavailable:0,remoteVerified:0,remotePending:1}];
 vi.mocked(globalApi.integrityItems).mockResolvedValue({items:[{id:1,content:{id:1,filename:"lua.jpg",bytes:1000,sha256:"a".repeat(64),copies:1},physical:"verified",remote:"unavailable",lastError:"Conecte a conta Google"}]});
 const user=userEvent.setup();render(<IntegrityWorkspace/>);
 expect(await screen.findByText("Disco: Conteúdo conferido · Drive: Pendente")).toBeInTheDocument();
 expect(screen.getByText("Conecte a conta Google")).toBeInTheDocument();
 await user.click(screen.getByRole("button",{name:"Retomar e conferir novamente"}));expect(globalApi.resumeIntegrity).toHaveBeenCalledWith("check");
});
