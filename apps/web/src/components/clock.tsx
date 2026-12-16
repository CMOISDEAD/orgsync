import { differenceInSeconds, parseISO } from 'date-fns'
import { PlayIcon, SquareIcon, TimerIcon } from 'lucide-react'
import { useEffect, useState } from 'react'
import type { NodeDetail } from '@/api/client'
import { useActiveClock, useNodeActions } from '@/api/hooks'
import { Button } from '@/components/ui/button'
import { clockedMinutes, formatElapsed, formatMinutes, isRunning } from '@/lib/clock'
import { cn } from '@/lib/utils'

function useNow(intervalMs: number) {
  const [now, setNow] = useState(() => new Date())
  useEffect(() => {
    const timer = window.setInterval(() => setNow(new Date()), intervalMs)
    return () => window.clearInterval(timer)
  }, [intervalMs])
  return now
}

export function ClockButton({ node, className }: { node: NodeDetail; className?: string }) {
  const actions = useNodeActions()
  const running = isRunning(node)
  const label = running ? 'Clock out' : 'Clock in'
  return (
    <Button
      type="button"
      variant="ghost"
      size="icon"
      aria-label={label}
      title={label}
      disabled={actions.isPending}
      className={cn(
        'size-7',
        running ? 'text-status-good' : 'text-muted-foreground md:opacity-0 md:group-hover:opacity-100 md:focus-visible:opacity-100',
        className,
      )}
      onClick={(event) => {
        event.stopPropagation()
        actions.mutate({ id: node.id, actions: [{ action: running ? 'clock_out' : 'clock_in' }] })
      }}
    >
      {running ? <SquareIcon className="fill-current" /> : <PlayIcon />}
    </Button>
  )
}

export function ClockedChip({ node }: { node: NodeDetail }) {
  const minutes = clockedMinutes(node)
  if (node.view.clocks.length === 0) {
    return null
  }
  return (
    <span className="inline-flex items-center gap-1 text-xs tabular-nums text-muted-foreground" title="Time clocked">
      <TimerIcon className="size-3.5" />
      {formatMinutes(minutes)}
    </span>
  )
}

export function ActiveClock() {
  const active = useActiveClock()
  const actions = useNodeActions()
  const now = useNow(1000)
  const clock = active.data
  if (!clock) {
    return null
  }
  const elapsed = differenceInSeconds(now, parseISO(clock.start))
  return (
    <div className="flex min-w-0 items-center gap-2 rounded-full border bg-muted/50 py-0.5 pr-0.5 pl-3 text-sm">
      <span className="relative flex size-2 shrink-0">
        <span className="absolute inline-flex size-full animate-ping rounded-full bg-status-good opacity-60" />
        <span className="relative inline-flex size-2 rounded-full bg-status-good" />
      </span>
      <span className="max-w-48 truncate" title={clock.path}>
        {clock.node.view.title}
      </span>
      <span className="font-mono tabular-nums text-muted-foreground">{formatElapsed(elapsed)}</span>
      <Button
        type="button"
        variant="ghost"
        size="icon"
        className="size-7 rounded-full"
        aria-label="Clock out"
        title="Clock out"
        disabled={actions.isPending}
        onClick={() => actions.mutate({ id: clock.node.id, actions: [{ action: 'clock_out' }] })}
      >
        <SquareIcon className="fill-current" />
      </Button>
    </div>
  )
}

export function ClockSection({ node }: { node: NodeDetail }) {
  const clocks = node.view.clocks
  return (
    <div className="grid gap-2">
      <div className="flex items-center justify-between">
        <span className="text-sm font-medium">Time</span>
        <div className="flex items-center gap-2">
          <span className="text-sm tabular-nums text-muted-foreground">{formatMinutes(clockedMinutes(node))}</span>
          <ClockButton node={node} className="opacity-100 md:opacity-100" />
        </div>
      </div>
      {clocks.length > 0 && (
        <ul className="grid max-h-32 gap-1 overflow-y-auto rounded-md border p-2 font-mono text-xs text-muted-foreground">
          {clocks.map((clock) => (
            <li key={clock.start} className="flex justify-between gap-2">
              <span>{clock.start.replace('T', ' ').slice(0, 16)}</span>
              <span>{clock.end ? formatMinutes(Math.floor(differenceInSeconds(parseISO(clock.end), parseISO(clock.start)) / 60)) : 'running'}</span>
            </li>
          ))}
        </ul>
      )}
    </div>
  )
}
