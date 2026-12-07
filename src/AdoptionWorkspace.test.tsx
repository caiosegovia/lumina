import {cleanup,render,screen} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import {afterEach,beforeEach,expect,it,vi} from "vitest";
import AdoptionWorkspace from "./AdoptionWorkspace";
import {globalApi,type AdoptionRun} from "./globalApi";

let run:AdoptionRun;
beforeEach(()=>{
  run={id:"adoption",destination:"E:\\Recuperados",name:"Novo acervo",state:"ready",items:2,bytes:2000,checked:0,failed:0,replacing:2,skipped:1,current:false};
  vi.spyOn(globalApi,"adoptions").mockImplementation(async()=>[{...run}]);
  vi.spyOn(globalApi,"adoptionItems").mockResolvedValue({items:[{id:1,filename:"lua.jpg",destination:"Pessoal/lua.jpg",previous:"Disco perdido / Pessoal/lua.jpg",state:"pending"}],next:1});
  vi.spyOn(globalApi,"prepareAdoption").mockResolvedValue("adoption");
  vi.spyOn(globalApi,"startAdoption").mockResolvedValue();
  vi.spyOn(globalApi,"pause").mockResolvedValue();
});
afterEach(()=>{cleanup();vi.restoreAllMocks();});

it("mostra a troca de locais e exige aprovação antes da conferência",async()=>{
  const user=userEvent.setup();render(<AdoptionWorkspace recovery="recovery"/>);
  const button=await screen.findByRole("button",{name:"Aprovar e adotar acervo"});
  expect(button).toBeDisabled();
  expect(await screen.findByText("Local anterior: Disco perdido / Pessoal/lua.jpg")).toBeInTheDocument();
  expect(screen.getByText(/2 locais anteriores/)).toHaveTextContent("1 arquivos recuperados ficaram fora");
  await user.click(screen.getByLabelText("Conferi os locais e autorizo usar estes arquivos como acervo principal."));
  await user.click(button);expect(globalApi.startAdoption).toHaveBeenCalledWith("adoption",true);
});
it("preparar não inicia a adoção e o nome escolhido vai para a proposta",async()=>{
  const user=userEvent.setup();render(<AdoptionWorkspace recovery="recovery"/>);
  await user.clear(screen.getByLabelText("Nome do novo disco do acervo"));
  await user.type(screen.getByLabelText("Nome do novo disco do acervo"),"Disco novo");
  await user.click(screen.getByRole("button",{name:"Preparar adoção do acervo"}));
  expect(globalApi.prepareAdoption).toHaveBeenCalledWith("recovery","Disco novo");
  expect(globalApi.startAdoption).not.toHaveBeenCalled();
});
it("retoma a conferência sem apagar falhas nem pedir nova aprovação",async()=>{
  run.state="incomplete";run.failed=1;run.lastError="Um arquivo mudou";
  vi.mocked(globalApi.adoptionItems).mockResolvedValue({items:[{id:1,filename:"lua.jpg",destination:"lua.jpg",state:"failed",lastError:"O conteúdo diverge"}]});
  const user=userEvent.setup();render(<AdoptionWorkspace recovery="recovery"/>);
  await user.click(await screen.findByRole("button",{name:"Conferir novamente e retomar adoção"}));
  expect(globalApi.startAdoption).toHaveBeenCalledWith("adoption",false);
  expect(await screen.findByText("O conteúdo diverge")).toBeInTheDocument();
});
it("proposta desatualizada não oferece aprovação e a lista tem paginação",async()=>{
  run.state="stale";const user=userEvent.setup();render(<AdoptionWorkspace recovery="recovery"/>);
  expect(await screen.findByText("Prepare uma nova proposta")).toBeInTheDocument();
  expect(screen.queryByRole("button",{name:"Aprovar e adotar acervo"})).not.toBeInTheDocument();
  await user.click(await screen.findByRole("button",{name:"Mais locais"}));
  expect(globalApi.adoptionItems).toHaveBeenCalledWith("adoption",1);
});
