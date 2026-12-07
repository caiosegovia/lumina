import {cleanup,render,screen,waitFor} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import {afterEach,beforeEach,expect,it,vi} from "vitest";
import CatalogBackupAutomation from "./CatalogBackupAutomation";
import {globalApi,type BackupServiceStatus} from "./globalApi";
const base:BackupServiceStatus={settings:{enabled:false,intervalHours:168,retentionCount:7,remote:false},runs:[]};
beforeEach(()=>{vi.spyOn(globalApi,"backupServiceStatus").mockResolvedValue(base);vi.spyOn(globalApi,"setBackupSettings").mockResolvedValue();vi.spyOn(globalApi,"startScheduledBackup").mockResolvedValue("new");vi.spyOn(globalApi,"resumeScheduledBackup").mockResolvedValue();vi.spyOn(globalApi,"abandonScheduledBackup").mockResolvedValue();vi.spyOn(globalApi,"pause").mockResolvedValue();});
afterEach(()=>{cleanup();vi.restoreAllMocks();});
it("abre desativado e salva frequência, retenção e opção remota sem iniciar upload pela tela",async()=>{
 const user=userEvent.setup();render(<CatalogBackupAutomation onChanged={vi.fn()}/>);const enabled=await screen.findByLabelText("Criar backups periódicos do catálogo");expect(enabled).not.toBeChecked();await user.click(enabled);await user.selectOptions(screen.getByLabelText("Intervalo entre backups"),"24");await user.selectOptions(screen.getByLabelText("Versões automáticas locais a manter"),"3");await user.click(screen.getByLabelText("Proteger também os pacotes no Google Drive"));await user.click(screen.getByRole("button",{name:"Salvar configuração de backup"}));expect(globalApi.setBackupSettings).toHaveBeenCalledWith({enabled:true,intervalHours:24,retentionCount:3,remote:true});expect(globalApi.startScheduledBackup).not.toHaveBeenCalled();
});
it("explica retenção e restauração remota e usa a configuração salva ao criar agora",async()=>{
 const user=userEvent.setup();render(<CatalogBackupAutomation onChanged={vi.fn()}/>);await waitFor(()=>expect(screen.getByRole("button",{name:"Criar backup com a configuração salva"})).toBeEnabled());expect(screen.getByText(/preserva backups manuais/)).toBeInTheDocument();expect(screen.getByText(/baixe seus cinco arquivos/)).toBeInTheDocument();await user.click(screen.getByRole("button",{name:"Criar backup com a configuração salva"}));expect(globalApi.startScheduledBackup).toHaveBeenCalledOnce();
});
it("mantém falha de configuração visível sem anunciar sucesso",async()=>{
 vi.mocked(globalApi.setBackupSettings).mockRejectedValue(Error("Conecte uma conta Google"));const user=userEvent.setup();render(<CatalogBackupAutomation onChanged={vi.fn()}/>);await user.click(await screen.findByRole("button",{name:"Salvar configuração de backup"}));expect(await screen.findByRole("alert")).toHaveTextContent("Conecte uma conta Google");expect(screen.queryByRole("status")).not.toBeInTheDocument();
});
it("retoma ou encerra uma tentativa sem remover seus arquivos",async()=>{
 vi.mocked(globalApi.backupServiceStatus).mockResolvedValue({...base,runs:[{id:"old",state:"incomplete",automatic:true,createdAt:"2026-12-03T12:00:00Z",files:4,verified:3,bytes:1000,acknowledged:800,accountId:"qa",path:"E:\\backup",lastError:"Rede indisponível"}]});
 const user=userEvent.setup();render(<CatalogBackupAutomation onChanged={vi.fn()}/>);await user.click(await screen.findByRole("button",{name:"Retomar backup"}));expect(globalApi.resumeScheduledBackup).toHaveBeenCalledWith("old");await user.click(screen.getByRole("button",{name:"Encerrar tentativa e manter arquivos"}));expect(globalApi.abandonScheduledBackup).toHaveBeenCalledWith("old");expect(await screen.findByRole("status")).toHaveTextContent("arquivos locais e remotos existentes foram mantidos");
});
