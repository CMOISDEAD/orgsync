import { addDays, format, isToday, parseISO, startOfWeek } from 'date-fns'
import { ChevronLeftIcon, ChevronRightIcon } from 'lucide-react'
import { useState } from 'react'
import type { AgendaItem, NodeDetail } from '@/api/client'
import { useAgenda } from '@/api/hooks'
import { NodeEditor } from '@/components/node-editor'
import { PageHeader } from '@/components/page-header'
import { TaskRow } from '@/components/task-row'
import { Button } from '@/components/ui/button'
import { Card, CardContent } from '@/components/ui/card'
import { Skeleton } from '@/components/ui/skeleton'
import { useDocumentIndex } from '@/lib/keywords'
import { cn } from '@/lib/utils'
import { formatTimeRange, todayIso } from '@/lib/org'

function describeKind(item: AgendaItem): string {
  switch (item.kind) {
    case 'deadline_overdue':
      return `Deadline ${item.days}d ago`
    case 'deadline':
      return 'Deadline'
    case 'deadline_upcoming':
      return `Due in ${item.days}d`
    case 'scheduled_past':
      return `Scheduled ${item.days}d ago`
    case 'scheduled':
      return 'Scheduled'
    case 'event':
      return 'Event'
  }
}

export function AgendaPage() {
  const today = todayIso()
  const [weekStart, setWeekStart] = useState(() => startOfWeek(parseISO(today), { weekStartsOn: 1 }))
  const from = format(weekStart, 'yyyy-MM-dd')
  const to = format(addDays(weekStart, 6), 'yyyy-MM-dd')
  const agenda = useAgenda(from, to, today)
  const index = useDocumentIndex()
  const [editing, setEditing] = useState<NodeDetail | null>(null)

  const days = Array.from({ length: 7 }, (_, offset) => format(addDays(weekStart, offset), 'yyyy-MM-dd'))
  const byDay = new Map<string, AgendaItem[]>()
  for (const item of agenda.data ?? []) {
    byDay.set(item.date, [...(byDay.get(item.date) ?? []), item])
  }

  return (
    <>
      <PageHeader
        title="Agenda"
        description={`${format(weekStart, 'd MMM')} – ${format(addDays(weekStart, 6), 'd MMM yyyy')}`}
        actions={
          <>
            <Button variant="outline" size="icon" aria-label="Previous week" onClick={() => setWeekStart((week) => addDays(week, -7))}>
              <ChevronLeftIcon />
            </Button>
            <Button variant="outline" onClick={() => setWeekStart(startOfWeek(parseISO(today), { weekStartsOn: 1 }))}>
              This week
            </Button>
            <Button variant="outline" size="icon" aria-label="Next week" onClick={() => setWeekStart((week) => addDays(week, 7))}>
              <ChevronRightIcon />
            </Button>
          </>
        }
      />
      {agenda.isPending ? (
        <div className="grid gap-3">
          {days.map((day) => (
            <Skeleton key={day} className="h-20" />
          ))}
        </div>
      ) : (
        <div className={cn('grid gap-3 transition-opacity', agenda.isPlaceholderData && 'opacity-60')}>
          {days.map((day) => {
            const items = byDay.get(day) ?? []
            const current = isToday(parseISO(day))
            return (
              <Card key={day} className={cn('gap-0 py-0', current && 'ring-2 ring-ring/40')}>
                <div className="flex items-baseline gap-2 border-b px-4 py-2.5">
                  <span className="font-medium">{format(parseISO(day), 'EEEE')}</span>
                  <span className="text-sm text-muted-foreground">{format(parseISO(day), 'd MMMM')}</span>
                  {current && <span className="ml-auto text-xs font-medium">Today</span>}
                </div>
                <CardContent className="px-2 py-1">
                  {items.length === 0 ? (
                    <p className="px-2 py-2 text-sm text-muted-foreground">Nothing planned.</p>
                  ) : (
                    items.map((item, position) => (
                      <TaskRow
                        key={`${item.node.id}-${item.kind}-${position}`}
                        node={item.node}
                        keywords={index.keywords(item.node.document_id)}
                        today={today}
                        onOpen={setEditing}
                        aside={
                          <div className="text-right">
                            <div className="text-foreground">
                              {item.time ? `${formatTimeRange(item.time, item.end_time)} · ` : ''}
                              {describeKind(item)}
                            </div>
                            <div className="max-w-40 truncate font-mono">{item.path}</div>
                          </div>
                        }
                      />
                    ))
                  )}
                </CardContent>
              </Card>
            )
          })}
        </div>
      )}
      <NodeEditor
        node={editing}
        keywords={editing ? index.keywords(editing.document_id) : { todo: [], done: [] }}
        path={editing ? index.path(editing.document_id) : undefined}
        onClose={() => setEditing(null)}
      />
    </>
  )
}
