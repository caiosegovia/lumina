import {cleanup,render,screen} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import {afterEach,beforeEach,expect,it,vi} from "vitest";
import VersionProposal from "./VersionProposal";
import {globalApi,type GlobalContent,type VersionProposal as Proposal} from "./globalApi";
let proposal:Proposal;
const left:GlobalContent={id:1,filename:"reduzida.jpg",bytes:1000,copies:3,sha256:"a".repeat(64),family:"photo"};
const right={...left,id:2,filename:"original.jpg"};
const props=()=>({left,right,revision:4,decisions:["preserve","preserve"] as ["preserve","preserve"],onPreserve:vi.fn(),onChanged:vi.fn()});
beforeEach(()=>{
  proposal={revision:4,preferred:2,previous:1,canReplace:true,reasons:["Mais pixels na mesma proporção"],cautions:["Confira o conteúdo na comparação"],attributes:[{key:"width",label:"Largura (px)",left:1000,right:4000,leftEstimated:false,rightEstimated:false}]};
  vi.spyOn(globalApi,"versionProposal").mockImplementation(async()=>({...proposal}));
  vi.spyOn(globalApi,"replaceVersion").mockResolvedValue(5);
});
afterEach(()=>{cleanup();vi.restoreAllMocks();});
it("expõe os atributos, o efeito e exige conferência visual explícita",async()=>{
  const user=userEvent.setup(),p=props();render(<VersionProposal {...p}/>);
  const button=await screen.findByRole("button",{name:"Substituir versão atual no catálogo"});
  expect(button).toBeDisabled();expect(screen.getByRole("cell",{name:"4000"})).toBeInTheDocument();
  expect(screen.getByText(/arquivo anterior permanece no disco e sua remoção exige/)).toBeInTheDocument();
  await user.click(screen.getByLabelText("Conferi que as duas versões mantêm o mesmo conteúdo, recorte e tratamento."));
  await user.click(button);expect(globalApi.replaceVersion).toHaveBeenCalledWith(4,1,2,true);expect(p.onChanged).toHaveBeenCalled();
});
it("propõe preservar a nova versão antes de centralizar e substituir",async()=>{
  proposal.canReplace=false;proposal.cautions=["Centralize a nova versão primeiro"];
  const user=userEvent.setup(),p=props();render(<VersionProposal {...p} decisions={["preserve","pending"]}/>);
  await user.click(await screen.findByRole("button",{name:"Preservar a versão indicada"}));
  expect(p.onPreserve).toHaveBeenCalledWith(2);expect(globalApi.replaceVersion).not.toHaveBeenCalled();
  expect(screen.queryByRole("button",{name:"Substituir versão atual no catálogo"})).not.toBeInTheDocument();
});
it("preserva o erro de revisão e exige nova confirmação para tentar outra vez",async()=>{
  vi.mocked(globalApi.replaceVersion).mockRejectedValue(Error("A revisão mudou"));
  const user=userEvent.setup();render(<VersionProposal {...props()}/>);
  await user.click(await screen.findByLabelText("Conferi que as duas versões mantêm o mesmo conteúdo, recorte e tratamento."));
  await user.click(screen.getByRole("button",{name:"Substituir versão atual no catálogo"}));
  expect(await screen.findByRole("alert")).toHaveTextContent("A revisão mudou");
  expect(screen.getByRole("button",{name:"Substituir versão atual no catálogo"})).toBeDisabled();
});
it("mostra estimativas e protege edições sem oferecer substituição",async()=>{
  proposal.preferred=undefined;proposal.canReplace=false;proposal.cautions=["Preservar original e edição"];
  proposal.attributes=[{key:"capturedAt",label:"Data de captura",left:"2023-01-01",leftEstimated:true,rightEstimated:false}];
  render(<VersionProposal {...props()}/>);
  expect(await screen.findByRole("cell",{name:"2023-01-01 (estimativa)"})).toBeInTheDocument();
  expect(screen.getByRole("cell",{name:"Não informado"})).toBeInTheDocument();
  expect(screen.queryByRole("checkbox")).not.toBeInTheDocument();
});
it("explica o indício de recorte e mantém a edição fora da substituição",async()=>{
  proposal.preferred=undefined;proposal.canReplace=false;
  proposal.visual={classification:"possible_crop",label:"Possível versão com recorte",detail:"O recorte pode ser uma edição relevante; confira e preserve até decidir.",colorDifference:.02,structureDifference:.1,limited:false};
  render(<VersionProposal {...props()}/>);
  expect(await screen.findByRole("region",{name:"Indícios visuais das prévias"})).toHaveTextContent("Possível versão com recorte");
  expect(screen.getByText(/Análise aproximada de prévias reduzidas/)).toBeInTheDocument();
  expect(screen.queryByRole("button",{name:"Substituir versão atual no catálogo"})).not.toBeInTheDocument();
});
