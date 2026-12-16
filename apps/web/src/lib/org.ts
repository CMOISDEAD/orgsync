import { differenceInCalendarDays, format, parseISO } from 'date-fns'
import type { Schemas, Timestamp, TodoKeywords } from '@/api/client'

export const DEFAULT_KEYWORDS: TodoKeywords = { todo: ['TODO'], done: ['DONE'] }

const REPEAT_SYMBOLS: Record<Schemas['RepeatKind'], string> = {
  cumulate: '+',
  catch_up: '++',
  restart: '.+',
}

const UNIT_SYMBOLS: Record<Schemas['Unit'], string> = {
  hour: 'h',
  day: 'd',
  week: 'w',
  month: 'm',
  year: 'y',
}

export function formatRepeater(repeater: Schemas['Repeater']): string {
  return `${REPEAT_SYMBOLS[repeater.kind]}${repeater.interval.value}${UNIT_SYMBOLS[repeater.interval.unit]}`
}

export function parseRepeater(text: string): Schemas['Repeater'] | null {
  const match = /^(\.\+|\+\+|\+)(\d+)([hdwmy])$/.exec(text)
  if (!match) {
    return null
  }
  const kind = (Object.keys(REPEAT_SYMBOLS) as Schemas['RepeatKind'][]).find((key) => REPEAT_SYMBOLS[key] === match[1])
  const unit = (Object.keys(UNIT_SYMBOLS) as Schemas['Unit'][]).find((key) => UNIT_SYMBOLS[key] === match[3])
  return kind && unit ? { kind, interval: { value: Number(match[2]), unit } } : null
}

export function formatTimestamp(timestamp: Timestamp): string {
  const [open, close] = timestamp.active ? ['<', '>'] : ['[', ']']
  const parts = [format(parseISO(timestamp.date), 'yyyy-MM-dd EEE')]
  if (timestamp.time) {
    parts.push(
      timestamp.end_time
        ? `${timestamp.time.slice(0, 5)}-${timestamp.end_time.slice(0, 5)}`
        : timestamp.time.slice(0, 5),
    )
  }
  if (timestamp.repeater) {
    const { kind, interval } = timestamp.repeater
    parts.push(`${REPEAT_SYMBOLS[kind]}${interval.value}${UNIT_SYMBOLS[interval.unit]}`)
  }
  if (timestamp.warning) {
    parts.push(`-${timestamp.warning.value}${UNIT_SYMBOLS[timestamp.warning.unit]}`)
  }
  return `${open}${parts.join(' ')}${close}`
}

export function withDate(timestamp: Timestamp | null | undefined, date: Date): Timestamp {
  return {
    active: true,
    time: null,
    end_time: null,
    repeater: null,
    warning: null,
    ...timestamp,
    date: format(date, 'yyyy-MM-dd'),
  }
}

export function describeTimestamp(timestamp: Timestamp): string {
  const date = format(parseISO(timestamp.date), 'EEE d MMM')
  const time = timestamp.time ? ` ${timestamp.time.slice(0, 5)}` : ''
  const repeat = timestamp.repeater
    ? ` ${REPEAT_SYMBOLS[timestamp.repeater.kind]}${timestamp.repeater.interval.value}${UNIT_SYMBOLS[timestamp.repeater.interval.unit]}`
    : ''
  return `${date}${time}${repeat}`
}

export function daysFrom(today: string, date: string): number {
  return differenceInCalendarDays(parseISO(date), parseISO(today))
}

export function nextKeyword(keyword: string | null | undefined, keywords: TodoKeywords): string | null {
  if (!keyword) {
    return keywords.todo[0] ?? null
  }
  if (keywords.done.includes(keyword)) {
    return keywords.todo[0] ?? null
  }
  return keywords.done[0] ?? null
}

export function toggleDone(isDone: boolean, keywords: TodoKeywords): string | null {
  return isDone ? (keywords.todo[0] ?? null) : (keywords.done[0] ?? null)
}

export function todayIso(): string {
  return format(new Date(), 'yyyy-MM-dd')
}

export function formatTimeRange(time: string, end?: string | null): string {
  return end ? `${time.slice(0, 5)}–${end.slice(0, 5)}` : time.slice(0, 5)
}
