export interface Schedule {
  enabled: boolean
  morning: string
  afternoon: string
  threshold: number
  auto: boolean
}
export type Volume = {root:string, serial:number, used:number, total:number}
export type Activity = {phase:'scan'|'codex', path:string, count:number, scheduled:boolean}
export interface DiskPreview {
  invoke:<T>(cmd:string,args?:Record<string,unknown>)=>Promise<T>
  onActivity?:(value:Activity|null)=>void
}
export type Stat = [number,string]
export type Scan = {at:number, count:number, size:number, skipped:number, dirs:Stat[], files:Stat[]}
export type CleanupAction = {
  title:string, path:string, size:number, before:number|null, note:string,
  command?:string|null, protected?:boolean
}
export type Report = {
  actions?:CleanupAction[]|null, legacy?:boolean,
  at:number, base:number|null, manual:boolean, percent:number, thread:string|null,
  text:string, error:string|null,
  rows:{path:string, size:number, before:number|null, kind:string}[]
}
export type Detail = {
  drive:Volume, path:string, rule:Schedule, checked:number, alert:boolean,
  scan:Scan|null, report:Report|null, report_path?:string|null, activity:Activity|null
}
export function size(n:number) {
  const i = Math.max(0, Math.min(4, Math.floor(Math.log10(Math.max(1,Math.abs(n)))/3)))
  return +(n / 1000**i).toFixed(2)+' '+['B','KB','MB','GB','TB'][i]
}
export function stamp(at:number) {
  return new Date(at).toLocaleString('zh-CN',{month:'2-digit',day:'2-digit',hour:'2-digit',minute:'2-digit',hour12:false})
}
export const nameOf = (path:string) => path.split('\\').at(-1) || path
