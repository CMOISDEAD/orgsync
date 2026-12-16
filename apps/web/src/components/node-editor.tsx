import { type FormEvent, useState } from 'react'
import type { NodeAction, NodeDetail, Timestamp, TodoKeywords } from '@/api/client'
import { useDeleteNode, useNodeActions } from '@/api/hooks'
import { ClockSection } from '@/components/clock'
import { DateField } from '@/components/date-field'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Select, SelectContent, SelectGroup, SelectItem, SelectLabel, SelectSeparator, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Sheet, SheetContent, SheetDescription, SheetFooter, SheetHeader, SheetTitle } from '@/components/ui/sheet'
import { Textarea } from '@/components/ui/textarea'
import { formatRepeater, formatTimestamp, parseRepeater } from '@/lib/org'

const NONE = '__none__'
const PRIORITIES = ['A', 'B', 'C']
const REPEATS = [
  { value: '+1d', label: 'Every day' },
  { value: '+1w', label: 'Every week' },
  { value: '+2w', label: 'Every 2 weeks' },
  { value: '+1m', label: 'Every month' },
  { value: '+1y', label: 'Every year' },
]

export function NodeEditor({
  node,
  keywords,
  path,
  onClose,
}: {
  node: NodeDetail | null
  keywords: TodoKeywords
  path?: string
  onClose: () => void
}) {
  return (
    <Sheet open={node !== null} onOpenChange={(open) => !open && onClose()}>
      <SheetContent className="w-full gap-0 sm:max-w-lg">
        {node && <EditorForm key={`${node.id}:${node.version}`} node={node} keywords={keywords} path={path} onClose={onClose} />}
      </SheetContent>
    </Sheet>
  )
}

