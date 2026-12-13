import { format, parseISO } from 'date-fns'
import { AlarmClockIcon, CalendarIcon, CircleCheckIcon, CircleDotIcon, TriangleAlertIcon } from 'lucide-react'
import { type ComponentType, type ReactNode, useState } from 'react'
import { Link } from 'react-router'
import { Bar, BarChart, CartesianGrid, XAxis, YAxis } from 'recharts'
import type { Stats } from '@/api/client'
import { useStats } from '@/api/hooks'
import { PageHeader } from '@/components/page-header'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { type ChartConfig, ChartContainer, ChartTooltip, ChartTooltipContent } from '@/components/ui/chart'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Skeleton } from '@/components/ui/skeleton'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs'
import { cn } from '@/lib/utils'
import { todayIso } from '@/lib/org'

const RANGES = [7, 14, 30, 90]

const completedConfig = {
  count: { label: 'Completed', color: 'var(--viz-series)' },
} satisfies ChartConfig

export function DashboardPage() {
  const [days, setDays] = useState(14)
  const today = todayIso()
  const stats = useStats(today, days)

  return (
    <>
      <PageHeader title="Dashboard" description={format(parseISO(today), 'EEEE, d MMMM yyyy')} />
      <div className="mb-4 flex items-center gap-2">
        <Select value={String(days)} onValueChange={(value) => setDays(Number(value))}>
          <SelectTrigger className="w-40" aria-label="Range">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {RANGES.map((range) => (
              <SelectItem key={range} value={String(range)}>
                Last {range} days
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      </div>
      {stats.isError && (
        <Alert variant="destructive">
          <TriangleAlertIcon />
          <AlertTitle>Could not load stats</AlertTitle>
          <AlertDescription>{stats.error.message}</AlertDescription>
        </Alert>
      )}
      {stats.isPending && <DashboardSkeleton />}
      {stats.data && (
        <div className={cn('grid gap-4 transition-opacity', stats.isPlaceholderData && 'opacity-60')}>
          <KpiRow stats={stats.data} days={days} />
          <CompletedCard stats={stats.data} days={days} />
          <div className="grid gap-4 lg:grid-cols-2">
            <DocumentsCard stats={stats.data} />
            <TagsCard stats={stats.data} />
          </div>
        </div>
      )}
    </>
  )
}

function KpiRow({ stats, days }: { stats: Stats; days: number }) {
  const completed = stats.completed.reduce((sum, day) => sum + day.count, 0)
  return (
    <div className="grid grid-cols-2 gap-4 md:grid-cols-3 xl:grid-cols-5">
      <StatTile label="Open" value={stats.open} icon={CircleDotIcon} />
      <StatTile
        label="Overdue"
        value={stats.overdue}
        icon={TriangleAlertIcon}
        iconClass={stats.overdue > 0 ? 'text-status-critical' : undefined}
        note={stats.overdue > 0 ? 'Past deadline' : 'Nothing late'}
      />
      <StatTile
        label="Due this week"
        value={stats.due_soon}
        icon={AlarmClockIcon}
        iconClass={stats.due_soon > 0 ? 'text-status-serious' : undefined}
        note="Deadline in 7 days"
      />
      <StatTile label="Scheduled" value={stats.scheduled} icon={CalendarIcon} note="Today or earlier" />
      <StatTile
        label="Done"
        value={stats.done}
        icon={CircleCheckIcon}
        iconClass="text-status-good"
        note={`${completed} in the last ${days} days`}
      />
    </div>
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
  value: number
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
        <div className="text-3xl font-semibold">{value.toLocaleString()}</div>
        {note && <p className="mt-1 text-xs text-muted-foreground">{note}</p>}
      </CardContent>
    </Card>
  )
}

function CompletedCard({ stats, days }: { stats: Stats; days: number }) {
  const data = stats.completed.map((day) => ({
    date: day.date,
    label: format(parseISO(day.date), days > 14 ? 'd MMM' : 'EEE d'),
    count: day.count,
  }))
  const total = data.reduce((sum, day) => sum + day.count, 0)
  return (
    <Card>
      <Tabs defaultValue="chart" className="gap-0">
        <CardHeader>
          <CardTitle>Completed per day</CardTitle>
          <CardDescription>
            {total} closed in the last {days} days
          </CardDescription>
          <CardAction>
            <TabsList>
              <TabsTrigger value="chart">Chart</TabsTrigger>
              <TabsTrigger value="table">Table</TabsTrigger>
            </TabsList>
          </CardAction>
        </CardHeader>
        <CardContent className="pt-4">
          <TabsContent value="chart">
            <ChartContainer config={completedConfig} className="aspect-auto h-60 w-full">
              <BarChart data={data} margin={{ top: 8, right: 8, left: -16, bottom: 0 }}>
                <CartesianGrid vertical={false} stroke="var(--viz-grid)" />
                <XAxis
                  dataKey="label"
                  tickLine={false}
                  axisLine={{ stroke: 'var(--viz-axis)' }}
                  tickMargin={8}
                  minTickGap={12}
                />
                <YAxis allowDecimals={false} tickLine={false} axisLine={false} width={40} />
                <ChartTooltip cursor={{ fill: 'var(--muted)', opacity: 0.6 }} content={<ChartTooltipContent indicator="line" />} />
                <Bar dataKey="count" fill="var(--color-count)" radius={[4, 4, 0, 0]} maxBarSize={24} />
              </BarChart>
            </ChartContainer>
          </TabsContent>
          <TabsContent value="table">
            <div className="max-h-60 overflow-y-auto">
              <table className="w-full text-sm">
                <thead className="sticky top-0 bg-card text-left text-muted-foreground">
                  <tr>
                    <th className="py-1.5 font-medium">Day</th>
                    <th className="py-1.5 text-right font-medium">Completed</th>
                  </tr>
                </thead>
                <tbody className="tabular-nums">
                  {[...data].reverse().map((day) => (
                    <tr key={day.date} className="border-t">
                      <td className="py-1.5">{format(parseISO(day.date), 'EEE d MMM yyyy')}</td>
                      <td className="py-1.5 text-right">{day.count}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </TabsContent>
        </CardContent>
      </Tabs>
    </Card>
  )
}

function DocumentsCard({ stats }: { stats: Stats }) {
  const rows = stats.by_document.filter((row) => row.open + row.done > 0)
  return (
    <Card>
      <CardHeader>
        <CardTitle>Progress by document</CardTitle>
        <CardDescription>Done out of all TODO headings</CardDescription>
      </CardHeader>
      <CardContent>
        {rows.length === 0 ? (
          <Empty>No TODO headings yet.</Empty>
        ) : (
          <ul className="grid gap-3">
            {rows.map((row) => {
              const total = row.open + row.done
              const share = row.done / total
              return (
                <li key={row.document_id} className="grid gap-1.5">
                  <div className="flex items-baseline justify-between gap-3 text-sm">
                    <Link to={`/documents/${row.document_id}`} className="truncate font-mono text-xs hover:underline">
                      {row.path}
                    </Link>
                    <span className="shrink-0 tabular-nums text-muted-foreground">
                      {row.done}/{total}
                    </span>
                  </div>
                  <div
                    className="h-2 overflow-hidden rounded-full bg-viz-track"
                    role="meter"
                    aria-label={`${row.path}: ${row.done} of ${total} done`}
                    aria-valuemin={0}
                    aria-valuemax={total}
                    aria-valuenow={row.done}
                    title={`${row.open} open · ${row.done} done`}
                  >
                    <div className="h-full rounded-full bg-viz-series" style={{ width: `${share * 100}%` }} />
                  </div>
                </li>
              )
            })}
          </ul>
        )}
      </CardContent>
    </Card>
  )
}

function TagsCard({ stats }: { stats: Stats }) {
  const max = Math.max(1, ...stats.by_tag.map((row) => row.open))
  return (
    <Card>
      <CardHeader>
        <CardTitle>Open by tag</CardTitle>
        <CardDescription>Top {stats.by_tag.length || ''} tags on open headings</CardDescription>
      </CardHeader>
      <CardContent>
        {stats.by_tag.length === 0 ? (
          <Empty>No tags on open headings.</Empty>
        ) : (
          <ul className="grid gap-2">
            {stats.by_tag.map((row) => (
              <li key={row.tag} className="grid grid-cols-[minmax(0,7rem)_1fr] items-center gap-3 text-sm">
                <Link to={`/tasks?tag=${encodeURIComponent(row.tag)}`} className="truncate font-mono text-xs hover:underline">
                  :{row.tag}:
                </Link>
                <div className="flex items-center gap-2" title={`${row.open} open`}>
                  <div className="h-4 rounded-r-sm bg-viz-series" style={{ width: `${(row.open / max) * 85}%`, minWidth: 2 }} />
                  <span className="text-xs tabular-nums text-muted-foreground">{row.open}</span>
                </div>
              </li>
            ))}
          </ul>
        )}
        {stats.by_keyword.length > 0 && (
          <div className="mt-5 flex flex-wrap gap-x-4 gap-y-1 border-t pt-3 text-xs text-muted-foreground">
            {stats.by_keyword.map((row) => (
              <span key={`${row.done}-${row.keyword}`}>
                <span className="font-mono">{row.keyword}</span> <span className="tabular-nums text-foreground">{row.count}</span>
              </span>
            ))}
          </div>
        )}
      </CardContent>
    </Card>
  )
}

function Empty({ children }: { children: ReactNode }) {
  return <p className="py-6 text-center text-sm text-muted-foreground">{children}</p>
}

function DashboardSkeleton() {
  return (
    <div className="grid gap-4">
      <div className="grid grid-cols-2 gap-4 md:grid-cols-3 xl:grid-cols-5">
        {Array.from({ length: 5 }, (_, index) => (
          <Skeleton key={index} className="h-28" />
        ))}
      </div>
      <Skeleton className="h-80" />
    </div>
  )
}
