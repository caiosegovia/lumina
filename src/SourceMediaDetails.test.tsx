import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import SourceMediaDetails from "./SourceMediaDetails";
import { globalApi, type PreparedPreview } from "./globalApi";

const content = { id: 1, sha256: "a".repeat(64), bytes: 1000, filename: "photo.jpg", copies: 3 };
const preview = (): PreparedPreview => ({ kind:"image",sourceName:"Cartão",inspection:{version:1,family:"photo",state:"decoded",validationTool:"image",validationDetail:"Imagem decodificada",metadataState:"extracted",previewState:"ready",fields:[
  {key:"capturedAt",label:"Data estimada",value:"2026-11-21T12:00:00Z",source:"filesystem.modified_at",estimated:true},
  {key:"latitude",label:"Latitude",value:-23.5,source:"Composite:GPSLatitude",estimated:false},
  {key:"model",label:"Modelo registrado",value:"FC-raw-code",source:"IFD0:Model",estimated:false},
],tools:[],warnings:[],inspectedAt:"2026-11-21T12:01:00Z",occurrenceId:1} });
beforeEach(() => { vi.spyOn(globalApi,"prepare").mockResolvedValue(preview()); vi.spyOn(globalApi,"release").mockResolvedValue(); });
afterEach(() => { cleanup(); vi.restoreAllMocks(); });

describe("prévias das fontes", () => {
  it("mostra a prévia real, data estimada, GPS e origem sem inventar nome comercial", async () => {
    const user=userEvent.setup();render(<SourceMediaDetails content={content}/>);
    expect(await screen.findByRole("img",{name:"Prévia de photo.jpg"})).toHaveAttribute("src","http://lumina-global.localhost/preview/1");
    expect(screen.getByText("Estimativa")).toBeInTheDocument();
    expect(screen.getByText("-23,5")).toBeInTheDocument();expect(screen.getByText("FC-raw-code")).toBeInTheDocument();
    await user.click(screen.getByText("Origem das informações"));expect(screen.getByText("Composite:GPSLatitude")).toBeVisible();
  });
  it("ignora resposta atrasada de outro grupo e libera seu leitor de vídeo", async () => {
    let finish!:(value:PreparedPreview)=>void;
    vi.mocked(globalApi.prepare).mockImplementationOnce(()=>new Promise(resolve=>{finish=resolve})).mockResolvedValue(preview());
    const {rerender}=render(<SourceMediaDetails content={content}/>);
    rerender(<SourceMediaDetails content={{...content,id:2,filename:"second.jpg"}}/>);
    expect(await screen.findByRole("img",{name:"Prévia de second.jpg"})).toHaveAttribute("src","http://lumina-global.localhost/preview/2");
    finish({...preview(),kind:"video",ticket:"stale-reader"});
    await waitFor(()=>expect(globalApi.release).toHaveBeenCalledWith("stale-reader"));
    expect(screen.queryByRole("img",{name:"Prévia de photo.jpg"})).not.toBeInTheDocument();
  });
  it("mantém metadados históricos quando a fonte não está disponível", async () => {
    vi.mocked(globalApi.prepare).mockResolvedValue({...preview(),kind:undefined,unavailableReason:"Conecte a fonte e atualize a análise."});
    render(<SourceMediaDetails content={content}/>);
    expect(await screen.findByText("Conecte a fonte e atualize a análise.")).toBeInTheDocument();
    expect(screen.getByText("FC-raw-code")).toBeInTheDocument();expect(screen.queryByRole("img")).not.toBeInTheDocument();
  });
  it("uma falha de exibição não muda a validação para corrupção", async () => {
    render(<SourceMediaDetails content={content}/>);
    fireEvent.error(await screen.findByRole("img"));
    expect(screen.getByText("Imagem lida")).toBeInTheDocument();
    expect(screen.getByText(/Este visualizador não conseguiu/)).toBeInTheDocument();
    expect(screen.queryByText("Mídia com problema")).not.toBeInTheDocument();
  });
  it("encerra o leitor ao sair da mídia e mantém o limite da validação de vídeo visível", async () => {
    const value=preview();value.kind="video";value.ticket="reader";value.inspection.state="sample_decoded";value.inspection.validationDetail="Primeiro quadro decodificado; restante não conferido.";
    vi.mocked(globalApi.prepare).mockResolvedValue(value);
    const {unmount}=render(<SourceMediaDetails content={{...content,filename:"video.mp4"}}/>);
    expect(await screen.findByLabelText("Reproduzir video.mp4")).toHaveAttribute("src","http://lumina-global.localhost/video/reader");
    expect(screen.getByText("Primeiro quadro conferido")).toBeInTheDocument();
    unmount();expect(globalApi.release).toHaveBeenCalledWith("reader");
  });
});
