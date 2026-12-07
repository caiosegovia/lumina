export const formatBytes = (bytes: number) => {
  if (!bytes) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  const i = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1);
  return `${(bytes / 1024 ** i).toLocaleString("pt-BR", { maximumFractionDigits: 1 })} ${units[i]}`;
};
export const formatDate = (value?: string) => value ? new Intl.DateTimeFormat("pt-BR", { dateStyle: "medium", timeStyle: "short" }).format(new Date(value)) : "Nunca";
// Capture values describe the camera's calendar, not the computer's timezone.
// Telemetry continues to use formatDate and its actual instant.
export const captureDate = (value: string) => new Date(/^\d{4}-\d{2}-\d{2}$/.test(value) ? `${value}T00:00:00` : value.replace(/(?:Z|[+-]\d{2}:\d{2})$/, ""));
export function captureInput(value:string, offset="") {
  if(!/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}(?::\d{2})?$/.test(value))throw new Error("Informe uma data e hora completas.");
  const zone=offset.trim().toUpperCase();
  if(zone && zone!=="Z" && !/^[+-](?:0\d|1[0-3]):[0-5]\d$|^[+-]14:00$/.test(zone))throw new Error("Use um fuso como -03:00, +02:00 ou Z; deixe vazio se não souber.");
  return `${value.length===16?value+":00":value}${zone}`;
}
export const formatCaptureDate = (value: string) => new Intl.DateTimeFormat("pt-BR", { dateStyle: "medium", timeStyle: "medium" }).format(captureDate(value));
