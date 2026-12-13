import { useQuery } from '@tanstack/react-query'
import {
  ArrowDownIcon,
  ArrowUpIcon,
  ChevronRightIcon,
  CodeIcon,
  EllipsisIcon,
  IndentDecreaseIcon,
  IndentIncreaseIcon,
  PencilIcon,
  PlusIcon,
  Trash2Icon,
  TriangleAlertIcon,
} from 'lucide-react'
import { useState } from 'react'
import { useParams } from 'react-router'
import { fetchOrgText, type NodeDetail, type TodoKeywords } from '@/api/client'
import { useDeleteNode, useDocument, useMoveNode } from '@/api/hooks'
import { DoneToggle } from '@/components/done-toggle'
import { NewNodeDialog, type NewNodeTarget } from '@/components/new-node-dialog'
import { KeywordBadge, PlanningChips, PriorityBadge, TagList } from '@/components/node-meta'
import { NodeEditor } from '@/components/node-editor'
import { PageHeader } from '@/components/page-header'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { Card, CardContent } from '@/components/ui/card'
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { Skeleton } from '@/components/ui/skeleton'
import { cn } from '@/lib/utils'
import { type MoveDirection, parentIds, placementFor, visibleNodes } from '@/lib/tree'
import { todayIso } from '@/lib/org'

