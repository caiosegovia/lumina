import { describe,expect,it } from "vitest";
import { heartbeatLabel,isJobPollingFast,jobBucket,jobHeartbeat,jobNextStep,jobCompletionMessage,copyEvidenceLabel } from "./jobState";
import type { JobOverview } from "./types";

const job=(state:string):JobOverview=>({jobId:"j",sourceName:"Fonte",sourcePath:"E:\\DCIM",state,stage:state,processedItems:10,totalItems:10,processedBytes:100,totalBytes:100,overallPercent:100,imported:10,duplicates:0,excluded:0,failed:0,createdAt:"2026-01-01T00:00:00Z",updatedAt:"2026-01-01T00:01:00Z"});

describe("ciclo operacional dos jobs",()=>{
  it("exige atenção para estados desconhecidos e identifica a operação concluída",()=>{
    expect(copyEvidenceLabel("verified")).toBe("Cópia verificada");
    expect(copyEvidenceLabel("new_state")).toBe("Sem confirmação");
    expect(jobNextStep({...job("completed"),operation:"protection"})).toContain("não comprova proteção independente");
    expect(jobBucket("new_backend_state")).toBe("attention");
    const verification={...job("completed"),operation:"verification" as const,sourcePath:"lumina://verification"};
    expect(jobCompletionMessage(verification)).toContain("Verificação da réplica");
    expect(jobNextStep(verification)).not.toContain("Importação");
    expect(jobNextStep({...job("completed"),operation:"source_sync"})).toContain("Nenhum arquivo foi copiado");
  });
  it("não trata estados pós-importação como processamento preso",()=>{
    expect(jobBucket("protection_pending")).toBe("attention");
    expect(jobBucket("batch_pending")).toBe("attention");
    expect(isJobPollingFast([job("protection_pending")])).toBe(false);
    expect(jobNextStep(job("protection_pending"))).toContain("já estão no acervo");
  });
  it("mantém trabalho executável ativo e finais no histórico",()=>{
    expect(jobBucket("protecting")).toBe("active");
    expect(jobBucket("completed")).toBe("history");
    expect(isJobPollingFast([job("protecting")])).toBe(true);
  });
  it("não apresenta uma pausa deliberada como execução presa",()=>{
    expect(jobBucket("paused")).toBe("attention");
    expect(isJobPollingFast([job("paused")])).toBe(false);
    expect(jobNextStep(job("paused"))).toContain("Retome ou cancele");
  });
  it("sinaliza execução ativa sem atualização sem confundir fila e pausa",()=>{
    const now=new Date("2026-01-01T00:04:00Z").getTime();
    expect(jobHeartbeat(job("analyzing"),now)).toBe("stalled");
    expect(heartbeatLabel(job("analyzing"),now)).toContain("3 min");
    expect(jobHeartbeat(job("queued"),now)).toBe("waiting");
    expect(jobHeartbeat(job("paused"),now)).toBe("current");
  });
});
