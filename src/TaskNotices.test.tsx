import {cleanup,render,screen,waitFor} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import {afterEach,expect,it,vi} from "vitest";
import {globalApi} from "./globalApi";
import TaskNotices from "./TaskNotices";
afterEach(()=>{cleanup();vi.restoreAllMocks();});
it("exibe avisos agrupados por tarefa e marca somente até o último consultado",async()=>{
 vi.spyOn(globalApi,"taskNotices").mockResolvedValue({unread:2,page:{items:[{id:9,kind:"integrity",state:"incomplete",createdAt:"2026-11-22T12:00:00Z"},{id:8,kind:"archive",state:"completed",createdAt:"2026-11-22T11:00:00Z"}],next:8}});
 vi.spyOn(globalApi,"readTaskNotices").mockResolvedValue();const user=userEvent.setup();render(<TaskNotices/>);
 await user.click(await screen.findByText("Avisos das tarefas · 2 não vistos"));
 expect(screen.getByText("Integridade do acervo")).toBeInTheDocument();expect(screen.getByText(/Precisa da sua atenção/)).toBeInTheDocument();
 await user.click(screen.getByRole("button",{name:"Marcar estes avisos e os anteriores como vistos"}));expect(globalApi.readTaskNotices).toHaveBeenCalledWith(9);
 await user.click(screen.getByRole("button",{name:"Avisos anteriores"}));await waitFor(()=>expect(globalApi.taskNotices).toHaveBeenCalledWith(8));
});
