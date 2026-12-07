import {cleanup,render,screen,waitFor} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import {afterEach,beforeEach,expect,it,vi} from "vitest";
import GlobalProtection from "./GlobalProtection";
import {globalApi} from "./globalApi";

beforeEach(()=>{
 vi.spyOn(globalApi,"backupServiceStatus").mockResolvedValue({settings:{enabled:false,intervalHours:168,retentionCount:7,remote:false},runs:[]});
 vi.spyOn(globalApi,"maintenanceStatus").mockResolvedValue({settings:{enabled:true,intervalDays:30,remote:false,notifications:true},runs:[]});
 vi.spyOn(globalApi,"recoveredArchives").mockResolvedValue([]);
 vi.spyOn(globalApi,"catalogBackups").mockResolvedValue([]);vi.spyOn(globalApi,"driveSetup").mockResolvedValue({appConfigured:false,accountAuthorized:false});
 vi.spyOn(globalApi,"driveRuns").mockResolvedValue([]);vi.spyOn(globalApi,"driveRunItems").mockResolvedValue({items:[]});
 vi.spyOn(globalApi,"recoveries").mockResolvedValue([]);vi.spyOn(globalApi,"recoveryCandidates").mockResolvedValue({items:[]});
 vi.spyOn(globalApi,"createCatalogBackup").mockResolvedValue({id:"backup",createdAt:"2026-11-22T12:00:00Z",bytes:4096,path:"E:\\backup"});
 vi.spyOn(globalApi,"verifyCatalogBackup").mockResolvedValue({catalogId:"catalog",schema:6,contents:12,captures:9,decisions:6});
 vi.spyOn(globalApi,"importDriveClient").mockResolvedValue({appConfigured:true,accountAuthorized:false});
 vi.spyOn(globalApi,"connectDrive").mockResolvedValue();vi.spyOn(globalApi,"cancelDriveLogin").mockResolvedValue();vi.spyOn(globalApi,"refreshDriveAccount").mockResolvedValue({appConfigured:true,accountAuthorized:true});vi.spyOn(globalApi,"disconnectDrive").mockResolvedValue({appConfigured:true,accountAuthorized:false});
});afterEach(()=>{cleanup();vi.restoreAllMocks();});
it("cria um backup versionado sem anunciar proteção das mídias",async()=>{
 const user=userEvent.setup();render(<GlobalProtection/>);await user.click(screen.getByRole("button",{name:"Criar backup versionado do catálogo"}));
 expect(globalApi.createCatalogBackup).toHaveBeenCalledWith();expect(await screen.findByRole("status")).toHaveTextContent("criado e conferido");
 expect(screen.getByText(/Nenhum arquivo das fontes foi liberado/)).toBeInTheDocument();
});
it("abre a autorização e permite cancelar enquanto aguarda o navegador",async()=>{
 let state={appConfigured:true,accountAuthorized:false,authState:"idle"};vi.mocked(globalApi.driveSetup).mockImplementation(async()=>({...state}));vi.mocked(globalApi.connectDrive).mockImplementation(async()=>{state={...state,authState:"waiting"};});
 const user=userEvent.setup();render(<GlobalProtection/>);await waitFor(()=>expect(screen.getByRole("button",{name:"Conectar conta Google"})).toBeEnabled());await user.click(screen.getByRole("button",{name:"Conectar conta Google"}));
 expect(await screen.findByText("Aguardando autorização no navegador")).toBeInTheDocument();await user.click(screen.getByRole("button",{name:"Cancelar conexão com o Google"}));expect(globalApi.cancelDriveLogin).toHaveBeenCalledOnce();
 expect(globalApi.createCatalogBackup).not.toHaveBeenCalled();
});
it("mostra a conta e a cota conferida sem anunciar proteção das mídias",async()=>{
 vi.mocked(globalApi.driveSetup).mockResolvedValue({appConfigured:true,accountAuthorized:true,authState:"connected",account:{name:"Conta QA",total:400000000000,used:185000000000,available:215000000000,checkedAt:"2026-11-22T12:00:00Z"}});
 const user=userEvent.setup();render(<GlobalProtection/>);expect(await screen.findByText("Conta QA")).toBeInTheDocument();expect(screen.getByText("Conta conectada")).toBeInTheDocument();expect(screen.queryByRole("button",{name:"Conectar conta Google"})).not.toBeInTheDocument();await user.click(screen.getByRole("button",{name:"Desconectar conta neste computador"}));expect(globalApi.disconnectDrive).toHaveBeenCalledOnce();
});
it("uma configuração de Drive ilegível não esconde os backups do catálogo",async()=>{
 vi.mocked(globalApi.driveSetup).mockRejectedValue(Error("Configuração protegida indisponível"));vi.mocked(globalApi.catalogBackups).mockResolvedValue([{id:"saved",path:"E:\\saved",bytes:1000,createdAt:"2026-11-22T12:00:00Z"}]);render(<GlobalProtection/>);expect(await screen.findByRole("button",{name:"Conferir este backup"})).toBeInTheDocument();expect(await screen.findByRole("alert")).toHaveTextContent("Configuração protegida indisponível");
});
it("exporta para a pasta informada e mantém a verificação separada da restauração",async()=>{
 const user=userEvent.setup();render(<GlobalProtection/>);await user.type(screen.getByLabelText("Pasta para exportação"),"E:\\Organizacao");await user.click(screen.getByRole("button",{name:"Exportar catálogo e organização"}));
 expect(globalApi.createCatalogBackup).toHaveBeenCalledWith("E:\\Organizacao");await user.type(screen.getByLabelText("Pasta do pacote de backup"),"E:\\backup");await user.click(screen.getByRole("button",{name:"Conferir pacote"}));
 expect(await screen.findByText(/Pacote íntegro: 12 conteúdos/)).toBeInTheDocument();expect(screen.queryByRole("button",{name:/Restaurar|Excluir/})).not.toBeInTheDocument();
});
it("uma credencial importada não autoriza a conta nem comprova uma cópia remota",async()=>{
 const user=userEvent.setup();render(<GlobalProtection/>);await user.type(screen.getByLabelText("Arquivo JSON de credencial desktop"),"C:\\Downloads\\desktop.json");await user.click(screen.getByRole("button",{name:"Importar credencial do aplicativo"}));
 expect(globalApi.importDriveClient).toHaveBeenCalledWith("C:\\Downloads\\desktop.json");await waitFor(()=>expect(screen.getByRole("status")).toHaveTextContent("A autorização da conta será uma etapa separada"));
 expect(screen.getByText("Conta ainda não conectada")).toBeInTheDocument();
});
it("falha na conferência permanece visível e não exibe pacote íntegro",async()=>{
 vi.mocked(globalApi.verifyCatalogBackup).mockRejectedValue(Error("O arquivo não corresponde ao hash do backup"));const user=userEvent.setup();render(<GlobalProtection/>);await user.type(screen.getByLabelText("Pasta do pacote de backup"),"E:\\backup");await user.click(screen.getByRole("button",{name:"Conferir pacote"}));
 expect(await screen.findByRole("alert")).toHaveTextContent("não corresponde ao hash");expect(screen.queryByText(/Pacote íntegro/)).not.toBeInTheDocument();
});
