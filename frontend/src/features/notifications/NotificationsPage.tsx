import { useNavigate } from 'react-router-dom'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { api } from '../../lib/api'
import { useAuth } from '../../app/auth'
import type { AppNotification } from '../../lib/types'
import { Button, Card, EmptyState, ErrorBox, PageHeader, Skeleton } from '../../components/ui'

export default function NotificationsPage() {
  const { me } = useAuth()
  const qc = useQueryClient()
  const nav = useNavigate()
  const tenant = me?.active_tenant_id ?? null
  const q = useQuery({
    queryKey: ['notifications', tenant],
    queryFn: () => api.get<AppNotification[]>('/notifications'),
  })
  const refresh = async () => {
    await qc.invalidateQueries({ queryKey: ['notifications'] })
    await qc.invalidateQueries({ queryKey: ['notifications-count'] })
  }
  const read = useMutation({
    mutationFn: (id: string) => api.post(`/notifications/${id}/read`),
    onSuccess: refresh,
  })
  const readAll = useMutation({ mutationFn: () => api.post('/notifications/read-all'), onSuccess: refresh })
  const prefs = useQuery({
    queryKey: ['notification-prefs', tenant],
    queryFn: () => api.get<{ email_enabled: boolean; email_available: boolean }>('/notifications/preferences'),
  })
  const setPrefs = useMutation({
    mutationFn: (email_enabled: boolean) => api.put('/notifications/preferences', { email_enabled }),
    onSuccess: () => qc.invalidateQueries({ queryKey: ['notification-prefs'] }),
  })
  const unread = q.data?.filter((n) => !n.read).length ?? 0
  return (
    <>
      <PageHeader
        title="Notifications"
        subtitle="Demandes à traiter et décisions vous concernant. Le contenu reste général : le détail est sur l'écran concerné."
      />
      {prefs.data && (
        <Card>
          <label className="flex items-center gap-2 text-sm">
            <input
              type="checkbox"
              checked={prefs.data.email_enabled}
              disabled={setPrefs.isPending}
              onChange={(e) => setPrefs.mutate(e.target.checked)}
            />
            Me prévenir aussi par courriel (titre général et lien, sans détail)
          </label>
          {!prefs.data.email_available && (
            <p className="mt-1 text-xs text-slate-500">
              L'envoi de courriels n'est pas configuré sur ce serveur : la préférence est enregistrée mais rien ne sera envoyé.
            </p>
          )}
        </Card>
      )}
      <Card>
        {unread > 0 && (
          <div className="mb-3">
            <Button variant="secondary" onClick={() => readAll.mutate()} loading={readAll.isPending}>
              Tout marquer comme lu
            </Button>
          </div>
        )}
        {q.isLoading ? (
          <Skeleton rows={3} />
        ) : q.isError ? (
          <ErrorBox error={q.error} />
        ) : q.data!.length === 0 ? (
          <EmptyState title="Aucune notification" />
        ) : (
          <ul className="divide-y divide-slate-200 dark:divide-slate-800">
            {q.data!.map((n) => (
              <li key={n.id} className="flex items-start justify-between gap-3 py-3">
                <button
                  className="text-left"
                  onClick={() => {
                    if (!n.read) read.mutate(n.id)
                    if (n.link) nav(n.link)
                  }}
                >
                  <span className={n.read ? 'text-slate-600 dark:text-slate-300' : 'font-semibold'}>
                    {n.title}
                  </span>
                  {n.body && <span className="block text-sm text-slate-500">{n.body}</span>}
                  <span className="block text-xs text-slate-400">
                    {new Date(n.created_at).toLocaleString()}
                  </span>
                </button>
                {!n.read && (
                  <Button variant="ghost" onClick={() => read.mutate(n.id)}>
                    Marquer lu
                  </Button>
                )}
              </li>
            ))}
          </ul>
        )}
      </Card>
    </>
  )
}
