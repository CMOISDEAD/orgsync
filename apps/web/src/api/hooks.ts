import { keepPreviousData, useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { toast } from 'sonner'
import { api, type NodeAction, unwrap } from './client'

export interface NodeQuery {
  document_id?: string
  keyword?: string
  tag?: string
  done?: boolean
  q?: string
}

export function useDocuments() {
  return useQuery({
    queryKey: ['documents'],
    queryFn: async () => unwrap(await api.GET('/v1/documents')),
  })
}

export function useDocument(id: string) {
  return useQuery({
    queryKey: ['document', id],
    queryFn: async () => unwrap(await api.GET('/v1/documents/{id}', { params: { path: { id } } })),
  })
}

export function useAgenda(from: string, to: string, today: string) {
  return useQuery({
    queryKey: ['agenda', from, to, today],
    queryFn: async () =>
      unwrap(await api.GET('/v1/agenda', { params: { query: { from, to, today } } })),
    placeholderData: keepPreviousData,
  })
}

export function useStats(today: string, days: number) {
  return useQuery({
    queryKey: ['stats', today, days],
    queryFn: async () => unwrap(await api.GET('/v1/stats', { params: { query: { today, days } } })),
    placeholderData: keepPreviousData,
  })
}

export function useReview(from: string, to: string, today: string) {
  return useQuery({
    queryKey: ['review', from, to, today],
    queryFn: async () => unwrap(await api.GET('/v1/review', { params: { query: { from, to, today } } })),
    placeholderData: keepPreviousData,
  })
}

export function useActiveClock() {
  return useQuery({
    queryKey: ['clock'],
    queryFn: async () => unwrap(await api.GET('/v1/clock')) ?? null,
    refetchInterval: 30_000,
  })
}

export function useNodes(query: NodeQuery) {
  return useQuery({
    queryKey: ['nodes', query],
    queryFn: async () => unwrap(await api.GET('/v1/nodes', { params: { query } })),
    placeholderData: keepPreviousData,
  })
}

function useInvalidatingMutation<Variables, Result>(
  mutationFn: (variables: Variables) => Promise<Result>,
) {
  const client = useQueryClient()
  return useMutation({
    mutationFn,
    onSettled: () => client.invalidateQueries(),
    onError: (error: Error) => toast.error(error.message),
  })
}

export function useNodeActions() {
  return useInvalidatingMutation(async ({ id, actions }: { id: string; actions: NodeAction[] }) => {
    let last = null
    for (const action of actions) {
      last = unwrap(
        await api.POST('/v1/nodes/{id}/actions', { params: { path: { id } }, body: action }),
      )
    }
    return last
  })
}

export function useCreateNode() {
  return useInvalidatingMutation(
    async (body: { document_id: string; parent_id?: string | null; title: string; keyword?: string | null }) =>
      unwrap(await api.POST('/v1/nodes', { body })),
  )
}

export function useMoveNode() {
  return useInvalidatingMutation(
    async ({ id, parent_id, after_id }: { id: string; parent_id: string | null; after_id: string | null }) =>
      unwrap(
        await api.POST('/v1/nodes/{id}/move', {
          params: { path: { id } },
          body: { parent_id, after_id },
        }),
      ),
  )
}

export function useDeleteNode() {
  return useInvalidatingMutation(async (id: string) => {
    const result = await api.DELETE('/v1/nodes/{id}', { params: { path: { id } } })
    if (!result.response.ok) {
      throw new Error(result.response.statusText || 'delete failed')
    }
  })
}

export function useCreateDocument() {
  return useInvalidatingMutation(async (body: { path: string; preamble?: string | null }) =>
    unwrap(await api.POST('/v1/documents', { body })),
  )
}
