import { SearchIcon } from 'lucide-react'
import { useDeferredValue, useState } from 'react'
import { useSearchParams } from 'react-router'
import type { NodeDetail } from '@/api/client'
import { type NodeQuery, useNodes } from '@/api/hooks'
import { NodeEditor } from '@/components/node-editor'
import { PageHeader } from '@/components/page-header'
import { TaskRow } from '@/components/task-row'
import { Card, CardContent } from '@/components/ui/card'
import { Input } from '@/components/ui/input'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Skeleton } from '@/components/ui/skeleton'
import { useDocumentIndex } from '@/lib/keywords'
import { cn } from '@/lib/utils'
import { todayIso } from '@/lib/org'

const ALL = '__all__'

function sortKey(node: NodeDetail): string {
  const { deadline, scheduled } = node.view.planning
  const dates = [deadline?.date, scheduled?.date].filter(Boolean).sort()
  return `${node.view.is_done ? 1 : 0}${dates[0] ?? '9999'}${node.view.priority ?? 'Z'}`
}

export function TasksPage() {
  const [params, setParams] = useSearchParams()
  const [text, setText] = useState(params.get('q') ?? '')
  const q = useDeferredValue(text.trim())
  const state = params.get('state') ?? 'open'
  const tag = params.get('tag') ?? ''
  const documentId = params.get('document') ?? ''
  const index = useDocumentIndex()
  const [editing, setEditing] = useState<NodeDetail | null>(null)
  const today = todayIso()

  const query: NodeQuery = {
    ...(q && { q }),
    ...(tag && { tag }),
    ...(documentId && { document_id: documentId }),
    ...(state !== 'all' && { done: state === 'done' }),
  }
  const nodes = useNodes(query)
  const rows = (nodes.data ?? []).filter((node) => node.view.keyword).sort((a, b) => sortKey(a).localeCompare(sortKey(b)))

  function update(key: string, value: string) {
    setParams(
      (current) => {
        const next = new URLSearchParams(current)
        if (value) {
          next.set(key, value)
        } else {
          next.delete(key)
        }
        return next
      },
      { replace: true },
    )
  }

  return (
    <>
      <PageHeader title="Tasks" description="Every TODO heading across your documents" />
      <div className="mb-4 flex flex-wrap items-center gap-2">
        <div className="relative w-full sm:w-64">
          <SearchIcon className="pointer-events-none absolute top-1/2 left-2.5 size-4 -translate-y-1/2 text-muted-foreground" />
          <Input
            value={text}
            onChange={(event) => {
              setText(event.target.value)
              update('q', event.target.value.trim())
            }}
            placeholder="Search titles and notes"
            className="pl-8"
          />
        </div>
        <Select value={state} onValueChange={(value) => update('state', value === 'open' ? '' : value)}>
          <SelectTrigger className="w-28" aria-label="State">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="open">Open</SelectItem>
            <SelectItem value="done">Done</SelectItem>
            <SelectItem value="all">All</SelectItem>
          </SelectContent>
        </Select>
        <Select value={documentId || ALL} onValueChange={(value) => update('document', value === ALL ? '' : value)}>
          <SelectTrigger className="w-52" aria-label="Document">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value={ALL}>All documents</SelectItem>
            {index.documents.map((document) => (
              <SelectItem key={document.id} value={document.id}>
                {document.path}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
        <Input
          value={tag}
          onChange={(event) => update('tag', event.target.value.replace(/[\s:]/g, ''))}
          placeholder="Tag"
          className="w-32 font-mono"
          aria-label="Tag"
        />
      </div>
      <Card className="py-2">
        <CardContent className={cn('px-2 transition-opacity', nodes.isPlaceholderData && 'opacity-60')}>
          {nodes.isPending ? (
            <div className="grid gap-2 p-2">
              {Array.from({ length: 6 }, (_, position) => (
                <Skeleton key={position} className="h-10" />
              ))}
            </div>
          ) : rows.length === 0 ? (
            <p className="py-10 text-center text-sm text-muted-foreground">No matching tasks.</p>
          ) : (
            <>
              <p className="px-2 pt-1 pb-2 text-xs text-muted-foreground">{rows.length} tasks</p>
              {rows.map((node) => (
                <TaskRow
                  key={node.id}
                  node={node}
                  keywords={index.keywords(node.document_id)}
                  today={today}
                  onOpen={setEditing}
                  aside={<span className="hidden max-w-48 truncate font-mono sm:block">{index.path(node.document_id)}</span>}
                />
              ))}
            </>
          )}
        </CardContent>
      </Card>
      <NodeEditor
        node={editing}
        keywords={editing ? index.keywords(editing.document_id) : { todo: [], done: [] }}
        path={editing ? index.path(editing.document_id) : undefined}
        onClose={() => setEditing(null)}
      />
    </>
  )
}
