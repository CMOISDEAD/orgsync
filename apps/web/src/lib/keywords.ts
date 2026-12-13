import { useMemo } from 'react'
import type { TodoKeywords } from '@/api/client'
import { useDocuments } from '@/api/hooks'
import { DEFAULT_KEYWORDS } from '@/lib/org'

export function useDocumentIndex() {
  const documents = useDocuments()
  return useMemo(() => {
    const byId = new Map((documents.data ?? []).map((document) => [document.id, document]))
    return {
      documents: documents.data ?? [],
      keywords: (id: string): TodoKeywords => byId.get(id)?.todo ?? DEFAULT_KEYWORDS,
      path: (id: string): string => byId.get(id)?.path ?? '',
    }
  }, [documents.data])
}
