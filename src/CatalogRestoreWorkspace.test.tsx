import {cleanup,render,screen} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import {beforeEach,afterEach,expect,it,vi} from "vitest";
import CatalogRestoreWorkspace from "./CatalogRestoreWorkspace";
import {globalApi,type CatalogRestore} from "./globalApi";
const plan:CatalogRestore={id:"plan",createdAt:"2026-11-22T12:00:00Z",backupDate:"2026-10-02T12:00:00Z",contents:10,captures:8,decisions:6,pendingRestart:false};
beforeEach(()=>{vi.spyOn(globalApi,"pendingCatalogRestore").mockResolvedValue(null);vi.spyOn(globalApi,"prepareCatalogRestore").mockResolvedValue(plan);vi.spyOn(globalApi,"approveCatalogRestore").mockResolvedValue({...plan,pendingRestart:true,rollback:"E:\\backup"});vi.spyOn(globalApi,"quitDesktop").mockResolvedValue();vi.spyOn(globalApi,"cancelCatalogRestore").mockResolvedValue();});
afterEach(()=>{cleanup();vi.restoreAllMocks();});
it("prepara e mostra o alcance sem restaurar nem sair",async()=>{
 const user=userEvent.setup();render(<CatalogRestoreWorkspace/>);await user.type(screen.getByLabelText("Pacote para restaurar"),"E:\\Pacote");await user.click(screen.getByRole("button",{name:"Preparar restauração do catálogo"}));expect(await screen.findByText("10 conteúdos · 8 capturas · 6 decisões de preservação.")).toBeVisible();expect(screen.getByRole("button",{name:"Aprovar restauração na próxima abertura"})).toBeDisabled();expect(globalApi.approveCatalogRestore).not.toHaveBeenCalled();expect(globalApi.quitDesktop).not.toHaveBeenCalled();
});
it("aprova explicitamente e só encerra pelo botão do usuário",async()=>{
 const user=userEvent.setup();render(<CatalogRestoreWorkspace/>);await user.type(screen.getByLabelText("Pacote para restaurar"),"E:\\Pacote");await user.click(screen.getByRole("button",{name:"Preparar restauração do catálogo"}));await user.click(await screen.findByLabelText("Conferi esta versão e quero usá-la na próxima abertura."));await user.click(screen.getByRole("button",{name:"Aprovar restauração na próxima abertura"}));expect(await screen.findByRole("dialog",{name:"Restauração pronta para aplicar"})).toBeVisible();expect(globalApi.approveCatalogRestore).toHaveBeenCalledWith("plan");expect(globalApi.quitDesktop).not.toHaveBeenCalled();await user.click(screen.getByRole("button",{name:"Sair para aplicar a restauração"}));expect(globalApi.quitDesktop).toHaveBeenCalledOnce();
});
it("pacote adulterado não oferece aprovação",async()=>{
 vi.mocked(globalApi.prepareCatalogRestore).mockRejectedValue(Error("O banco não corresponde ao hash"));const user=userEvent.setup();render(<CatalogRestoreWorkspace/>);await user.type(screen.getByLabelText("Pacote para restaurar"),"E:\\Pacote");await user.click(screen.getByRole("button",{name:"Preparar restauração do catálogo"}));expect(await screen.findByRole("alert")).toHaveTextContent("hash");expect(screen.queryByRole("button",{name:"Aprovar restauração na próxima abertura"})).not.toBeInTheDocument();
});
it("cancela uma preparação aprovada sem trocar o catálogo atual ou sair",async()=>{
 vi.mocked(globalApi.pendingCatalogRestore).mockResolvedValue({...plan,pendingRestart:true});const user=userEvent.setup();render(<CatalogRestoreWorkspace/>);await user.click(await screen.findByRole("button",{name:"Cancelar restauração e manter catálogo atual"}));expect(globalApi.cancelCatalogRestore).toHaveBeenCalledOnce();expect(screen.queryByRole("dialog")).not.toBeInTheDocument();expect(globalApi.quitDesktop).not.toHaveBeenCalled();
});
