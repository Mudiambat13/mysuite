import { useState } from 'react'
import { useForm } from 'react-hook-form'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { api } from '../../lib/api'
import { useAuth } from '../../app/auth'
import type { TrainingCourse, TrainingEnrollment, TrainingSession } from '../../lib/types'
import {
  Badge,
  Button,
  Card,
  EmptyState,
  ErrorBox,
  Field,
  Input,
  PageHeader,
  Select,
  Skeleton,
  Table,
  Td,
} from '../../components/ui'

const STATUS: Record<
  TrainingEnrollment['status'],
  { label: string; tone: 'amber' | 'blue' | 'green' | 'slate' | 'red' }
> = {
  requested: { label: 'En attente', tone: 'amber' },
  approved: { label: 'Approuvée', tone: 'blue' },
  rejected: { label: 'Refusée', tone: 'red' },
  cancelled: { label: 'Annulée', tone: 'slate' },
  attended: { label: 'Suivie', tone: 'green' },
  absent: { label: 'Absent', tone: 'red' },
}

function NewCourse() {
  const qc = useQueryClient()
  const { register, handleSubmit, reset } = useForm({
    defaultValues: { code: '', title: '', provider: '', duration_hours: '', validity_months: '' },
  })
  const create = useMutation({
    mutationFn: (v: Record<string, string>) =>
      api.post('/training/courses', {
        code: v.code,
        title: v.title,
        provider: v.provider || null,
        duration_hours: v.duration_hours || null,
        validity_months: v.validity_months ? Number(v.validity_months) : null,
      }),
    onSuccess: async () => {
      reset()
      await qc.invalidateQueries({ queryKey: ['training-courses'] })
    },
  })
  return (
    <Card title="Nouveau cours">
      <form onSubmit={handleSubmit((v) => create.mutate(v))} className="space-y-3">
        {create.isError && <ErrorBox error={create.error} />}
        <div className="grid gap-3 sm:grid-cols-5">
          <Field label="Code">
            {(i) => <Input id={i} required maxLength={30} {...register('code')} />}
          </Field>
          <div className="sm:col-span-2">
            <Field label="Intitulé">
              {(i) => <Input id={i} required maxLength={200} {...register('title')} />}
            </Field>
          </div>
          <Field label="Organisme">
            {(i) => <Input id={i} maxLength={200} {...register('provider')} />}
          </Field>
          <Field label="Durée (heures)">
            {(i) => <Input id={i} type="number" step="0.5" min="0.5" {...register('duration_hours')} />}
          </Field>
          <Field label="Validité (mois, si certifiant)">
            {(i) => <Input id={i} type="number" min="1" max="240" {...register('validity_months')} />}
          </Field>
        </div>
        <Button type="submit" loading={create.isPending}>
          Ajouter au catalogue
        </Button>
      </form>
    </Card>
  )
}

function NewSession({ courses }: { courses: TrainingCourse[] }) {
  const qc = useQueryClient()
  const { register, handleSubmit, reset } = useForm({
    defaultValues: { course_id: '', starts_on: '', ends_on: '', location: '', capacity: '' },
  })
  const create = useMutation({
    mutationFn: (v: Record<string, string>) =>
      api.post('/training/sessions', {
        course_id: v.course_id,
        starts_on: v.starts_on,
        ends_on: v.ends_on,
        location: v.location || null,
        capacity: v.capacity ? Number(v.capacity) : null,
      }),
    onSuccess: async () => {
      reset()
      await qc.invalidateQueries({ queryKey: ['training-sessions'] })
    },
  })
  return (
    <Card title="Nouvelle session">
      <form onSubmit={handleSubmit((v) => create.mutate(v))} className="space-y-3">
        {create.isError && <ErrorBox error={create.error} />}
        <div className="grid gap-3 sm:grid-cols-5">
          <Field label="Cours">
            {(i) => (
              <Select id={i} required {...register('course_id')}>
                <option value="">Choisir…</option>
                {courses
                  .filter((c) => c.active)
                  .map((c) => (
                    <option key={c.id} value={c.id}>
                      {c.title}
                    </option>
                  ))}
              </Select>
            )}
          </Field>
          <Field label="Début">{(i) => <Input id={i} type="date" required {...register('starts_on')} />}</Field>
          <Field label="Fin">{(i) => <Input id={i} type="date" required {...register('ends_on')} />}</Field>
          <Field label="Lieu">{(i) => <Input id={i} maxLength={200} {...register('location')} />}</Field>
          <Field label="Places">
            {(i) => <Input id={i} type="number" min="1" {...register('capacity')} />}
          </Field>
        </div>
        <Button type="submit" loading={create.isPending}>
          Planifier
        </Button>
      </form>
    </Card>
  )
}

