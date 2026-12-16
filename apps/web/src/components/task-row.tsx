import type { ReactNode } from 'react'
import type { NodeDetail, TodoKeywords } from '@/api/client'
import { ClockButton, ClockedChip } from '@/components/clock'
import { DoneToggle } from '@/components/done-toggle'
import { KeywordBadge, PlanningChips, PriorityBadge, TagList } from '@/components/node-meta'
import { cn } from '@/lib/utils'

export function TaskRow({
  node,
  keywords,
  onOpen,
  aside,
  today,
  className,
}: {
  node: NodeDetail
  keywords: TodoKeywords
  onOpen: (node: NodeDetail) => void
  aside?: ReactNode
  today?: string
  className?: string
}) {
  const { view } = node
  return (
    <div
      role="button"
      tabIndex={0}
      onClick={() => onOpen(node)}
      onKeyDown={(event) => {
        if (event.key === 'Enter') {
          onOpen(node)
        }
      }}
      className={cn(
        'group flex cursor-pointer items-start gap-3 rounded-md px-2 py-2 hover:bg-muted/60 focus-visible:bg-muted/60 focus-visible:outline-none',
        className,
      )}
    >
      <div className="pt-0.5">
        <DoneToggle node={node} keywords={keywords} />
      </div>
      <div className="min-w-0 flex-1 space-y-1">
        <div className="flex flex-wrap items-center gap-2">
          <KeywordBadge keyword={view.keyword} done={view.is_done} />
          <PriorityBadge priority={view.priority} />
          <span className={cn('min-w-0 break-words', view.is_done && 'text-muted-foreground line-through')}>
            {view.title || <span className="italic text-muted-foreground">Untitled</span>}
          </span>
          <TagList tags={view.tags} />
          <ClockedChip node={node} />
        </div>
        <PlanningChips node={node} today={today} />
      </div>
      {aside && <div className="shrink-0 text-xs text-muted-foreground">{aside}</div>}
      <ClockButton node={node} className="-my-0.5 shrink-0" />
    </div>
  )
}
