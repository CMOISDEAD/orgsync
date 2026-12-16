import { CalendarDaysIcon, ChartNoAxesColumnIcon, FileTextIcon, LayoutDashboardIcon, ListChecksIcon, LogOutIcon, PlusIcon } from 'lucide-react'
import { type FormEvent, useState } from 'react'
import { NavLink, useLocation, useNavigate } from 'react-router'
import { useCreateDocument, useDocuments } from '@/api/hooks'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import {
  Sidebar,
  SidebarContent,
  SidebarFooter,
  SidebarGroup,
  SidebarGroupAction,
  SidebarGroupContent,
  SidebarGroupLabel,
  SidebarHeader,
  SidebarMenu,
  SidebarMenuBadge,
  SidebarMenuButton,
  SidebarMenuItem,
  SidebarMenuSkeleton,
} from '@/components/ui/sidebar'
import { setToken } from '@/lib/session'

const NAV = [
  { to: '/', label: 'Dashboard', icon: LayoutDashboardIcon },
  { to: '/agenda', label: 'Agenda', icon: CalendarDaysIcon },
  { to: '/tasks', label: 'Tasks', icon: ListChecksIcon },
  { to: '/review', label: 'Weekly review', icon: ChartNoAxesColumnIcon },
]

export function AppSidebar() {
  const { pathname } = useLocation()
  const documents = useDocuments()
  const [creating, setCreating] = useState(false)

  return (
    <Sidebar>
      <SidebarHeader>
        <div className="flex items-center gap-2 px-2 py-1.5">
          <div className="flex size-7 items-center justify-center rounded-md bg-primary font-mono text-sm font-bold text-primary-foreground">
            *
          </div>
          <span className="font-semibold">orgsync</span>
        </div>
      </SidebarHeader>
      <SidebarContent>
        <SidebarGroup>
          <SidebarGroupContent>
            <SidebarMenu>
              {NAV.map((item) => (
                <SidebarMenuItem key={item.to}>
                  <SidebarMenuButton asChild isActive={pathname === item.to}>
                    <NavLink to={item.to}>
                      <item.icon />
                      <span>{item.label}</span>
                    </NavLink>
                  </SidebarMenuButton>
                </SidebarMenuItem>
              ))}
            </SidebarMenu>
          </SidebarGroupContent>
        </SidebarGroup>
        <SidebarGroup>
          <SidebarGroupLabel>Documents</SidebarGroupLabel>
          <SidebarGroupAction title="New document" onClick={() => setCreating(true)}>
            <PlusIcon />
            <span className="sr-only">New document</span>
          </SidebarGroupAction>
          <SidebarGroupContent>
            <SidebarMenu>
              {documents.isPending &&
                Array.from({ length: 4 }, (_, index) => (
                  <SidebarMenuItem key={index}>
                    <SidebarMenuSkeleton />
                  </SidebarMenuItem>
                ))}
              {documents.data?.map((document) => (
                <SidebarMenuItem key={document.id}>
                  <SidebarMenuButton asChild isActive={pathname === `/documents/${document.id}`} tooltip={document.path}>
                    <NavLink to={`/documents/${document.id}`}>
                      <FileTextIcon />
                      <span className="truncate">{document.title ?? document.path}</span>
                    </NavLink>
                  </SidebarMenuButton>
                  {document.open > 0 && <SidebarMenuBadge>{document.open}</SidebarMenuBadge>}
                </SidebarMenuItem>
              ))}
              {documents.data?.length === 0 && (
                <p className="px-2 py-1 text-xs text-muted-foreground">No documents yet.</p>
              )}
            </SidebarMenu>
          </SidebarGroupContent>
        </SidebarGroup>
      </SidebarContent>
      <SidebarFooter>
        <SidebarMenu>
          <SidebarMenuItem>
            <SidebarMenuButton onClick={() => setToken(null)}>
              <LogOutIcon />
              <span>Sign out</span>
            </SidebarMenuButton>
          </SidebarMenuItem>
        </SidebarMenu>
      </SidebarFooter>
      <NewDocumentDialog open={creating} onOpenChange={setCreating} />
    </Sidebar>
  )
}

function NewDocumentDialog({ open, onOpenChange }: { open: boolean; onOpenChange: (open: boolean) => void }) {
  const [path, setPath] = useState('')
  const [title, setTitle] = useState('')
  const create = useCreateDocument()
  const navigate = useNavigate()

  function submit(event: FormEvent) {
    event.preventDefault()
    const normalized = path.trim().replace(/^\/+/, '')
    const finalPath = normalized.endsWith('.org') ? normalized : `${normalized}.org`
    const preamble = title.trim() ? `#+TITLE: ${title.trim()}\n` : null
    create.mutate(
      { path: finalPath, preamble },
      {
        onSuccess: (document) => {
          onOpenChange(false)
          setPath('')
          setTitle('')
          navigate(`/documents/${document.id}`)
        },
      },
    )
  }

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="sm:max-w-md">
        <form onSubmit={submit} className="grid gap-4">
          <DialogHeader>
            <DialogTitle>New document</DialogTitle>
            <DialogDescription>The path is relative to the sync root, e.g. work/sprint-42.org.</DialogDescription>
          </DialogHeader>
          <div className="grid gap-2">
            <Label htmlFor="doc-path">Path</Label>
            <Input id="doc-path" value={path} onChange={(event) => setPath(event.target.value)} placeholder="notes/commands.org" required />
          </div>
          <div className="grid gap-2">
            <Label htmlFor="doc-title">Title</Label>
            <Input id="doc-title" value={title} onChange={(event) => setTitle(event.target.value)} placeholder="Optional" />
          </div>
          <DialogFooter>
            <Button type="submit" disabled={create.isPending || !path.trim()}>
              Create
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
