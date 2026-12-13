import { CheckIcon } from 'lucide-react'
import type { NodeDetail, TodoKeywords } from '@/api/client'
import { useNodeActions } from '@/api/hooks'
import { cn } from '@/lib/utils'
import { toggleDone } from '@/lib/org'

export function DoneToggle({ node, keywords }: { node: NodeDetail; keywords: TodoKeywords }) {
  const actions = useNodeActions()
  if (!node.view.keyword) {
    return <span className="size-5 shrink-0" />
  }
  const done = node.view.is_done
  return (
    <button
      type="button"
      aria-label={done ? 'Reopen' : 'Mark done'}
      disabled={actions.isPending}
      onClick={(event) => {
        event.stopPropagation()
        actions.mutate({
          id: node.id,
          actions: [{ action: 'set_todo', keyword: toggleDone(done, keywords) }],
        })
      }}
      className={cn(
        'flex size-5 shrink-0 items-center justify-center rounded-full border transition-colors',
        'hover:border-foreground focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none',
        done ? 'border-foreground bg-foreground text-background' : 'border-muted-foreground/60',
        actions.isPending && 'opacity-50',
      )}
    >
      {done && <CheckIcon className="size-3" strokeWidth={3} />}
    </button>
  )
}
