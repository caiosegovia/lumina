import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import GlobalLibrary from "./GlobalLibrary";
import { globalApi, type GlobalLibraryItem, type LibraryOptions } from "./globalApi";

vi.mock("./SourceMediaDetails",()=>({default:()=> <div>Prévia do acervo</div>,ContentThumbnail:()=> <span>Miniatura</span>}));
const first:GlobalLibraryItem={captureId:10,preferred:{id:1,sha256:"a".repeat(64),bytes:1000,filename:"photo.jpg",copies:5},versions:2,favorite:false,tags:[2]};
let options:LibraryOptions;
beforeEach(()=>{
 vi.spyOn(globalApi,"versionOrganization").mockResolvedValue({revision:9,contentId:1,captureId:10,tags:[],albums:[]});
 options={revision:9,tags:[{id:1,name:"Animais"},{id:2,parentId:1,name:"Pássaros"}],albums:[{id:"manual",name:"Viagem",smart:false},{id:"smart",name:"Aves favoritas",smart:true}],devices:[{model:"FC-code",displayName:"Código registrado"}]};
 vi.spyOn(globalApi,"libraryOptions").mockImplementation(async()=>options);
 vi.spyOn(globalApi,"library").mockResolvedValue({items:[first]});
 vi.spyOn(globalApi,"libraryDetail").mockResolvedValue({revision:9,canUndo:false,item:first,versions:[first.preferred,{...first.preferred,id:2,filename:"edited.jpg"}],albums:[]});
 vi.spyOn(globalApi,"libraryEdit").mockResolvedValue(10);vi.spyOn(globalApi,"undoReview").mockResolvedValue(10);
 vi.spyOn(globalApi,"saveAlbum").mockResolvedValue("album");vi.spyOn(globalApi,"deviceAlias").mockResolvedValue();
});
afterEach(()=>{cleanup();vi.restoreAllMocks();});
const mount=()=>render(<GlobalLibrary revision="1" onReview={vi.fn()} onChanged={vi.fn()}/>);
it("consulta fotos conhecidas antes da cópia e separa o filtro de cópias registradas",async()=>{
 const known=vi.spyOn(globalApi,"knownLibrary").mockResolvedValue({items:[{...first,archivedVersions:0,pendingVersions:2}]});
 const user=userEvent.setup();render(<GlobalLibrary known revision="1" onReview={vi.fn()} onChanged={vi.fn()}/>);
 expect(await screen.findByText("Só nas fontes",{selector:"small"})).toBeVisible();
 expect(globalApi.library).not.toHaveBeenCalled();
 await user.click(screen.getByRole("button",{name:"Com cópia no acervo"}));
 await waitFor(()=>expect(known).toHaveBeenLastCalledWith(0,expect.objectContaining({text:""}),undefined,"archived"));
});
it("uma captura mostra suas versões sem multiplicar as cópias da fonte",async()=>{
 const user=userEvent.setup();mount();await user.click(await screen.findByRole("button",{name:/photo.jpg.*2 versão/}));
 expect(await screen.findByRole("group",{name:"Versões preservadas na biblioteca"})).toBeInTheDocument();
 expect(screen.getByRole("button",{name:"edited.jpg"})).toBeInTheDocument();expect(screen.getByRole("button",{name:"Desfazer última organização"})).toBeDisabled();
 expect(screen.getAllByRole("checkbox",{name:"Selecionar na biblioteca photo.jpg"})).toHaveLength(1);
});
it("envia a categoria e os filtros aplicados sem consultar a cada tecla",async()=>{
 const user=userEvent.setup();mount();await screen.findByRole("button",{name:/photo.jpg.*2 versão/});const initial=vi.mocked(globalApi.library).mock.calls.length;
 await user.type(screen.getByLabelText("Nome, equipamento ou local"),"Campinas");expect(globalApi.library).toHaveBeenCalledTimes(initial);
 await user.click(screen.getByRole("button",{name:"Filtros e coleções"}));
 await user.selectOptions(screen.getByLabelText("Categoria ou tag"),"1");await user.click(screen.getByLabelText("Com geolocalização"));await user.click(screen.getByRole("button",{name:"Buscar na biblioteca"}));
 await waitFor(()=>expect(globalApi.library).toHaveBeenLastCalledWith(0,expect.objectContaining({text:"Campinas",tagId:1,hasGps:true}),undefined));
 expect(within(screen.getByLabelText("Categoria ou tag")).getByRole("option",{name:"Animais → Pássaros"})).toBeInTheDocument();
});
it("aplica tags em lote com a revisão do catálogo e sem alterar preservação",async()=>{
 const user=userEvent.setup();mount();await user.click(await screen.findByRole("checkbox",{name:"Selecionar na biblioteca photo.jpg"}));await user.selectOptions(screen.getByLabelText("Tag para a seleção"),"2");await user.click(screen.getByRole("button",{name:"Aplicar tag à seleção"}));
 expect(globalApi.libraryEdit).toHaveBeenCalledWith({expectedRevision:9,captureIds:[10],action:"add_tag",tagId:2,albumId:undefined});
});
it("mantém a diferença entre álbum manual e coleção salva por filtros",async()=>{
 const user=userEvent.setup();mount();await screen.findByRole("button",{name:/photo.jpg.*2 versão/});await user.selectOptions(screen.getByLabelText("Álbum ou coleção"),"smart");
 expect(screen.getByLabelText("Nome, equipamento ou local")).toBeDisabled();expect(screen.getByRole("button",{name:"Buscar na biblioteca"})).toBeDisabled();
 await waitFor(()=>expect(globalApi.library).toHaveBeenLastCalledWith(0,expect.anything(),"smart"));await user.click(screen.getByRole("button",{name:"Limpar filtros"}));
 await user.click(screen.getByText("Organizar tags, álbuns e nomes de equipamentos"));await user.type(screen.getByLabelText("Nome do álbum ou coleção"),"Paisagens");await user.click(screen.getByRole("button",{name:"Salvar busca atual como coleção"}));
 expect(globalApi.saveAlbum).toHaveBeenCalledWith("Paisagens",expect.objectContaining({text:"",favorites:false,hasGps:false}));
});
it("aguarda a revisão atualizada antes de permitir outra organização",async()=>{
 let finish!:(v:LibraryOptions)=>void;const user=userEvent.setup();mount();await user.click(await screen.findByRole("checkbox",{name:"Selecionar na biblioteca photo.jpg"}));
 vi.mocked(globalApi.libraryOptions).mockImplementationOnce(()=>new Promise(resolve=>{finish=resolve;}));
 await user.click(screen.getByRole("button",{name:"Marcar favoritas"}));expect(screen.getByRole("button",{name:"Remover dos favoritos"})).toBeDisabled();
 options={...options,revision:10};finish(options);await waitFor(()=>expect(screen.getByRole("button",{name:"Remover dos favoritos"})).toBeEnabled());
 await user.click(screen.getByRole("button",{name:"Remover dos favoritos"}));expect(globalApi.libraryEdit).toHaveBeenLastCalledWith(expect.objectContaining({expectedRevision:10,action:"unfavorite"}));
});
it("ignora resultado atrasado de uma busca anterior",async()=>{
 let finish!:(v:{items:GlobalLibraryItem[]})=>void;vi.mocked(globalApi.library).mockImplementationOnce(()=>new Promise(resolve=>{finish=resolve;})).mockResolvedValue({items:[]});
 const user=userEvent.setup();mount();await user.type(screen.getByLabelText("Nome, equipamento ou local"),"ausente");await user.click(screen.getByRole("button",{name:"Buscar na biblioteca"}));
 await screen.findByText(/Nenhuma captura centralizada/);finish({items:[first]});await waitFor(()=>expect(screen.queryByRole("button",{name:/photo.jpg.*2 versão/})).not.toBeInTheDocument());
});
it("configura o nome amigável pelo código registrado, sem editar metadados do arquivo",async()=>{
 const user=userEvent.setup();mount();await user.click(screen.getByText("Organizar tags, álbuns e nomes de equipamentos"));await screen.findByRole("option",{name:"FC-code"});await user.selectOptions(screen.getByLabelText("Código registrado"),"FC-code");await user.clear(screen.getByLabelText("Nome amigável"));await user.type(screen.getByLabelText("Nome amigável"),"DJI Mini 2");await user.click(screen.getByRole("button",{name:"Salvar nome do equipamento"}));
 expect(globalApi.deviceAlias).toHaveBeenCalledWith("FC-code","DJI Mini 2");expect(await screen.findByRole("status")).toHaveTextContent("O código original permanece");
});
it("aplica a região do mapa, salva a coleção e permite limpar o filtro",async()=>{
 const bounds={south:-24,north:-23,west:-47,east:-46};
 vi.spyOn(globalApi,"libraryGeography").mockResolvedValue({located:1,unlocated:0,clusters:[{latitude:-23.5,longitude:-46.5,captures:1,label:"Campinas",bounds}],periods:[]});
 const user=userEvent.setup();mount();
 await user.click(await screen.findByRole("button",{name:/photo.jpg.*2 versão/}));
 await user.click(screen.getByRole("button",{name:"Voltar às fotos"}));
 await user.click(screen.getByRole("button",{name:"Lugares do acervo"}));
 await user.click(await within(await screen.findByRole("group",{name:"Regiões no mapa"})).findByRole("button",{name:/Campinas/}));
 await user.click(await screen.findByRole("button",{name:"Ver capturas desta região"}));
 await waitFor(()=>expect(globalApi.library).toHaveBeenLastCalledWith(0,expect.objectContaining({bounds,hasGps:true}),undefined));
 expect(screen.queryByRole("region",{name:"Mídia da biblioteca"})).not.toBeInTheDocument();
 await user.click(screen.getByText("Organizar tags, álbuns e nomes de equipamentos"));
 await user.type(screen.getByLabelText("Nome do álbum ou coleção"),"Região favorita");
 await user.click(screen.getByRole("button",{name:"Salvar busca atual como coleção"}));
 expect(globalApi.saveAlbum).toHaveBeenCalledWith("Região favorita",expect.objectContaining({bounds,hasGps:true}));
 await user.click(screen.getByRole("button",{name:"Limpar filtros"}));
 await waitFor(()=>expect(globalApi.library).toHaveBeenLastCalledWith(0,{text:"",favorites:false,hasGps:false,sourceId:undefined},undefined));
 expect(screen.queryByText(/Busca limitada à região/)).not.toBeInTheDocument();
});
