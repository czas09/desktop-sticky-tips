import type { Detail, DiskPreview, Schedule } from '../../src/disk/types'
import { drives, deferredDetails, type Entry } from './samples'

// 只在正式版离线预览入口注入。目录、报告和会话不会访问本机。
export function diskPreview(): DiskPreview {
  const gb=1e9
  const examples=new Map<string,Detail>()
  for(const drive of Object.values(drives)){
    const path=drive.id+':\\'
    examples.set(path,{
      drive:{root:path,serial:0,used:drive.used*gb,total:drive.total*gb},
      path,rule:{enabled:false,auto:false,morning:'10:00',afternoon:'14:00',threshold:90},
      checked:0,alert:false,scan:null,report:null,activity:null
    })
  }
  let generation=0
  const api:DiskPreview={
    async invoke<T>(cmd:string,args?:Record<string,unknown>):Promise<T> {
      if(cmd==='disk_volumes')return [...examples.values()].filter(e=>e.path===e.drive.root).map(e=>e.drive) as T
      if(cmd==='disk_stop'){
        generation++
        api.onActivity?.(null)
        return undefined as T
      }
      const target=String(args?.path)
      const parent=examples.get(target.slice(0,3))!
      if(!examples.has(target))examples.set(target,{...parent,path:target,scan:null,report:null})
      const d=examples.get(target)!
      d.rule=parent.rule
      if(cmd==='disk_detail')return structuredClone(d) as T
      if(cmd==='disk_settings')d.rule={...args!.rule as Schedule}
      if(cmd==='disk_start'){
        const id=++generation
        const current=d.path.startsWith('D')?drives.D:drives.C
        let root=current.root
        for(const part of target.slice(3).split('\\').filter(Boolean)){
          const child=(root.children??deferredDetails[root.name])?.find(e=>e.name===part)
          if(!child)throw new Error('未找到示例目录')
          root=child
        }
        const prior=d.scan
        const count=root.files??0
        api.onActivity?.({path:d.path,count:Math.round(count/3),scheduled:false,phase:'scan'})
        await new Promise(resolve=>setTimeout(resolve,1200))
        if(id!==generation)return undefined as T
        const at=Date.now()
        const detail:NonNullable<Detail['scan']>={at,count,size:root.size*gb,skipped:3,dirs:[],files:[]}
        function visit(entry:Entry,p:string){
          if(entry.kind==='group')return
          const path=p+entry.name
          const items=entry.kind==='file'?detail.files:detail.dirs
          items.push([entry.size*gb,path])
          entry.children?.forEach(e=>visit(e,path+'\\'))
        }
        const prefix=d.path.endsWith('\\')?d.path:d.path+'\\'
        ;(root.children??deferredDetails[root.name]??[]).forEach(e=>visit(e,prefix))
        detail.dirs.sort((a,b)=>b[0]-a[0])
        detail.files.sort((a,b)=>b[0]-a[0])
        d.scan=detail
        if(args!.analyze){
          api.onActivity?.({path:d.path,count,scheduled:false,phase:'codex'})
          await new Promise(resolve=>setTimeout(resolve,1200))
          if(id!==generation)return undefined as T
          d.report={at,base:prior?.at??null,manual:true,percent:Math.floor(1000*current.used/current.total)/10,thread:null,error:null,
            text:'模拟报告 · '+(prior?'与上次快照相比，目录用量没有变化。':'暂无历史快照，建议先检查大目录中的缓存和归档，保留原始资料。'),
            rows:detail.dirs.slice(0,5).map(([size,path])=>({size,path,before:prior?size:null,kind:'示例目录'}))}
        }
        api.onActivity?.(null)
      }
      return undefined as T
    }
  }
  return api
}
