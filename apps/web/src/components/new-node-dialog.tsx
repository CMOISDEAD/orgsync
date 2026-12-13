import { type FormEvent, useState } from 'react'
import type { TodoKeywords } from '@/api/client'
import { useCreateNode } from '@/api/hooks'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'

const NONE = '__none__'

export interface NewNodeTarget {
  parentId: string | null
  parentTitle?: string
}

export function NewNodeDialog({
  target,
  documentId,
  keywords,
  onClose,
}: {
  target: NewNodeTarget | null
  documentId: string
  keywords: TodoKeywords
  onClose: () => void
}) {
  return (
    <Dialog open={target !== null} onOpenChange={(open) => !open && onClose()}>
      <DialogContent className="sm:max-w-md">
        {target && <NewNodeForm target={target} documentId={documentId} keywords={keywords} onClose={onClose} />}
      </DialogContent>
    </Dialog>
  )
}

function NewNodeForm({
  target,
  documentId,
  keywords,
  onClose,
}: {
  target: NewNodeTarget
  documentId: string
  keywords: TodoKeywords
  onClose: () => void
}) {
  const [title, setTitle] = useState('')
  const [keyword, setKeyword] = useState(keywords.todo[0] ?? NONE)
  const create = useCreateNode()

  function submit(event: FormEvent) {
    event.preventDefault()
    create.mutate(
      {
        document_id: documentId,
        parent_id: target.parentId,
        title: title.trim(),
        keyword: keyword === NONE ? null : keyword,
      },
      { onSuccess: onClose },
    )
  }

  return (
    <form onSubmit={submit} className="grid gap-4">
      <DialogHeader>
        <DialogTitle>{target.parentId ? 'New sub-heading' : 'New heading'}</DialogTitle>
        <DialogDescription>
          {target.parentTitle ? `Added as the last child of “${target.parentTitle}”.` : 'Added at the end of the document.'}
        </DialogDescription>
      </DialogHeader>
      <div className="grid grid-cols-[8rem_1fr] gap-3">
        <div className="grid gap-2">
          <Label htmlFor="new-keyword">State</Label>
          <Select value={keyword} onValueChange={setKeyword}>
            <SelectTrigger id="new-keyword" className="w-full">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value={NONE}>None</SelectItem>
              {keywords.todo.map((item) => (
                <SelectItem key={item} value={item}>
                  {item}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </div>
        <div className="grid gap-2">
          <Label htmlFor="new-title">Title</Label>
          <Input id="new-title" value={title} onChange={(event) => setTitle(event.target.value)} autoFocus required />
        </div>
      </div>
      <DialogFooter>
        <Button type="submit" disabled={create.isPending || !title.trim()}>
          Add
        </Button>
      </DialogFooter>
    </form>
  )
}
