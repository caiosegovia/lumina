import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import LibraryPlaces from "./LibraryPlaces";
import { globalApi, type LibraryGeography } from "./globalApi";

const world = { south: -90, north: 90, west: -180, east: 180 };
const region = { latitude: -23.5, longitude: -46.6, captures: 2, label: "São Paulo", bounds: { south: -23.51, north: -23.49, west: -46.61, east: -46.59 } };
const overview: LibraryGeography = { located: 2, unlocated: 1, clusters: [region], periods: [{ month: "2024-02", captures: 2, places: "São Paulo" }] };
beforeEach(() => { vi.spyOn(globalApi, "libraryGeography").mockResolvedValue(overview); });
afterEach(() => { cleanup(); vi.restoreAllMocks(); });

it("aguarda os dados e permite selecionar a região pela lista de teclado", async () => {
  const user = userEvent.setup(), onFilter = vi.fn();
  render(<LibraryPlaces sourceId="card" revision="1" onFilter={onFilter} />);
  expect(screen.getByRole("button", { name: "Ver capturas da área visível" })).toBeDisabled();
  const regions = screen.getByRole("group", { name: "Regiões no mapa" });
  await user.click(await within(regions).findByRole("button", { name: /São Paulo/ }));
  const apply = await screen.findByRole("button", { name: "Ver capturas desta região" });
  await user.click(apply);
  expect(onFilter).toHaveBeenCalledWith(expect.objectContaining({ bounds: region.bounds, hasGps: true }));
  expect(globalApi.libraryGeography).toHaveBeenCalledWith(world, "card");
});

it("aplica o mês inteiro inclusive fevereiro de ano bissexto", async () => {
  const user = userEvent.setup(), onFilter = vi.fn();
  render(<LibraryPlaces revision="1" onFilter={onFilter} />);
  await user.click(screen.getByText("Explorar períodos nesta área"));
  await user.click(await screen.findByRole("button", { name: /2024-02 · São Paulo/ }));
  expect(onFilter).toHaveBeenCalledWith(expect.objectContaining({ bounds: world, from: "2024-02-01", through: "2024-02-29" }));
});

it("ignora a resposta de outra fonte e não apresenta dados antigos enquanto consulta", async () => {
  let finish!: (value: LibraryGeography) => void;
  vi.mocked(globalApi.libraryGeography).mockImplementationOnce(() => new Promise(resolve => { finish = resolve; }))
    .mockResolvedValue({ located: 0, unlocated: 3, clusters: [], periods: [] });
  const view = render(<LibraryPlaces sourceId="old" revision="1" onFilter={vi.fn()} />);
  view.rerender(<LibraryPlaces sourceId="new" revision="1" onFilter={vi.fn()} />);
  await screen.findByText(/Nenhuma captura centralizada com GPS/);
  finish(overview);
  await waitFor(() => expect(screen.queryByRole("button", { name: /São Paulo/ })).not.toBeInTheDocument());
  expect(screen.getByText(/0 captura\(s\) com GPS e 3 sem GPS/)).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Ver capturas da área visível" })).toBeDisabled();
});

it("limpa a seleção quando a revisão muda e oferece nova tentativa após falha", async () => {
  const user = userEvent.setup(), onFilter = vi.fn();
  const view = render(<LibraryPlaces revision="1" onFilter={onFilter} />);
  await user.click(await within(screen.getByRole("group", { name: "Regiões no mapa" })).findByRole("button", { name: /São Paulo/ }));
  await screen.findByRole("button", { name: "Ver capturas desta região" });
  vi.mocked(globalApi.libraryGeography).mockRejectedValueOnce(Error("Catálogo indisponível"));
  view.rerender(<LibraryPlaces revision="2" onFilter={onFilter} />);
  expect(await screen.findByRole("alert")).toHaveTextContent("Catálogo indisponível");
  expect(screen.queryByRole("button", { name: "Ver capturas desta região" })).not.toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Tentar carregar lugares novamente" }));
  await within(screen.getByRole("group", { name: "Regiões no mapa" })).findByRole("button", { name: /São Paulo/ });
  expect(onFilter).not.toHaveBeenCalled();
});

it("move o mapa por teclado respeitando os limites do mundo", async () => {
  const user = userEvent.setup();
  render(<LibraryPlaces revision="1" onFilter={vi.fn()} />);
  await user.click(screen.getByRole("button", { name: "Ampliar mapa" }));
  const map = screen.getByRole("img", { name: /Mapa das capturas/ });
  map.focus();
  await user.keyboard("{ArrowRight}{ArrowUp}");
  expect(globalApi.libraryGeography).toHaveBeenLastCalledWith({ south: -22.5, north: 67.5, west: -45, east: 135 }, undefined);
  await user.keyboard("{ArrowUp}{ArrowUp}");
  expect(globalApi.libraryGeography).toHaveBeenLastCalledWith({ south: 0, north: 90, west: -45, east: 135 }, undefined);
  await user.click(screen.getByRole("button", { name: "Mapa completo" }));
  expect(globalApi.libraryGeography).toHaveBeenLastCalledWith(world, undefined);
});
