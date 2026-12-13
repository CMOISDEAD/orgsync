import { type FormEvent, useState } from 'react'
import { verifyToken } from '@/api/client'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { setToken } from '@/lib/session'

export function LoginPage() {
  const [token, setValue] = useState('')
  const [error, setError] = useState<string | null>(null)
  const [pending, setPending] = useState(false)

  async function submit(event: FormEvent) {
    event.preventDefault()
    setPending(true)
    setError(null)
    try {
      if (await verifyToken(token.trim())) {
        setToken(token.trim())
      } else {
        setError('The server rejected this token.')
      }
    } catch {
      setError('Could not reach the server.')
    } finally {
      setPending(false)
    }
  }

  return (
    <div className="flex min-h-svh items-center justify-center bg-muted/40 p-4">
      <Card className="w-full max-w-sm">
        <CardHeader>
          <CardTitle className="text-xl">orgsync</CardTitle>
          <CardDescription>
            Paste a device token. Create one with{' '}
            <code className="rounded bg-muted px-1 py-0.5 text-xs">orgsync-server device add web</code>.
          </CardDescription>
        </CardHeader>
        <CardContent>
          <form onSubmit={submit} className="grid gap-4">
            <div className="grid gap-2">
              <Label htmlFor="token">Device token</Label>
              <Input
                id="token"
                type="password"
                autoComplete="current-password"
                placeholder="osk_…"
                value={token}
                onChange={(event) => setValue(event.target.value)}
                required
              />
            </div>
            {error && <p className="text-sm text-destructive">{error}</p>}
            <Button type="submit" disabled={pending || !token.trim()}>
              {pending ? 'Checking…' : 'Sign in'}
            </Button>
          </form>
        </CardContent>
      </Card>
    </div>
  )
}