export default function TrainingPage() {
  const { me, can } = useAuth()
  const qc = useQueryClient()
  const tenant = me?.active_tenant_id
  const scopes = [
    can('training_own') && { v: 'mine', l: 'Mes formations' },
    can('training_approve') && { v: 'team', l: 'À décider (équipe)' },
    can('training_read_all') && { v: 'all', l: 'Toutes les inscriptions' },
  ].filter(Boolean) as { v: string; l: string }[]
  const [scope, setScope] = useState(scopes[0]?.v ?? 'mine')
  const [expiring, setExpiring] = useState(false)
  const courses = useQuery({
    queryKey: ['training-courses', tenant],
    queryFn: () => api.get<TrainingCourse[]>('/training/courses'),
  })
  const sessions = useQuery({
    queryKey: ['training-sessions', tenant],
    queryFn: () => api.get<TrainingSession[]>('/training/sessions'),
  })
  const enrollments = useQuery({
    queryKey: ['training-enrollments', tenant, scope, expiring],
    queryFn: () =>
      api.get<TrainingEnrollment[]>(
        `/training/enrollments?scope=${scope}${expiring ? '&expiring_days=90' : ''}`,
      ),
  })
  const refresh = async () => {
    await qc.invalidateQueries({ queryKey: ['training-enrollments'] })
    await qc.invalidateQueries({ queryKey: ['training-sessions'] })
  }
  const enroll = useMutation({
    mutationFn: (session_id: string) => api.post('/training/enrollments', { session_id }),
    onSuccess: refresh,
  })
  const act = useMutation({
    mutationFn: (v: { id: string; path: string; body?: unknown }) =>
      api.post(`/training/enrollments/${v.id}/${v.path}`, v.body ?? {}),
    onSuccess: refresh,
  })
  const cancelSession = useMutation({
    mutationFn: (id: string) => api.post(`/training/sessions/${id}/cancel`, {}),
    onSuccess: refresh,
  })
  const today = new Date().toISOString().slice(0, 10)
  const manage = can('training_manage')
  return (
    <>
      <PageHeader
        title="Formation"
        subtitle="Catalogue, sessions, inscriptions avec validation du responsable ou des RH, suivi des certifications"
      />
      <div className="space-y-4">
        {manage && <NewCourse />}
        {manage && courses.data && <NewSession courses={courses.data} />}
        <Card title="Sessions à venir et passées">
          {sessions.isLoading ? (
            <Skeleton rows={3} />
          ) : sessions.isError ? (
            <ErrorBox error={sessions.error} />
          ) : sessions.data!.length === 0 ? (
            <EmptyState title="Aucune session planifiée" />
          ) : (
            <Table head={['Cours', 'Dates', 'Lieu', 'Places', 'Statut', '']}>
              {sessions.data!.map((s) => (
                <tr key={s.id} className="border-b border-slate-100 dark:border-slate-800">
                  <Td>{s.course_title}</Td>
                  <Td>
                    {s.starts_on} → {s.ends_on}
                  </Td>
                  <Td>{s.location ?? '—'}</Td>
                  <Td>{s.capacity ? `${s.taken} / ${s.capacity}` : `${s.taken}`}</Td>
                  <Td>
                    <Badge tone={s.status === 'scheduled' ? 'green' : 'slate'}>
                      {s.status === 'scheduled' ? 'Planifiée' : 'Annulée'}
                    </Badge>
                  </Td>
                  <Td>
                    <div className="flex gap-2">
                      {can('training_own') && s.status === 'scheduled' && s.starts_on >= today && (
                        <Button variant="secondary" onClick={() => enroll.mutate(s.id)} loading={enroll.isPending}>
                          Demander l'inscription
                        </Button>
                      )}
                      {manage && s.status === 'scheduled' && (
                        <Button
                          variant="ghost"
                          onClick={() => {
                            if (confirm('Annuler cette session ? Les inscriptions en cours seront annulées.'))
                              cancelSession.mutate(s.id)
                          }}
                        >
                          Annuler
                        </Button>
                      )}
                    </div>
                  </Td>
                </tr>
              ))}
            </Table>
          )}
          {(enroll.isError || cancelSession.isError) && <ErrorBox error={enroll.error ?? cancelSession.error} />}
        </Card>
        <Card title="Inscriptions">
          <div className="mb-3 flex flex-wrap items-center gap-3">
            <div className="flex gap-1">
              {scopes.map((s) => (
                <Button key={s.v} variant={scope === s.v ? 'primary' : 'secondary'} onClick={() => setScope(s.v)}>
                  {s.l}
                </Button>
              ))}
            </div>
            <label className="flex items-center gap-2 text-sm">
              <input type="checkbox" checked={expiring} onChange={(e) => setExpiring(e.target.checked)} />
              Certifications échues ou à échéance sous 90 jours
            </label>
          </div>
          {act.isError && <ErrorBox error={act.error} />}
          {enrollments.isLoading ? (
            <Skeleton rows={3} />
          ) : enrollments.isError ? (
            <ErrorBox error={enrollments.error} />
          ) : enrollments.data!.length === 0 ? (
            <EmptyState title="Aucune inscription" />
          ) : (
            <Table head={['Employé', 'Cours', 'Dates', 'Statut', 'Valable jusqu’au', '']}>
              {enrollments.data!.map((n) => {
                const st = STATUS[n.status]
                return (
                  <tr key={n.id} className="border-b border-slate-100 dark:border-slate-800">
                    <Td>
                      {n.employee_name} <span className="text-xs text-slate-500">{n.matricule}</span>
                    </Td>
                    <Td>{n.course_title}</Td>
                    <Td>
                      {n.starts_on} → {n.ends_on}
                    </Td>
                    <Td>
                      <Badge tone={st.tone}>{st.label}</Badge>
                      {n.decision_comment && (
                        <div className="text-xs text-slate-500">{n.decision_comment}</div>
                      )}
                    </Td>
                    <Td>{n.valid_until ?? '—'}</Td>
                    <Td>
                      <div className="flex flex-wrap gap-2">
                        {scope !== 'mine' && can('training_approve') && n.status === 'requested' && (
                          <>
                            <Button
                              variant="secondary"
                              onClick={() => act.mutate({ id: n.id, path: 'decide', body: { approve: true } })}
                            >
                              Approuver
                            </Button>
                            <Button
                              variant="ghost"
                              onClick={() => {
                                const comment = prompt('Motif du refus')
                                if (comment)
                                  act.mutate({ id: n.id, path: 'decide', body: { approve: false, comment } })
                              }}
                            >
                              Refuser
                            </Button>
                          </>
                        )}
                        {manage && n.status === 'approved' && n.starts_on <= today && (
                          <>
                            <Button
                              variant="secondary"
                              onClick={() => act.mutate({ id: n.id, path: 'outcome', body: { attended: true } })}
                            >
                              Présent
                            </Button>
                            <Button
                              variant="ghost"
                              onClick={() => act.mutate({ id: n.id, path: 'outcome', body: { attended: false } })}
                            >
                              Absent
                            </Button>
                          </>
                        )}
                        {(n.status === 'requested' || n.status === 'approved') && scope === 'mine' && (
                          <Button variant="ghost" onClick={() => act.mutate({ id: n.id, path: 'cancel' })}>
                            Annuler
                          </Button>
                        )}
                      </div>
                    </Td>
                  </tr>
                )
              })}
            </Table>
          )}
        </Card>
      </div>
    </>
  )
}
