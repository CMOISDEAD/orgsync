import { differenceInSeconds, parseISO } from 'date-fns'
import type { NodeDetail } from '@/api/client'

export function isRunning(node: NodeDetail): boolean {
  return node.view.clocks.some((clock) => clock.end == null)
}

export function clockedMinutes(node: NodeDetail, now = new Date()): number {
  return node.view.clocks.reduce((total, clock) => {
    const end = clock.end ? parseISO(clock.end) : now
    return total + Math.max(0, Math.floor(differenceInSeconds(end, parseISO(clock.start)) / 60))
  }, 0)
}

export function formatMinutes(minutes: number): string {
  const hours = Math.floor(minutes / 60)
  const rest = minutes % 60
  if (hours === 0) {
    return `${rest}m`
  }
  return rest === 0 ? `${hours}h` : `${hours}h ${rest}m`
}

export function formatElapsed(seconds: number): string {
  const safe = Math.max(0, seconds)
  const hours = Math.floor(safe / 3600)
  const minutes = Math.floor((safe % 3600) / 60)
  const rest = safe % 60
  return `${hours}:${String(minutes).padStart(2, '0')}:${String(rest).padStart(2, '0')}`
}
