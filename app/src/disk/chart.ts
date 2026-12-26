export const palette = [
  '#E69F00', '#3B82F6', '#10B981', '#EC4899',
  '#8B5CF6', '#F97316', '#14B8A6', '#E11D48'
]
export const otherColor = '#9CA3AF'
export const freeColor = '#CBD5E1'

export const MAX_SLICES = 8
const R_OUT = 90
const R_IN = 52

export function arcPath(startAngle: number, endAngle: number): string {
  const sweep = endAngle - startAngle
  if (sweep >= Math.PI * 2 - 0.0005) {
    // 整圆用两段半圆弧绘制，避免 SVG 起终点重合
    return [
      `M 0 ${-R_OUT}`,
      `A ${R_OUT} ${R_OUT} 0 1 1 0 ${R_OUT}`,
      `A ${R_OUT} ${R_OUT} 0 1 1 0 ${-R_OUT}`,
      `M 0 ${-R_IN}`,
      `A ${R_IN} ${R_IN} 0 1 0 0 ${R_IN}`,
      `A ${R_IN} ${R_IN} 0 1 0 0 ${-R_IN}`,
      'Z'
    ].join(' ')
  }
  const x1 = Math.sin(startAngle) * R_OUT
  const y1 = -Math.cos(startAngle) * R_OUT
  const x2 = Math.sin(endAngle) * R_OUT
  const y2 = -Math.cos(endAngle) * R_OUT
  const x3 = Math.sin(endAngle) * R_IN
  const y3 = -Math.cos(endAngle) * R_IN
  const x4 = Math.sin(startAngle) * R_IN
  const y4 = -Math.cos(startAngle) * R_IN
  const large = sweep > Math.PI ? 1 : 0
  return `M ${x1.toFixed(2)} ${y1.toFixed(2)} A ${R_OUT} ${R_OUT} 0 ${large} 1 ${x2.toFixed(2)} ${y2.toFixed(2)} L ${x3.toFixed(2)} ${y3.toFixed(2)} A ${R_IN} ${R_IN} 0 ${large} 0 ${x4.toFixed(2)} ${y4.toFixed(2)} Z`
}