function titleOf(preamble: string): string | null {
  const match = preamble.match(/^#\+title:\s*(.+)$/im)
  return match ? match[1].trim() : null
}

export function DocumentPage() {
  const { id = '' } = useParams()
  const document = useDocument(id)
  const [collapsed, setCollapsed] = useState<Set<string>>(new Set())
  const [editing, setEditing] = useState<NodeDetail | null>(null)
  const [adding, setAdding] = useState<NewNodeTarget | null>(null)
  const [showSource, setShowSource] = useState(false)

  if (document.isError) {
    return (
      <Alert variant="destructive">
        <TriangleAlertIcon />
        <AlertTitle>Could not load document</AlertTitle>
        <AlertDescription>{document.error.message}</AlertDescription>
      </Alert>
    )
  }
  if (document.isPending) {
    return (
      <div className="grid gap-2">
        <Skeleton className="mb-4 h-10 w-64" />
        {Array.from({ length: 8 }, (_, position) => (
          <Skeleton key={position} className="h-9" />
        ))}
      </div>
    )
  }

  const detail = document.data
  const nodes = detail.nodes
  const withChildren = parentIds(nodes)
  const rows = visibleNodes(nodes, collapsed)
  const today = todayIso()

  function toggle(nodeId: string) {
    setCollapsed((current) => {
      const next = new Set(current)
      if (next.has(nodeId)) {
        next.delete(nodeId)
      } else {
        next.add(nodeId)
      }
      return next
    })
  }

  return (
    <>
      <PageHeader
        title={titleOf(detail.preamble) ?? detail.path}
        description={<span className="font-mono text-xs">{detail.path}</span>}
        actions={
          <>
            <Button variant="outline" onClick={() => setShowSource(true)}>
              <CodeIcon /> Org source
            </Button>
            <Button onClick={() => setAdding({ parentId: null })}>
              <PlusIcon /> Heading
            </Button>
          </>
        }
      />
      <Card className="py-2">
        <CardContent className="px-2">
          {rows.length === 0 ? (
            <p className="py-10 text-center text-sm text-muted-foreground">This document has no headings yet.</p>
          ) : (
            <ul>
              {rows.map((node) => (
                <OutlineRow
                  key={node.id}
                  node={node}
                  nodes={nodes}
                  keywords={detail.todo}
                  today={today}
                  hasChildren={withChildren.has(node.id)}
                  collapsed={collapsed.has(node.id)}
                  onToggle={() => toggle(node.id)}
                  onEdit={() => setEditing(node)}
                  onAddChild={() => setAdding({ parentId: node.id, parentTitle: node.view.title })}
                />
              ))}
            </ul>
          )}
        </CardContent>
      </Card>
      <NodeEditor node={editing} keywords={detail.todo} path={detail.path} onClose={() => setEditing(null)} />
      <NewNodeDialog target={adding} documentId={detail.id} keywords={detail.todo} onClose={() => setAdding(null)} />
      <SourceDialog documentId={detail.id} path={detail.path} version={detail.version} open={showSource} onOpenChange={setShowSource} />
    </>
  )
}

function OutlineRow({
  node,
  nodes,
  keywords,
  today,
  hasChildren,
  collapsed,
  onToggle,
  onEdit,
  onAddChild,
}: {
  node: NodeDetail
  nodes: NodeDetail[]
  keywords: TodoKeywords
  today: string
  hasChildren: boolean
  collapsed: boolean
  onToggle: () => void
  onEdit: () => void
  onAddChild: () => void
}) {
  const move = useMoveNode()
  const remove = useDeleteNode()
  const { view } = node
  const body = view.body.trimEnd()

  function moveTo(direction: MoveDirection) {
    const placement = placementFor(nodes, node, direction)
    if (placement) {
      move.mutate({ id: node.id, ...placement })
    }
  }

  const can = (direction: MoveDirection) => placementFor(nodes, node, direction) !== null

  return (
    <li
      className="group flex items-start gap-1.5 rounded-md py-1.5 pr-1 hover:bg-muted/50"
      style={{ paddingLeft: `${(Number(node.level) - 1) * 1.5 + 0.25}rem` }}
    >
      <button
        type="button"
        aria-label={collapsed ? 'Expand' : 'Collapse'}
        onClick={onToggle}
        className={cn('mt-0.5 flex size-5 shrink-0 items-center justify-center rounded text-muted-foreground hover:bg-muted', !hasChildren && 'invisible')}
      >
        <ChevronRightIcon className={cn('size-4 transition-transform', !collapsed && 'rotate-90')} />
      </button>
      <div className="pt-0.5">
        <DoneToggle node={node} keywords={keywords} />
      </div>
      <div className="min-w-0 flex-1 cursor-pointer space-y-1" onClick={onEdit}>
        <div className="flex flex-wrap items-center gap-2">
          <KeywordBadge keyword={view.keyword} done={view.is_done} />
          <PriorityBadge priority={view.priority} />
          <span
            className={cn(
              'break-words',
              node.level === 1 && !view.keyword && 'font-semibold',
              view.is_done && 'text-muted-foreground line-through',
            )}
          >
            {view.title || <span className="italic text-muted-foreground">Untitled</span>}
          </span>
          <TagList tags={view.tags} />
        </div>
        <PlanningChips node={node} today={today} />
        {body && (
          <pre className="line-clamp-6 overflow-hidden font-mono text-xs leading-relaxed whitespace-pre-wrap text-muted-foreground">
            {body}
          </pre>
        )}
      </div>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button variant="ghost" size="icon-sm" aria-label="Heading actions" className="opacity-60 group-hover:opacity-100">
            <EllipsisIcon />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end">
          <DropdownMenuItem onSelect={onEdit}>
            <PencilIcon /> Edit
          </DropdownMenuItem>
          <DropdownMenuItem onSelect={onAddChild}>
            <PlusIcon /> Add sub-heading
          </DropdownMenuItem>
          <DropdownMenuSeparator />
          <DropdownMenuItem disabled={!can('up')} onSelect={() => moveTo('up')}>
            <ArrowUpIcon /> Move up
          </DropdownMenuItem>
          <DropdownMenuItem disabled={!can('down')} onSelect={() => moveTo('down')}>
            <ArrowDownIcon /> Move down
          </DropdownMenuItem>
          <DropdownMenuItem disabled={!can('indent')} onSelect={() => moveTo('indent')}>
            <IndentIncreaseIcon /> Demote
          </DropdownMenuItem>
          <DropdownMenuItem disabled={!can('outdent')} onSelect={() => moveTo('outdent')}>
            <IndentDecreaseIcon /> Promote
          </DropdownMenuItem>
          <DropdownMenuSeparator />
          <DropdownMenuItem
            variant="destructive"
            onSelect={() => {
              if (window.confirm(`Delete "${view.title}" and its subtree?`)) {
                remove.mutate(node.id)
              }
            }}
          >
            <Trash2Icon /> Delete
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
    </li>
  )
}

function SourceDialog({
  documentId,
  path,
  version,
  open,
  onOpenChange,
}: {
  documentId: string
  path: string
  version: number
  open: boolean
  onOpenChange: (open: boolean) => void
}) {
  const source = useQuery({
    queryKey: ['org', documentId, version],
    queryFn: () => fetchOrgText(documentId),
    enabled: open,
  })
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="sm:max-w-3xl">
        <DialogHeader>
          <DialogTitle>Org source</DialogTitle>
          <DialogDescription className="font-mono text-xs">{path}</DialogDescription>
        </DialogHeader>
        <pre className="max-h-[70vh] overflow-auto rounded-md bg-muted p-4 font-mono text-xs leading-relaxed">
          {source.data ?? (source.isError ? source.error.message : 'Loading…')}
        </pre>
      </DialogContent>
    </Dialog>
  )
}
