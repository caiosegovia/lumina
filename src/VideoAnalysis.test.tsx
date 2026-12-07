import {cleanup,render,screen,waitFor} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import {afterEach,beforeEach,expect,it,vi} from "vitest";
import VideoAnalysis from "./VideoAnalysis";
import {globalApi,type VideoReport,type VideoJob} from "./globalApi";
const job:VideoJob={id:"job",leftId:1,rightId:2,state:"paused",createdAt:"2026-12-03T12:00:00Z",items:2,completed:1,failed:0,samples:10};
const report:VideoReport={classification:"possible_recompression",label:"Possível recompressão do vídeo completo",sampled:true,leftDuration:8,rightDuration:8,reasons:["Oito momentos comparados."],cautions:["Trechos não consultados podem conter mudanças."],observations:[{leftAt:.5,rightAt:.5,visual:"close",audio:"close",frameDistance:0,colorDifference:0}]};
beforeEach(()=>{vi.spyOn(globalApi,"videoJobs").mockResolvedValue([]);vi.spyOn(globalApi,"videoReport").mockResolvedValue(null);vi.spyOn(globalApi,"compareVideos").mockResolvedValue("new");vi.spyOn(globalApi,"indexVideos").mockResolvedValue("index");vi.spyOn(globalApi,"resumeVideos").mockResolvedValue();vi.spyOn(globalApi,"pause").mockResolvedValue();});
afterEach(()=>{cleanup();vi.restoreAllMocks();});
it("consulta evidência sem iniciar leitura automática e exige ação para analisar o par",async()=>{
 const user=userEvent.setup();render(<VideoAnalysis pair={[1,2]}/>);await waitFor(()=>expect(globalApi.videoReport).toHaveBeenCalledWith(1,2));expect(globalApi.compareVideos).not.toHaveBeenCalled();await user.click(screen.getByRole("button",{name:"Analisar os dois vídeos"}));expect(globalApi.compareVideos).toHaveBeenCalledWith(1,2);
});
it("mostra amostragem e cautelas sem transformar proximidade em substituição",async()=>{
 vi.mocked(globalApi.videoReport).mockResolvedValue(report);render(<VideoAnalysis pair={[1,2]}/>);expect(await screen.findByRole("heading",{name:report.label})).toBeInTheDocument();expect(screen.getByText(report.cautions[0])).toBeInTheDocument();expect(screen.getByRole("table")).toHaveAccessibleName("Momentos amostrados");expect(screen.queryByRole("button",{name:/Substituir|Descartar/})).not.toBeInTheDocument();
});
it("retoma o mesmo trabalho e mostra progresso persistido",async()=>{
 vi.mocked(globalApi.videoJobs).mockResolvedValue([job]);const user=userEvent.setup();render(<VideoAnalysis pair={[1,2]}/>);expect(await screen.findByRole("status")).toHaveTextContent("10 de 16 momentos");await user.click(screen.getByRole("button",{name:"Retomar análise de vídeos"}));expect(globalApi.resumeVideos).toHaveBeenCalledWith("job");
});
it("a análise das fontes respeita o contexto e mantém falhas visíveis",async()=>{
 vi.mocked(globalApi.indexVideos).mockRejectedValue(Error("Fonte indisponível"));const user=userEvent.setup();render(<VideoAnalysis sourceId="card"/>);await user.click(screen.getByRole("button",{name:"Analisar vídeos deste contexto"}));expect(globalApi.indexVideos).toHaveBeenCalledWith("card");expect(await screen.findByRole("alert")).toHaveTextContent("Fonte indisponível");
});
it("ignora uma resposta de um par que já foi fechado",async()=>{
 let finish!:(r:VideoReport)=>void;vi.mocked(globalApi.videoReport).mockImplementation((left)=>left===1?new Promise(resolve=>{finish=resolve;}):Promise.resolve(null));const view=render(<VideoAnalysis pair={[1,2]}/>);await waitFor(()=>expect(globalApi.videoReport).toHaveBeenCalledWith(1,2));view.rerender(<VideoAnalysis pair={[3,4]}/>);finish(report);await waitFor(()=>expect(globalApi.videoReport).toHaveBeenCalledWith(3,4));expect(screen.queryByText(report.label)).not.toBeInTheDocument();
});