function EditorForm({
  node,
  keywords,
  path,
  onClose,
}: {
  node: NodeDetail
  keywords: TodoKeywords
  path?: string
  onClose: () => void
}) {
  const { view } = node
  const [keyword, setKeyword] = useState(view.keyword ?? NONE)
  const [priority, setPriority] = useState(view.priority ?? NONE)
  const [title, setTitle] = useState(view.title)
  const [tags, setTags] = useState(view.tags.join(' '))
  const [scheduled, setScheduled] = useState<Timestamp | null>(view.planning.scheduled ?? null)
  const [deadline, setDeadline] = useState<Timestamp | null>(view.planning.deadline ?? null)
  const [body, setBody] = useState(view.body)
  const currentRepeat = view.planning.scheduled?.repeater ?? view.planning.deadline?.repeater
  const [repeat, setRepeat] = useState(currentRepeat ? formatRepeater(currentRepeat) : NONE)
  const repeatOptions =
    repeat !== NONE && !REPEATS.some((option) => option.value === repeat) ? [...REPEATS, { value: repeat, label: repeat }] : REPEATS
  const save = useNodeActions()
  const remove = useDeleteNode()

  const knownKeywords = [...keywords.todo, ...keywords.done]
  const keywordOptions = view.keyword && !knownKeywords.includes(view.keyword) ? [...knownKeywords, view.keyword] : knownKeywords

  function collect(): NodeAction[] {
    const actions: NodeAction[] = []
    const nextKeyword = keyword === NONE ? null : keyword
    if (nextKeyword !== (view.keyword ?? null)) {
      actions.push({ action: 'set_todo', keyword: nextKeyword })
    }
    const nextPriority = priority === NONE ? null : priority
    if (nextPriority !== (view.priority ?? null)) {
      actions.push({ action: 'set_priority', priority: nextPriority })
    }
    if (title.trim() !== view.title) {
      actions.push({ action: 'set_title', title: title.trim() })
    }
    const nextTags = tags.split(/[\s:]+/).filter(Boolean)
    if (nextTags.join(' ') !== view.tags.join(' ')) {
      actions.push({ action: 'set_tags', tags: nextTags })
    }
    const repeater = repeat === NONE ? null : parseRepeater(repeat)
    const repeating = (value: Timestamp | null) => (value ? { ...value, repeater } : null)
    for (const [kind, value, previous] of [
      ['scheduled', repeating(scheduled), view.planning.scheduled ?? null],
      ['deadline', repeating(deadline), view.planning.deadline ?? null],
    ] as const) {
      if (JSON.stringify(value) !== JSON.stringify(previous)) {
        actions.push({ action: 'set_planning', kind, timestamp: value ? formatTimestamp(value) : null })
      }
    }
    const nextBody = body.trim() ? `${body.replace(/\s+$/, '')}\n` : ''
    if (nextBody !== view.body) {
      actions.push({ action: 'set_body', body: nextBody })
    }
    return actions
  }

  function submit(event: FormEvent) {
    event.preventDefault()
    const actions = collect()
    if (actions.length === 0) {
      onClose()
      return
    }
    save.mutate({ id: node.id, actions }, { onSuccess: onClose })
  }

  return (
    <form onSubmit={submit} className="flex min-h-0 flex-1 flex-col">
      <SheetHeader className="border-b">
        <SheetTitle>Edit heading</SheetTitle>
        <SheetDescription className="truncate font-mono text-xs">{path ?? node.document_id}</SheetDescription>
      </SheetHeader>
      <div className="grid flex-1 content-start gap-4 overflow-y-auto p-4">
        <div className="grid grid-cols-2 gap-3">
          <div className="grid gap-2">
            <Label htmlFor="keyword">State</Label>
            <Select value={keyword} onValueChange={setKeyword}>
              <SelectTrigger id="keyword" className="w-full">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value={NONE}>None</SelectItem>
                <SelectSeparator />
                <SelectGroup>
                  <SelectLabel>Open</SelectLabel>
                  {keywordOptions.filter((item) => !keywords.done.includes(item)).map((item) => (
                    <SelectItem key={item} value={item}>
                      {item}
                    </SelectItem>
                  ))}
                </SelectGroup>
                <SelectGroup>
                  <SelectLabel>Done</SelectLabel>
                  {keywords.done.map((item) => (
                    <SelectItem key={item} value={item}>
                      {item}
                    </SelectItem>
                  ))}
                </SelectGroup>
              </SelectContent>
            </Select>
          </div>
          <div className="grid gap-2">
            <Label htmlFor="priority">Priority</Label>
            <Select value={priority} onValueChange={setPriority}>
              <SelectTrigger id="priority" className="w-full">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value={NONE}>None</SelectItem>
                {[...new Set([...PRIORITIES, ...(view.priority ? [view.priority] : [])])].map((item) => (
                  <SelectItem key={item} value={item}>
                    {item}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </div>
        </div>
        <div className="grid gap-2">
          <Label htmlFor="title">Title</Label>
          <Input id="title" value={title} onChange={(event) => setTitle(event.target.value)} required />
        </div>
        <div className="grid gap-2">
          <Label htmlFor="tags">Tags</Label>
          <Input id="tags" value={tags} placeholder="work bug" onChange={(event) => setTags(event.target.value)} />
        </div>
        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
          <div className="grid gap-2">
            <Label htmlFor="scheduled">Scheduled</Label>
            <DateField id="scheduled" value={scheduled} onChange={setScheduled} />
          </div>
          <div className="grid gap-2">
            <Label htmlFor="deadline">Deadline</Label>
            <DateField id="deadline" value={deadline} onChange={setDeadline} />
          </div>
        </div>
        <div className="grid gap-2">
          <Label htmlFor="repeat">Repeat</Label>
          <Select value={repeat} onValueChange={setRepeat} disabled={!scheduled && !deadline}>
            <SelectTrigger id="repeat" className="w-full">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value={NONE}>Does not repeat</SelectItem>
              {repeatOptions.map((option) => (
                <SelectItem key={option.value} value={option.value}>
                  {option.label}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </div>
        <ClockSection node={node} />
        <div className="grid gap-2">
          <Label htmlFor="body">Notes</Label>
          <Textarea
            id="body"
            value={body}
            onChange={(event) => setBody(event.target.value)}
            className="min-h-48 font-mono text-sm"
            spellCheck={false}
          />
        </div>
      </div>
      <SheetFooter className="flex-row justify-between border-t">
        <Button
          type="button"
          variant="ghost"
          className="text-destructive"
          disabled={remove.isPending}
          onClick={() => {
            if (window.confirm(`Delete "${view.title}" and its subtree?`)) {
              remove.mutate(node.id, { onSuccess: onClose })
            }
          }}
        >
          Delete
        </Button>
        <div className="flex gap-2">
          <Button type="button" variant="outline" onClick={onClose}>
            Cancel
          </Button>
          <Button type="submit" disabled={save.isPending}>
            {save.isPending ? 'Saving…' : 'Save'}
          </Button>
        </div>
      </SheetFooter>
    </form>
  )
}
