// 演示时钟固定在 12 月 17 日。仅使用可复算的合成调用，金额保留到微美元。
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
  const cost = counts.reduce((sum,n,i) => sum + Math.round(n * (prices[i] ?? 0)), 0)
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

export const number = (n: number) => n.toLocaleString('en-US')
export function money(micro: number) {
  return micro > 0 && micro < 1000 ? '< $0.001' : '$' + (micro/1e6).toFixed(3)
}
export function estimate(t: ReturnType<typeof total>, labelMissing = true) {
  if (!t.count || t.count === t.missing) return '—'
  return (t.missing && labelMissing ? '已估 ' : '') + money(t.cost)
}
export const kinds = ['普通输入', '缓存读取', '缓存写入', '输出']
