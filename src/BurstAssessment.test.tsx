import {cleanup,render,screen,waitFor} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import {afterEach,beforeEach,expect,it,vi} from "vitest";
import BurstAssessment from "./BurstAssessment";
import {globalApi,type BurstEvidence} from "./globalApi";
let evidence:BurstEvidence;
beforeEach(()=>{evidence={revision:9,status:"suggested",captureIds:[10,20],canGroup:true,reasons:["Frações de segundo distinguem os momentos."],cautions:["Confira manualmente."]};vi.spyOn(globalApi,"burstEvidence").mockImplementation(async()=>evidence);vi.spyOn(globalApi,"dismissBurst").mockResolvedValue(10);vi.spyOn(globalApi,"organize").mockResolvedValue(10);});
afterEach(()=>{cleanup();vi.restoreAllMocks();});
const mount=()=>render(<BurstAssessment left={1} right={2} revision={9} onChanged={vi.fn()}/>);
it("exige conferir e confirmar; cancelar não agrupa nem muda preservação",async()=>{
 const user=userEvent.setup();mount();await user.click(await screen.findByRole("button",{name:"Conferir agrupamento deste par"}));expect(globalApi.organize).not.toHaveBeenCalled();await user.click(screen.getByRole("button",{name:"Cancelar agrupamento"}));expect(globalApi.organize).not.toHaveBeenCalled();await user.click(screen.getByRole("button",{name:"Conferir agrupamento deste par"}));await user.click(screen.getByRole("button",{name:"Confirmar burst de duas capturas"}));expect(globalApi.organize).toHaveBeenCalledWith({expectedRevision:9,contentId:1,action:"burst",captureIds:[10,20]});
});
it("dispensa e reconsidera o mesmo par com a revisão atualizada",async()=>{
 const user=userEvent.setup();mount();await screen.findByText("Frações de segundo distinguem os momentos.");evidence={...evidence,revision:10,status:"rejected",canGroup:false};await user.click(screen.getByRole("button",{name:"Dispensar sugestão de burst"}));expect(globalApi.dismissBurst).toHaveBeenCalledWith(1,2,9,true);await user.click(await screen.findByRole("button",{name:"Reconsiderar sugestão de burst"}));expect(globalApi.dismissBurst).toHaveBeenLastCalledWith(1,2,10,false);
});
it("mostra rejeição do banco sem afirmar que agrupou",async()=>{
 vi.mocked(globalApi.organize).mockRejectedValue(Error("A revisão mudou"));const user=userEvent.setup();mount();await user.click(await screen.findByRole("button",{name:"Conferir agrupamento deste par"}));await user.click(screen.getByRole("button",{name:"Confirmar burst de duas capturas"}));expect(await screen.findByRole("alert")).toHaveTextContent("A revisão mudou");expect(screen.queryByRole("button",{name:"Confirmar burst de duas capturas"})).not.toBeInTheDocument();
});
it("não oferece agrupamento sem indícios ou para capturas já agrupadas",async()=>{
 evidence={...evidence,status:"uncertain",canGroup:false};mount();await screen.findByText("Sem indícios suficientes para sugerir um burst");expect(screen.queryByRole("button",{name:"Conferir agrupamento deste par"})).not.toBeInTheDocument();expect(globalApi.organize).not.toHaveBeenCalled();
});
it("ignora indícios atrasados do par anterior",async()=>{
 let finish!:(s:BurstEvidence)=>void;vi.mocked(globalApi.burstEvidence).mockImplementationOnce(()=>new Promise(resolve=>{finish=resolve;}));const view=mount();evidence={...evidence,status:"uncertain",canGroup:false};view.rerender(<BurstAssessment left={1} right={3} revision={9} onChanged={vi.fn()}/>);await screen.findByText("Sem indícios suficientes para sugerir um burst");finish({...evidence,status:"suggested",canGroup:true});await waitFor(()=>expect(screen.queryByRole("button",{name:"Conferir agrupamento deste par"})).not.toBeInTheDocument());
});
