import type { NodeDetail } from '@/api/client'

export interface Placement {
  parent_id: string | null
  after_id: string | null
}

export type MoveDirection = 'up' | 'down' | 'indent' | 'outdent'

function siblingsOf(nodes: NodeDetail[], parentId: string | null): NodeDetail[] {
  return nodes.filter((node) => (node.parent_id ?? null) === parentId)
}

export function placementFor(nodes: NodeDetail[], node: NodeDetail, direction: MoveDirection): Placement | null {
  const parentId = node.parent_id ?? null
  const siblings = siblingsOf(nodes, parentId)
  const position = siblings.findIndex((sibling) => sibling.id === node.id)
  switch (direction) {
    case 'up': {
      if (position <= 0) {
        return null
      }
      return { parent_id: parentId, after_id: siblings[position - 2]?.id ?? null }
    }
    case 'down': {
      const next = siblings[position + 1]
      return next ? { parent_id: parentId, after_id: next.id } : null
    }
    case 'indent': {
      const previous = siblings[position - 1]
      if (!previous) {
        return null
      }
      const children = siblingsOf(nodes, previous.id)
      return { parent_id: previous.id, after_id: children.at(-1)?.id ?? null }
    }
    case 'outdent': {
      if (!parentId) {
        return null
      }
      const parent = nodes.find((candidate) => candidate.id === parentId)
      return parent ? { parent_id: parent.parent_id ?? null, after_id: parent.id } : null
    }
  }
}

export function visibleNodes(nodes: NodeDetail[], collapsed: Set<string>): NodeDetail[] {
  const hidden = new Set<string>()
  return nodes.filter((node) => {
    const parentId = node.parent_id ?? null
    if (parentId && (hidden.has(parentId) || collapsed.has(parentId))) {
      hidden.add(node.id)
      return false
    }
    return true
  })
}

export function parentIds(nodes: NodeDetail[]): Set<string> {
  return new Set(nodes.flatMap((node) => (node.parent_id ? [node.parent_id] : [])))
}
