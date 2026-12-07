import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import MediaComparison from "./MediaComparison";
import { globalApi, type GlobalContent, type PreparedPreview } from "./globalApi";

const a: GlobalContent = { id: 1, filename: "original.jpg", bytes: 24000, sha256: "a".repeat(64), copies: 5, family: "photo" };
const b = { ...a, id: 2, filename: "reducao.jpg" };
const report: PreparedPreview["inspection"] = {version:1,family:"photo",state:"decoded",validationTool:"test",validationDetail:"Imagem lida",metadataState:"extracted",previewState:"ready",fields:[],tools:[],warnings:[],inspectedAt:"2026-11-22T12:00:00Z",occurrenceId:1};
const props = () => ({left:a,right:b,decisions:["pending","preserve"] as ["pending","preserve"],busy:false,onDecision:vi.fn(),onClose:vi.fn(),children:<p>Relação entre versões</p>});
beforeEach(() => { vi.spyOn(globalApi,"videoJobs").mockResolvedValue([]);vi.spyOn(globalApi,"videoReport").mockResolvedValue(null); vi.spyOn(globalApi,"prepare").mockResolvedValue({kind:"image",inspection:report}); vi.spyOn(globalApi,"release").mockResolvedValue(); });
afterEach(() => { cleanup(); vi.restoreAllMocks(); });
it("sincroniza zoom e deslocamento por teclado sem confundir com preservação", async () => {
  const p=props();render(<MediaComparison {...p}/>);
  const images=await screen.findAllByRole("img"); expect(images).toHaveLength(2);
  await screen.findByLabelText("Zoom sincronizado");
  fireEvent.change(screen.getByLabelText("Zoom sincronizado"),{target:{value:"2"}});
  expect(images.every(img=>img.style.transform.includes("scale(2)"))).toBe(true);
  fireEvent.keyDown(screen.getByRole("group",{name:"Mover prévia de original.jpg"}),{key:"ArrowRight"});
  expect(images[0].style.transform).toBe(images[1].style.transform);expect(images[0].style.transform).toContain("-3%");expect(p.onDecision).not.toHaveBeenCalled();
});
it("libera os dois leitores ao fechar, inclusive uma resposta tardia", async () => {
  let finish!: (value: PreparedPreview)=>void;
  vi.mocked(globalApi.prepare).mockImplementation(id=>id===1?Promise.resolve({kind:"video",ticket:"one",inspection:report}):new Promise(resolve=>{finish=resolve;}));
  const view=render(<MediaComparison {...props()} left={{...a,family:"video"}} right={{...b,family:"video"}}/>);
  await waitFor(()=>expect(screen.getByLabelText("Comparação de original.jpg")).toBeInTheDocument());
  view.unmount();finish({kind:"video",ticket:"two",inspection:report});
  await waitFor(()=>{expect(globalApi.release).toHaveBeenCalledWith("one");expect(globalApi.release).toHaveBeenCalledWith("two");});
});
it("reproduz, pausa e avança os vídeos juntos no intervalo comum", async () => {
  vi.mocked(globalApi.prepare).mockImplementation(async id=>({kind:"video",ticket:String(id),inspection:report}));
  const play=vi.spyOn(HTMLMediaElement.prototype,"play").mockResolvedValue();const pause=vi.spyOn(HTMLMediaElement.prototype,"pause").mockImplementation(()=>{});
  const user=userEvent.setup();render(<MediaComparison {...props()} left={{...a,family:"video"}} right={{...b,family:"video"}}/>);
  const first=await screen.findByLabelText("Comparação de original.jpg"), second=await screen.findByLabelText("Comparação de reducao.jpg");
  Object.defineProperty(first,"duration",{value:12});Object.defineProperty(second,"duration",{value:11});
  Object.defineProperty(first,"readyState",{value:2});Object.defineProperty(second,"readyState",{value:2});
  fireEvent.loadedMetadata(first);fireEvent.loadedMetadata(second);
  await user.click(screen.getByRole("button",{name:"Reproduzir os dois"}));expect(play).toHaveBeenCalledTimes(2);
  fireEvent.change(screen.getByLabelText("Posição sincronizada"),{target:{value:"5"}});
  expect((first as HTMLVideoElement).currentTime).toBe(5);expect((second as HTMLVideoElement).currentTime).toBe(5);
  expect(screen.getByLabelText("Posição sincronizada")).toHaveAttribute("max","11");
  await user.click(screen.getByRole("button",{name:"Pausar os dois"}));expect(pause).toHaveBeenCalledTimes(2);
});
