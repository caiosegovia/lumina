import {cleanup,render,screen} from "@testing-library/react";
import {afterEach,expect,it,vi} from "vitest";
import {globalApi} from "./globalApi";
import AdoptionHistory from "./AdoptionHistory";
afterEach(()=>{cleanup();vi.restoreAllMocks();});
it("permite preparar a adoção de uma recuperação concluída sem consultar a conta Google",async()=>{
  vi.spyOn(globalApi,"recoveredArchives").mockResolvedValue([{id:"restored",destination:"E:\\Restored",items:2,createdAt:"2026-11-22T12:00:00Z"}]);
  vi.spyOn(globalApi,"adoptions").mockResolvedValue([]);
  const google=vi.spyOn(globalApi,"driveSetup");render(<AdoptionHistory/>);
  expect(await screen.findByRole("button",{name:"Preparar adoção do acervo"})).toBeVisible();
  expect(google).not.toHaveBeenCalled();
});
