import createClient, { type Middleware } from 'openapi-fetch'
import { getToken, setToken } from '@/lib/session'
import type { components, paths } from './schema'

export type Schemas = components['schemas']
export type NodeDetail = Schemas['NodeDetail']
export type NodeAction = Schemas['NodeAction']
export type Timestamp = Schemas['Timestamp']
export type AgendaItem = Schemas['AgendaItem']
export type DocumentSummary = Schemas['DocumentSummary']
export type DocumentDetail = Schemas['DocumentDetail']
export type Stats = Schemas['Stats']
export type Review = Schemas['Review']
export type TodoKeywords = Schemas['TodoKeywords']

export class ApiError extends Error {
  readonly status: number

  constructor(status: number, message: string) {
    super(message)
    this.status = status
  }
}

const auth: Middleware = {
  onRequest({ request }) {
    const token = getToken()
    if (token) {
      request.headers.set('Authorization', `Bearer ${token}`)
    }
    return request
  },
  onResponse({ response }) {
    if (response.status === 401) {
      setToken(null)
    }
    return response
  },
}

export const api = createClient<paths>({ baseUrl: window.location.origin })
api.use(auth)

export function unwrap<T>(result: { data?: T; error?: unknown; response: Response }): T {
  if (result.error !== undefined || result.data === undefined) {
    const message =
      typeof result.error === 'object' && result.error !== null && 'error' in result.error
        ? String((result.error as { error: unknown }).error)
        : result.response.statusText
    throw new ApiError(result.response.status, message || 'request failed')
  }
  return result.data
}

export async function verifyToken(token: string): Promise<boolean> {
  const response = await fetch('/v1/documents', {
    headers: { Authorization: `Bearer ${token}` },
  })
  return response.ok
}

export async function fetchOrgText(documentId: string): Promise<string> {
  const response = await fetch(`/v1/documents/${encodeURIComponent(documentId)}/org`, {
    headers: { Authorization: `Bearer ${getToken() ?? ''}` },
  })
  if (!response.ok) {
    throw new ApiError(response.status, response.statusText)
  }
  return response.text()
}
