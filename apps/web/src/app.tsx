import { lazy, Suspense, useSyncExternalStore } from 'react'
import { Navigate, Route, Routes } from 'react-router'
import { Layout } from '@/components/layout'
import { Skeleton } from '@/components/ui/skeleton'
import { getToken, subscribeToken } from '@/lib/session'
import { LoginPage } from '@/pages/login'

const DashboardPage = lazy(() => import('@/pages/dashboard').then((module) => ({ default: module.DashboardPage })))
const AgendaPage = lazy(() => import('@/pages/agenda').then((module) => ({ default: module.AgendaPage })))
const TasksPage = lazy(() => import('@/pages/tasks').then((module) => ({ default: module.TasksPage })))
const ReviewPage = lazy(() => import('@/pages/review').then((module) => ({ default: module.ReviewPage })))
const DocumentPage = lazy(() => import('@/pages/document').then((module) => ({ default: module.DocumentPage })))

export function App() {
  const token = useSyncExternalStore(subscribeToken, getToken)
  if (!token) {
    return <LoginPage />
  }
  return (
    <Suspense fallback={<Skeleton className="m-6 h-40" />}>
      <Routes>
        <Route element={<Layout />}>
          <Route index element={<DashboardPage />} />
          <Route path="agenda" element={<AgendaPage />} />
          <Route path="tasks" element={<TasksPage />} />
          <Route path="review" element={<ReviewPage />} />
          <Route path="documents/:id" element={<DocumentPage />} />
          <Route path="*" element={<Navigate to="/" replace />} />
        </Route>
      </Routes>
    </Suspense>
  )
}
