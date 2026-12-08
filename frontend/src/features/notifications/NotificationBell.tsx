import { Link } from 'react-router-dom'
import { Bell } from 'lucide-react'
import { useQuery } from '@tanstack/react-query'
import { api } from '../../lib/api'

/** Cloche de l'en-tête : nombre de notifications non lues (relevé toutes les 60 s), lien vers la liste. */
export default function NotificationBell({ tenantId }: { tenantId: string | null }) {
  const q = useQuery({
    queryKey: ['notifications-count', tenantId],
    queryFn: () => api.get<{ unread: number }>('/notifications/count'),
    refetchInterval: 60_000,
    enabled: !!tenantId,
  })
  const n = q.data?.unread ?? 0
  return (
    <Link
      to="/notifications"
      aria-label={n > 0 ? `Notifications : ${n} non lue${n > 1 ? 's' : ''}` : 'Notifications'}
      className="relative rounded-lg p-2 text-slate-600 hover:bg-slate-100 dark:text-slate-300 dark:hover:bg-slate-800"
    >
      <Bell className="h-5 w-5" aria-hidden />
      {n > 0 && (
        <span className="absolute -right-0.5 -top-0.5 min-w-4 rounded-full bg-red-600 px-1 text-center text-[10px] font-semibold leading-4 text-white">
          {n > 99 ? '99+' : n}
        </span>
      )}
    </Link>
  )
}
