import {cleanup,render,screen,waitFor} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import {afterEach,beforeEach,expect,it,vi} from "vitest";
import RecoveryWorkspace from "./RecoveryWorkspace";
import {globalApi,type GlobalContent,type RecoveryRun} from "./globalApi";
import {api} from "./api";

let run:RecoveryRun;
const content:GlobalContent={id:7,sha256:"a".repeat(64),bytes:1000,filename:"lua.jpg",copies:4,decision:"preserve"};
beforeEach(()=>{
  run={id:"recover",state:"ready",phase:"planning",createdAt:"2026-11-22T12:00:00Z",destination:"E:\\Recuperados",filter:{},items:2,bytes:2000,verified:0,reused:0,failed:0,conflicts:0,received:0};
  vi.spyOn(globalApi,"recoveries").mockImplementation(async()=>[{...run}]);
  vi.spyOn(globalApi,"adoptions").mockResolvedValue([]);
  vi.spyOn(globalApi,"recoveryItems").mockResolvedValue({items:[]});
  vi.spyOn(globalApi,"recoveryCandidates").mockResolvedValue({items:[{content,remotePath:"Pessoal/2023/07/lua.jpg"}]});
  vi.spyOn(globalApi,"createRecovery").mockResolvedValue("new-recovery");
  vi.spyOn(globalApi,"startRecovery").mockResolvedValue();
  vi.spyOn(globalApi,"pause").mockResolvedValue();
  vi.spyOn(api,"chooseFolder").mockResolvedValue("E:\\Destino");
});
afterEach(()=>{cleanup();vi.restoreAllMocks();});

it("prepara a recuperação completa por fonte sem iniciar download",async()=>{
  const user=userEvent.setup();render(<RecoveryWorkspace sourceId="card"/>);
  await user.click(screen.getByRole("button",{name:"Escolher pasta para recuperar"}));
  await user.click(screen.getByRole("button",{name:"Preparar recuperação"}));
  expect(globalApi.createRecovery).toHaveBeenCalledWith("E:\\Destino",{sourceId:"card"});
  expect(globalApi.startRecovery).not.toHaveBeenCalled();
});
it("exige aprovação explícita do destino antes de baixar",async()=>{
  const user=userEvent.setup();render(<RecoveryWorkspace/>);
  const button=await screen.findByRole("button",{name:"Aprovar e recuperar arquivos"});
  expect(button).toBeDisabled();
  expect(screen.getByText("E:\\Recuperados")).toBeInTheDocument();
  await user.click(screen.getByLabelText("Conferi os arquivos e o destino e autorizo iniciar a recuperação."));
  await user.click(button);
  expect(globalApi.startRecovery).toHaveBeenCalledWith("recover",true);
});
it("envia somente os arquivos escolhidos e mantém a lista de cópias disponível",async()=>{
  const user=userEvent.setup();render(<RecoveryWorkspace/>);
  await user.click(screen.getByLabelText("Arquivos escolhidos"));
  await user.click(await screen.findByLabelText("lua.jpg"));
  await user.click(screen.getByRole("button",{name:"Escolher pasta para recuperar"}));
  await user.click(screen.getByRole("button",{name:"Preparar recuperação"}));
  expect(globalApi.createRecovery).toHaveBeenCalledWith("E:\\Destino",{contentIds:[7]});
});
it("período inválido ou seleção vazia não permite preparar",async()=>{
  const user=userEvent.setup();render(<RecoveryWorkspace/>);
  await user.click(screen.getByRole("button",{name:"Escolher pasta para recuperar"}));
  await user.click(screen.getByLabelText("Arquivos escolhidos"));
  expect(screen.getByRole("button",{name:"Preparar recuperação"})).toBeDisabled();
  await user.click(screen.getByLabelText("Um período"));
  expect(screen.getByRole("button",{name:"Preparar recuperação"})).toBeDisabled();
  await user.type(screen.getByLabelText("Data inicial da captura"),"2023-08-01");
  await user.type(screen.getByLabelText("Data final da captura"),"2023-07-01");
  expect(screen.getByRole("alert")).toHaveTextContent("A data inicial");
  expect(screen.getByRole("button",{name:"Preparar recuperação"})).toBeDisabled();
});
it("bytes recebidos não anunciam recuperação concluída",async()=>{
  run.state="running";run.phase="downloading";run.received=2000;
  render(<RecoveryWorkspace/>);
  expect(await screen.findByText("Arquivos recuperados com conteúdo conferido: 0/2")).toBeInTheDocument();
  expect(screen.queryByText("Arquivos recuperados e conferidos")).not.toBeInTheDocument();
});
it("retoma sem repetir a aprovação e mantém falhas visíveis",async()=>{
  run.state="incomplete";run.phase="downloading";
  vi.mocked(globalApi.startRecovery).mockRejectedValue(Error("Reconecte a conta correspondente"));
  const user=userEvent.setup();render(<RecoveryWorkspace/>);
  await user.click(await screen.findByRole("button",{name:"Retomar recuperação"}));
  expect(globalApi.startRecovery).toHaveBeenCalledWith("recover",false);
  await waitFor(()=>expect(screen.getByRole("alert")).toHaveTextContent("Reconecte a conta correspondente"));
});
it("explica conflitos e arquivos reutilizados sem oferecer substituição",async()=>{
  run.state="completed";run.verified=2;run.conflicts=1;run.reused=1;
  vi.mocked(globalApi.recoveryItems).mockResolvedValue({items:[{id:1,content,state:"verified",destination:"Pessoal/lua__recuperado.jpg",received:1000,conflict:true}]});
  render(<RecoveryWorkspace/>);
  expect(await screen.findByText(/O arquivo que já existia foi mantido/)).toBeInTheDocument();
  expect(screen.getByText("Pessoal/lua__recuperado.jpg")).toBeInTheDocument();
  expect(screen.queryByRole("button",{name:/Substituir|Excluir/})).not.toBeInTheDocument();
});
