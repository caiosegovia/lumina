import {cleanup,render,screen,waitFor} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import {afterEach,beforeEach,expect,it,vi} from "vitest";
import SourceWorkflow from "./SourceWorkflow";
import {globalApi,type CurationSuggestion} from "./globalApi";

vi.mock("./SourceMediaDetails",()=>({ContentThumbnail:()=> <span>Foto</span>}));
const content={id:1,sha256:"a".repeat(64),filename:"nova.jpg",bytes:100,copies:1};
const simple:CurationSuggestion={captureId:1,anchor:content,reason:"single",explanation:[],cautions:[],versions:1,copies:1,alreadyExcluded:0,effects:[{content,decision:"preserve"}],requiresVisualConfirmation:false,signature:"one"};
const uncertain:CurationSuggestion={...simple,captureId:2,anchor:{...content,id:2,filename:"revisar.jpg"},reason:"uncertain",effects:[],nextStep:"Compare as versões"};
beforeEach(()=>{
 vi.spyOn(globalApi,"curationQueue").mockResolvedValue({revision:3,items:[simple,uncertain],scanned:2});
 vi.spyOn(globalApi,"curationPreview").mockResolvedValue({revision:3,items:[simple],preserve:1,retire:0,preserveBytes:100,signature:"snapshot"});
 vi.spyOn(globalApi,"approveCuration").mockResolvedValue(4);
 vi.spyOn(globalApi,"createPlan").mockResolvedValue("plan");
});
afterEach(()=>{cleanup();vi.restoreAllMocks();});
const mount=()=>render(<SourceWorkflow sourceId="card" revision="1" onChanged={vi.fn()} onOpen={vi.fn()} onCopy={vi.fn()}/>);
it("sugere apenas casos simples sem gravar escolhas nem iniciar cópia",async()=>{
 mount();await waitFor(()=>expect(screen.getByRole("checkbox",{name:"Incluir nova.jpg"})).toBeChecked());
 expect(screen.queryByRole("checkbox",{name:"Incluir revisar.jpg"})).not.toBeInTheDocument();
 expect(globalApi.approveCuration).not.toHaveBeenCalled();expect(globalApi.createPlan).not.toHaveBeenCalled();
});
it("aprova o snapshot conferido sem transformar a aprovação em cópia",async()=>{
 const user=userEvent.setup();mount();await waitFor(()=>expect(screen.getByRole("button",{name:"Conferir escolhas"})).toBeEnabled());
 await user.click(screen.getByRole("button",{name:"Conferir escolhas"}));
 await screen.findByRole("dialog",{name:"Conferir escolhas simples"});
 expect(globalApi.curationPreview).toHaveBeenCalledWith("card",[1]);
 expect(globalApi.approveCuration).not.toHaveBeenCalled();
 await user.click(screen.getByRole("button",{name:"Aprovar escolhas"}));
 expect(globalApi.approveCuration).toHaveBeenCalledWith({expectedRevision:3,sourceId:"card",captureIds:[1],signature:"snapshot",visuallyConfirmed:false});
 expect(globalApi.createPlan).not.toHaveBeenCalled();
});
it("bloqueia aprovação simples se o resumo atualizado passa a exigir comparação",async()=>{
 vi.mocked(globalApi.curationPreview).mockResolvedValue({revision:4,items:[{...simple,requiresVisualConfirmation:true}],preserve:1,retire:0,preserveBytes:100,signature:"changed"});
 const user=userEvent.setup();mount();await waitFor(()=>expect(screen.getByRole("button",{name:"Conferir escolhas"})).toBeEnabled());
 await user.click(screen.getByRole("button",{name:"Conferir escolhas"}));
 expect(await screen.findByRole("button",{name:"Aprovar escolhas"})).toBeDisabled();expect(globalApi.approveCuration).not.toHaveBeenCalled();
});
it("sugere fotos descobertas durante a análise sem remarcar escolhas retiradas",async()=>{
 const user=userEvent.setup();const view=mount();
 await waitFor(()=>expect(screen.getByRole("checkbox",{name:"Incluir nova.jpg"})).toBeChecked());
 await user.click(screen.getByRole("checkbox",{name:"Incluir nova.jpg"}));
 const arrival={...simple,captureId:3,anchor:{...content,id:3,filename:"chegou.jpg"}};
 vi.mocked(globalApi.curationQueue).mockResolvedValue({revision:3,items:[simple,uncertain,arrival],scanned:3});
 view.rerender(<SourceWorkflow sourceId="card" revision="2" onChanged={vi.fn()} onOpen={vi.fn()} onCopy={vi.fn()}/>);
 await waitFor(()=>expect(screen.getByRole("checkbox",{name:"Incluir chegou.jpg"})).toBeChecked());
 expect(screen.getByRole("checkbox",{name:"Incluir nova.jpg"})).not.toBeChecked();
 await user.click(screen.getByRole("button",{name:"Conferir escolhas"}));
 expect(globalApi.curationPreview).toHaveBeenCalledWith("card",[3]);
});
