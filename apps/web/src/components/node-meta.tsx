import { AlarmClockIcon, CalendarClockIcon, CalendarIcon, TriangleAlertIcon } from 'lucide-react'
import type { NodeDetail } from '@/api/client'
import { Badge } from '@/components/ui/badge'
import { cn } from '@/lib/utils'
import { daysFrom, describeTimestamp, todayIso } from '@/lib/org'

export function KeywordBadge({ keyword, done }: { keyword?: string | null; done: boolean }) {
  if (!keyword) {
    return null
  }
  return (
    <Badge
      variant={done ? 'secondary' : 'outline'}
      className={cn('font-mono text-[0.7rem] tracking-wide', done && 'text-muted-foreground')}
    >
      {keyword}
    </Badge>
  )
}

export function PriorityBadge({ priority }: { priority?: string | null }) {
  if (!priority) {
    return null
  }
  return (
    <span className="font-mono text-xs font-semibold text-muted-foreground" title={`Priority ${priority}`}>
      [#{priority}]
    </span>
  )
}

export function TagList({ tags }: { tags: string[] }) {
  if (tags.length === 0) {
    return null
  }
  return (
    <span className="flex flex-wrap gap-1">
      {tags.map((tag) => (
        <span key={tag} className="rounded-sm bg-muted px-1.5 py-0.5 font-mono text-[0.7rem] text-muted-foreground">
          :{tag}:
        </span>
      ))}
    </span>
  )
}

export function PlanningChips({ node, today = todayIso() }: { node: NodeDetail; today?: string }) {
  const { scheduled, deadline } = node.view.planning
  const open = !node.view.is_done
  return (
    <span className="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-muted-foreground">
      {scheduled && (
        <span className="inline-flex items-center gap-1">
          <CalendarIcon className="size-3.5" />
          {describeTimestamp(scheduled)}
        </span>
      )}
      {deadline && <DeadlineChip date={deadline.date} label={describeTimestamp(deadline)} open={open} today={today} />}
    </span>
  )
}

function DeadlineChip({ date, label, open, today }: { date: string; label: string; open: boolean; today: string }) {
  const days = daysFrom(today, date)
  if (open && days < 0) {
    return (
      <span className="inline-flex items-center gap-1 text-foreground">
        <TriangleAlertIcon className="size-3.5 text-status-critical" />
        Overdue · {label}
      </span>
    )
  }
  if (open && days <= 7) {
    return (
      <span className="inline-flex items-center gap-1 text-foreground">
        <AlarmClockIcon className="size-3.5 text-status-serious" />
        {days === 0 ? 'Due today' : `Due in ${days}d`} · {label}
      </span>
    )
  }
  return (
    <span className="inline-flex items-center gap-1">
      <CalendarClockIcon className="size-3.5" />
      Deadline · {label}
    </span>
  )
}
