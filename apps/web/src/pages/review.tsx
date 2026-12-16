import { addDays, format, parseISO, startOfWeek } from 'date-fns'
import { ChevronLeftIcon, ChevronRightIcon, CircleCheckIcon, TimerIcon, TriangleAlertIcon, UsersIcon } from 'lucide-react'
import { type ComponentType, type ReactNode, useState } from 'react'
import { Bar, BarChart, CartesianGrid, XAxis, YAxis } from 'recharts'
import type { AgendaItem, NodeDetail, Review } from '@/api/client'
import { useReview } from '@/api/hooks'
import { NodeEditor } from '@/components/node-editor'
import { PageHeader } from '@/components/page-header'
import { TaskRow } from '@/components/task-row'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { type ChartConfig, ChartContainer, ChartTooltip, ChartTooltipContent } from '@/components/ui/chart'
import { Skeleton } from '@/components/ui/skeleton'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs'
import { formatMinutes } from '@/lib/clock'
import { useDocumentIndex } from '@/lib/keywords'
import { formatTimeRange, todayIso } from '@/lib/org'
import { cn } from '@/lib/utils'

const hoursConfig = {
  hours: { label: 'Clocked', color: 'var(--viz-series)' },
} satisfies ChartConfig

export function ReviewPage() {
  const today = todayIso()
  const thisWeek = startOfWeek(parseISO(today), { weekStartsOn: 1 })
  const [weekStart, setWeekStart] = useState(thisWeek)
  const from = format(weekStart, 'yyyy-MM-dd')
  const to = format(addDays(weekStart, 6), 'yyyy-MM-dd')
  const review = useReview(from, to, today)
  const index = useDocumentIndex()
  const [editing, setEditing] = useState<NodeDetail | null>(null)

  const row = (node: NodeDetail, aside: ReactNode, key: string) => (
    <TaskRow key={key} node={node} keywords={index.keywords(node.document_id)} today={today} onOpen={setEditing} aside={aside} />
  )

  return (
    <>
      <PageHeader
        title="Weekly review"
        description={`${format(weekStart, 'd MMM')} – ${format(addDays(weekStart, 6), 'd MMM yyyy')}`}
        actions={
          <>
            <Button variant="outline" size="icon" aria-label="Previous week" onClick={() => setWeekStart((week) => addDays(week, -7))}>
              <ChevronLeftIcon />
            </Button>
            <Button variant="outline" onClick={() => setWeekStart(thisWeek)}>
              This week
            </Button>
            <Button variant="outline" size="icon" aria-label="Next week" onClick={() => setWeekStart((week) => addDays(week, 7))}>
              <ChevronRightIcon />
            </Button>
          </>
        }
      />
      {review.isError && (
        <Alert variant="destructive">
          <TriangleAlertIcon />
          <AlertTitle>Could not load the review</AlertTitle>
          <AlertDescription>{review.error.message}</AlertDescription>
        </Alert>
      )}
      {review.isPending && <ReviewSkeleton />}
      {review.data && (
        <div className={cn('grid gap-4 transition-opacity', review.isPlaceholderData && 'opacity-60')}>
          <div className="grid grid-cols-2 gap-4 xl:grid-cols-4">
            <StatTile label="Time clocked" value={formatMinutes(review.data.clocked_minutes)} icon={TimerIcon} note={`${review.data.by_task.length} ${review.data.by_task.length === 1 ? 'task' : 'tasks'}`} />
            <StatTile label="Completed" value={review.data.completed.length} icon={CircleCheckIcon} iconClass="text-status-good" />
            <StatTile label="Events" value={review.data.events.length} icon={UsersIcon} />
            <StatTile
              label="Overdue"
              value={review.data.overdue.length}
              icon={TriangleAlertIcon}
              iconClass={review.data.overdue.length > 0 ? 'text-status-critical' : undefined}
              note={review.data.overdue.length > 0 ? 'Past deadline' : 'Nothing late'}
            />
          </div>
          <HoursCard review={review.data} />
          <div className="grid gap-4 lg:grid-cols-2">
            <TagsCard review={review.data} />
            <ListCard title="Time by task" description="Clocked this week" empty="Nothing clocked this week.">
              {review.data.by_task.map((task) =>
                row(task.node, <Aside primary={formatMinutes(task.minutes)} path={task.path} />, task.node.id),
              )}
            </ListCard>
          </div>
          <div className="grid gap-4 lg:grid-cols-2">
            <ListCard title="Completed" description="Closed this week, including repeats" empty="Nothing closed this week.">
              {review.data.completed.map((task) =>
                row(task.node, <Aside primary={format(parseISO(task.at), 'EEE d · HH:mm')} path={task.path} />, `${task.node.id}-${task.at}`),
              )}
            </ListCard>
            <ListCard title="Events" description="Meetings and other timestamped headings" empty="No events this week.">
              {review.data.events.map((item) => row(item.node, <AgendaAside item={item} />, `${item.node.id}-${item.date}`))}
            </ListCard>
          </div>
          <div className="grid gap-4 lg:grid-cols-2">
            <ListCard title="Overdue" description="Open tasks past their deadline" empty="Nothing overdue.">
              {review.data.overdue.map((task) => row(task.node, <Aside path={task.path} />, task.node.id))}
            </ListCard>
            <ListCard title="Next week" description="Scheduled, deadlines and events" empty="Nothing planned for next week.">
              {review.data.upcoming.map((item) => row(item.node, <AgendaAside item={item} />, `${item.node.id}-${item.date}-${item.kind}`))}
            </ListCard>
          </div>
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

function StatTile({
  label,
  value,
  icon: Icon,
  iconClass,
  note,
}: {
  label: string
  value: ReactNode
  icon: ComponentType<{ className?: string }>
  iconClass?: string
  note?: ReactNode
}) {
  return (
    <Card className="gap-2 py-4">
      <CardHeader className="px-4">
        <CardDescription className="flex items-center gap-1.5">
          <Icon className={cn('size-4', iconClass)} />
          {label}
        </CardDescription>
      </CardHeader>
      <CardContent className="px-4">
        <div className="text-3xl font-semibold tabular-nums">{value}</div>
        {note && <p className="mt-1 text-xs text-muted-foreground">{note}</p>}
      </CardContent>
    </Card>
  )
}

function HoursCard({ review }: { review: Review }) {
  const data = review.by_day.map((day) => ({
    date: day.date,
    label: format(parseISO(day.date), 'EEE d'),
    minutes: day.minutes,
    hours: Math.round((day.minutes / 60) * 10) / 10,
  }))
  return (
    <Card>
      <Tabs defaultValue="chart" className="gap-0">
        <CardHeader>
          <CardTitle>Time per day</CardTitle>
          <CardDescription>{formatMinutes(review.clocked_minutes)} clocked this week</CardDescription>
          <CardAction>
            <TabsList>
              <TabsTrigger value="chart">Chart</TabsTrigger>
              <TabsTrigger value="table">Table</TabsTrigger>
            </TabsList>
          </CardAction>
        </CardHeader>
        <CardContent className="pt-4">
          <TabsContent value="chart">
            <ChartContainer config={hoursConfig} className="aspect-auto h-60 w-full">
              <BarChart data={data} margin={{ top: 8, right: 8, left: 0, bottom: 0 }}>
                <CartesianGrid vertical={false} stroke="var(--viz-grid)" />
                <XAxis dataKey="label" tickLine={false} axisLine={{ stroke: 'var(--viz-axis)' }} tickMargin={8} />
                <YAxis allowDecimals={false} tickLine={false} axisLine={false} width={36} tickFormatter={(value: number) => `${value}h`} />
                <ChartTooltip
                  cursor={{ fill: 'var(--muted)', opacity: 0.6 }}
                  content={
                    <ChartTooltipContent
                      indicator="line"
                      formatter={(_, __, item) => (
                        <span className="font-mono tabular-nums">{formatMinutes((item.payload as { minutes: number }).minutes)}</span>
                      )}
                    />
                  }
                />
                <Bar dataKey="hours" fill="var(--color-hours)" radius={[4, 4, 0, 0]} maxBarSize={32} />
              </BarChart>
            </ChartContainer>
          </TabsContent>
          <TabsContent value="table">
            <table className="w-full text-sm">
              <thead className="text-left text-muted-foreground">
                <tr>
                  <th className="py-1.5 font-medium">Day</th>
                  <th className="py-1.5 text-right font-medium">Clocked</th>
                </tr>
              </thead>
              <tbody className="tabular-nums">
                {data.map((day) => (
                  <tr key={day.date} className="border-t">
                    <td className="py-1.5">{format(parseISO(day.date), 'EEEE d MMM')}</td>
                    <td className="py-1.5 text-right">{formatMinutes(day.minutes)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </TabsContent>
        </CardContent>
      </Tabs>
    </Card>
  )
}

function TagsCard({ review }: { review: Review }) {
  const max = Math.max(1, ...review.by_tag.map((row) => row.minutes))
  return (
    <Card>
      <CardHeader>
        <CardTitle>Time by tag</CardTitle>
        <CardDescription>Tags are inherited from parent headings</CardDescription>
      </CardHeader>
      <CardContent>
        {review.by_tag.length === 0 ? (
          <Empty>Nothing clocked this week.</Empty>
        ) : (
          <ul className="grid gap-2">
            {review.by_tag.map((row) => (
              <li key={row.tag ?? ''} className="grid grid-cols-[minmax(0,7rem)_1fr] items-center gap-3 text-sm">
                <span className="truncate font-mono text-xs">{row.tag ? `:${row.tag}:` : 'Untagged'}</span>
                <div className="flex items-center gap-2" title={formatMinutes(row.minutes)}>
                  <div className="h-4 rounded-r-sm bg-viz-series" style={{ width: `${(row.minutes / max) * 80}%`, minWidth: 2 }} />
                  <span className="text-xs tabular-nums text-muted-foreground">{formatMinutes(row.minutes)}</span>
                </div>
              </li>
            ))}
          </ul>
        )}
      </CardContent>
    </Card>
  )
}

function ListCard({ title, description, empty, children }: { title: string; description: string; empty: string; children: ReactNode[] }) {
  return (
    <Card className="gap-2">
      <CardHeader>
        <CardTitle>{title}</CardTitle>
        <CardDescription>{description}</CardDescription>
      </CardHeader>
      <CardContent className="px-2">{children.length === 0 ? <Empty>{empty}</Empty> : children}</CardContent>
    </Card>
  )
}

function Aside({ primary, path }: { primary?: string; path: string }) {
  return (
    <div className="text-right">
      {primary && <div className="tabular-nums text-foreground">{primary}</div>}
      <div className="max-w-40 truncate font-mono">{path}</div>
    </div>
  )
}

function AgendaAside({ item }: { item: AgendaItem }) {
  const day = format(parseISO(item.date), 'EEE d')
  const time = item.time ? ` · ${formatTimeRange(item.time, item.end_time)}` : ''
  const kind = item.kind === 'deadline' ? ' · Deadline' : item.kind === 'scheduled' ? ' · Scheduled' : ''
  return <Aside primary={`${day}${time}${kind}`} path={item.path} />
}

function Empty({ children }: { children: ReactNode }) {
  return <p className="py-6 text-center text-sm text-muted-foreground">{children}</p>
}

function ReviewSkeleton() {
  return (
    <div className="grid gap-4">
      <div className="grid grid-cols-2 gap-4 xl:grid-cols-4">
        {Array.from({ length: 4 }, (_, index) => (
          <Skeleton key={index} className="h-28" />
        ))}
      </div>
      <Skeleton className="h-80" />
    </div>
  )
}
