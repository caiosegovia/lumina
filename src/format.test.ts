import { describe, expect, it } from "vitest";
import { captureDate, captureInput, formatBytes } from "./format";

describe("formatBytes", () => {
  it("formata zero", () => expect(formatBytes(0)).toBe("0 B"));
  it("escolhe unidade legível", () => expect(formatBytes(1024 ** 3)).toContain("GB"));
});

describe("horário de captura", () => {
  it("mantém o calendário perto da meia-noite, com ou sem offset",()=>{
    for(const value of ["2020-01-02T23:30:00","2020-01-02T23:30:00-03:00","2020-01-02T23:30:00Z"]){expect(captureDate(value).getDate()).toBe(2);expect(captureDate(value).getHours()).toBe(23);}
    expect(captureInput("2020-01-02T23:30")).toBe("2020-01-02T23:30:00");
    expect(captureInput("2020-01-02T23:30","-03:00")).toBe("2020-01-02T23:30:00-03:00");
    expect(()=>captureInput("2020-01-02T23:30","-99:00")).toThrow();
  });
  it("preserva a hora local gravada pela câmera", () => {
    const value = captureDate("2026-01-02T14:30:00");
    expect(value.getFullYear()).toBe(2026);
    expect(value.getMonth()).toBe(0);
    expect(value.getDate()).toBe(2);
    expect(value.getHours()).toBe(14);
    expect(value.getMinutes()).toBe(30);
  });

  it("não desloca uma data sem horário para o dia anterior", () => {
    const value = captureDate("2026-01-02");
    expect(value.getDate()).toBe(2);
    expect(value.getHours()).toBe(0);
  });
});
