import {cleanup,render,screen,waitFor} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import {afterEach,beforeEach,expect,it,vi} from "vitest";
import DesktopControls from "./DesktopControls";
import {globalApi,type DesktopStatus} from "./globalApi";
let status:DesktopStatus;
beforeEach(()=>{
  status={trayAvailable:true,working:true,exiting:false,hidden:false,sleepPrevented:true};
  vi.spyOn(globalApi,"desktopStatus").mockImplementation(async()=>({...status}));
  vi.spyOn(globalApi,"hideDesktop").mockResolvedValue();
  vi.spyOn(globalApi,"workSettings").mockResolvedValue({resourceProfile:"balanced"});
  vi.spyOn(globalApi,"setWorkSettings").mockImplementation(async resourceProfile=>({resourceProfile}));
  vi.spyOn(globalApi,"quitDesktop").mockImplementation(async()=>{status.exiting=true;});
});
afterEach(()=>{cleanup();vi.restoreAllMocks();});
it("ocultar mantém a execução sem solicitar saída",async()=>{
  const user=userEvent.setup();render(<DesktopControls/>);
  await user.click(await screen.findByRole("button",{name:"Ocultar na bandeja"}));
  expect(globalApi.hideDesktop).toHaveBeenCalledOnce();
  expect(globalApi.quitDesktop).not.toHaveBeenCalled();
  expect(screen.getByText(/Suspensão automática evitada/)).toBeInTheDocument();
});
it("sair é explícito e apresenta o encerramento sem pedir nova confirmação",async()=>{
  const user=userEvent.setup();render(<DesktopControls/>);
  await user.click(await screen.findByRole("button",{name:"Sair do Lumina"}));
  expect(globalApi.quitDesktop).toHaveBeenCalledOnce();
  expect(await screen.findByRole("dialog",{name:"Encerrando o Lumina"})).toBeInTheDocument();
  await user.keyboard("{Escape}");
  expect(screen.getByRole("dialog",{name:"Encerrando o Lumina"})).toBeInTheDocument();
});
it("bandeja indisponível não oferece ocultar nem afirma proteção contra suspensão",async()=>{
  status.trayAvailable=false;status.sleepPrevented=false;
  render(<DesktopControls/>);
  expect(await screen.findByRole("button",{name:"Ocultar na bandeja"})).toBeDisabled();
  expect(screen.getByText(/Bandeja indisponível/)).toBeInTheDocument();
  expect(screen.queryByText(/Suspensão automática evitada/)).not.toBeInTheDocument();
});
it("falha em ocultar fica visível e não encerra o aplicativo",async()=>{
  vi.mocked(globalApi.hideDesktop).mockRejectedValue(Error("A bandeja não está disponível"));
  const user=userEvent.setup();render(<DesktopControls/>);
  await user.click(await screen.findByRole("button",{name:"Ocultar na bandeja"}));
  await waitFor(()=>expect(screen.getByRole("alert")).toHaveTextContent("A bandeja não está disponível"));
  expect(globalApi.quitDesktop).not.toHaveBeenCalled();
});
it("troca o modo de processamento sem reiniciar ou interromper o trabalho",async()=>{
  const user=userEvent.setup();render(<DesktopControls/>);await user.selectOptions(await screen.findByRole("combobox",{name:"Modo de processamento"}),"economy");expect(globalApi.setWorkSettings).toHaveBeenCalledWith("economy");expect(globalApi.quitDesktop).not.toHaveBeenCalled();expect(globalApi.hideDesktop).not.toHaveBeenCalled();
});
