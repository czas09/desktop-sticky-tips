import type { Preview, Query, Sum } from '../../src/usage'
// 演示时钟固定在 12 月 17 日。仅使用可复算的合成调用，金额使用纳美元。
const rates = {
  'GPT-6.3 Astra': [8, .4, 10, 40],
  'Gemini 4 Neon': [3, .15, null, 15],
  'Gemini 4 Hydrogen': [1.5, .075, null, 7.5]
} as const
type Model = keyof typeof rates
type Request = [Model, number, number, number, number]

function quote([model, input, read, write, output]: Request) {
  const prompt = input + read + write
  const long = model === 'GPT-6.3 Astra' && prompt > 272000
  const prices = long ? [16, .8, 20, 60] : rates[model]
  const counts = [input, read, write, output]
  const cost = counts.reduce((sum,n,i) => sum + Math.round(n * (prices[i] ?? 0) * 1000), 0)
  return { model: String(model), counts, prices: [...prices], long, cost: write && prices[2] === null ? null : cost }
}
function session(id: string, day: number, time: string, requests: Request[], cli = false) {
  const date = new Date(Date.UTC(2026, 11, 17 - day))
  const dateLabel = day === 0 ? '今天' : day === 1 ? '昨天' : `${date.getUTCMonth()+1}月${date.getUTCDate()}日`
  return { id, day, time, dateLabel, source: id.startsWith('A') ? 'Codex' : 'Antigravity', cli, calls: requests.map(quote) }
}
const astra = 'GPT-6.3 Astra', neon = 'Gemini 4 Neon', hydrogen = 'Gemini 4 Hydrogen'
const samples = [
  session('A01', 0, '15:26', [[astra,20000,80000,0,5000], [astra,50000,250000,0,2000]]),
  session('B01', 0, '10:08', [[neon,20000,80000,0,5000], [hydrogen,30000,40000,0,2000]]),
  session('B02', 1, '17:05', [[neon,40000,120000,0,8000]]),
  session('A02', 1, '15:37', [[astra,25100,88100,0,3100]]),
  session('A03', 2, '13:21', [[astra,35000,150000,10000,5000]]),
  session('B03', 2, '09:55', [[hydrogen,30000,60000,0,12000]], true),
  session('B04', 3, '16:50', [[neon,20000,92000,0,3300]]),
  session('A04', 4, '11:00', [[astra,64000,235000,0,4100]]),
  session('A05', 4, '10:12', [[astra,10100,50100,0,2100]]),
  session('B05', 5, '19:18', [[hydrogen,30000,60000,0,12000]]),
  session('A06', 6, '14:47', [[astra,20000,80000,0,5000]]),
  session('B06', 12, '09:33', [[hydrogen,7400,3200,0,3300]], true),
  session('A07', 40, '16:02', [[astra,42000,130000,0,5400]])
]
export type Session = typeof samples[number]
export type Call = Session['calls'][number]

export function sampleSessions(scene: string) {
  if (scene === 'empty') return []
  if (scene !== 'partial') return samples
  const missing = session('B07', 0, '15:52', [[neon,20000,50000,0,3000]])
  missing.calls[0] = { ...missing.calls[0], model: '未识别的模型', prices: [], cost: null }
  return [missing, ...samples]
}

export function total(calls: Call[]) {
  const counts = [0,0,0,0]
  let cost = 0, missing = 0
  for (const c of calls) {
    if (c.cost === null) missing++
    else cost += c.cost
    c.counts.forEach((n,i) => counts[i] += n)
  }
  const prompt = counts[0] + counts[1] + counts[2]
  const hit = prompt ? Math.round(1000 * counts[1]/prompt)/10 : null
  return { counts, tokens: prompt + counts[3], cost, missing, hit, count: calls.length }
}


export function preview(scene: string): Preview {
  function get(q: Query) {
    const days = ({ Today: 1, Week: 7, Month: 30 } as Record<string, number>)[q.period]
    const rows = sampleSessions(scene).filter(s => !days || s.day < days)
    const summary = total(rows.flatMap(s => s.calls))
    function group(source: boolean) {
      const map: Record<string, Call[]> = {}
      for (const row of rows) for (const call of row.calls) {
        const key = source ? row.source : call.model
        ;(map[key] ??= []).push(call)
      }
      return Object.fromEntries(Object.entries(map).map(([k,v]) => [k, total(v)])) as Record<string, Sum>
    }
    const sessions = rows.flatMap(row => {
      const calls = row.calls.filter(c => (!q.source || row.source === q.source) && (!q.model || c.model === q.model))
      return calls.length ? [{ ...row, calls, channel: row.cli ? 'CLI' : '', at: 0,
        sum: total(calls), models: [...new Set(calls.map(c => c.model))] }] : []
    })
    if (q.sort === 'Cost') sessions.sort((a,b) => b.sum.cost - a.sum.cost)
    if (q.sort === 'Tokens') sessions.sort((a,b) => b.sum.tokens - a.sum.tokens)
    return { summary, sessions, count: sessions.length, next: null, revision: 1, price_version: '2026-12-21.1',
      sources: group(true), models: group(false) }
  }
  return { snapshot: get, session(q, id) {
    const row = get(q).sessions.find(s => s.id === id)
    return row ? { row, next: null, calls: row.calls.map(c => ({ ...c, above: c.long ? 272000 : 0,
      prices: c.prices.map(p => p == null ? null : p * 1000),
      parts: c.prices.map((p,i) => p == null ? null : p * 1000 * c.counts[i]) })) } : null
  } }
}
