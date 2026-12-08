import { useState } from 'react'
import { Link } from 'react-router-dom'
import { useForm } from 'react-hook-form'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { api } from '../../lib/api'
import { useAuth } from '../../app/auth'
import type { JobApplication, JobOpening, RecruitmentStage } from '../../lib/types'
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

const OPENING: Record<JobOpening['status'], { label: string; tone: 'amber' | 'green' | 'slate' | 'red' }> = {
  draft: { label: 'Brouillon', tone: 'amber' },
  open: { label: 'Ouvert', tone: 'green' },
  closed: { label: 'Clos', tone: 'slate' },
  cancelled: { label: 'Annulé', tone: 'red' },
}

function NewOpening() {
  const qc = useQueryClient()
  const { register, handleSubmit, reset } = useForm<{
    title: string
    headcount: string
    description: string
  }>({
    defaultValues: { headcount: '1' },
  })
  const create = useMutation({
    mutationFn: (v: { title: string; headcount: string; description: string }) =>
      api.post('/recruitment/openings', {
        title: v.title,
        headcount: Number(v.headcount),
        description: v.description || null,
      }),
    onSuccess: async () => {
      reset({ headcount: '1' })
      await qc.invalidateQueries({ queryKey: ['openings'] })
    },
  })
  return (
    <Card title="Nouveau poste à pourvoir">
      <form onSubmit={handleSubmit((v) => create.mutate(v))} className="grid items-end gap-3 sm:grid-cols-4">
        {create.isError && (
          <div className="sm:col-span-4">
            <ErrorBox error={create.error} />
          </div>
        )}
        <div className="sm:col-span-2">
          <Field label="Intitulé">
            {(i) => <Input id={i} required maxLength={120} {...register('title')} />}
          </Field>
        </div>
        <Field label="Postes à pourvoir">
          {(i) => <Input id={i} type="number" min="1" max="500" required {...register('headcount')} />}
        </Field>
        <div className="sm:col-span-3">
          <Field label="Description">
            {(i) => <Input id={i} maxLength={5000} {...register('description')} />}
          </Field>
        </div>
        <Button type="submit" loading={create.isPending}>
          Créer (brouillon)
        </Button>
      </form>
    </Card>
  )
}

function Pipeline({ opening }: { opening: JobOpening }) {
  const qc = useQueryClient()
  const stages = useQuery({
    queryKey: ['recruitment-stages'],
    queryFn: () => api.get<RecruitmentStage[]>('/recruitment/stages'),
  })
  const apps = useQuery({
    queryKey: ['applications', opening.id],
    queryFn: () => api.get<JobApplication[]>(`/recruitment/openings/${opening.id}/applications`),
  })
  const refresh = async () => {
    await qc.invalidateQueries({ queryKey: ['applications', opening.id] })
    await qc.invalidateQueries({ queryKey: ['openings'] })
  }
  const { register, handleSubmit, reset } = useForm<{
    first_name: string
    last_name: string
    email: string
    phone: string
    source: string
  }>()
  const add = useMutation({
    mutationFn: (v: {
      first_name: string
      last_name: string
      email: string
      phone: string
      source: string
    }) =>
      api.post(`/recruitment/openings/${opening.id}/applications`, {
        ...v,
        email: v.email || null,
        phone: v.phone || null,
        source: v.source || null,
      }),
    onSuccess: async () => {
      reset()
      await refresh()
    },
  })
  const act = useMutation({
    mutationFn: (v: { path: string; body: unknown }) => api.post(v.path, v.body),
    onSuccess: refresh,
  })
  const movable = stages.data?.filter((s) => s.active && s.kind !== 'hired') ?? []
  return (
    <div className="space-y-4">
      {opening.status === 'open' && (
        <form
          onSubmit={handleSubmit((v) => add.mutate(v))}
          className="grid items-end gap-3 sm:grid-cols-6"
          aria-label="Ajouter un candidat"
        >
          {add.isError && (
            <div className="sm:col-span-6">
              <ErrorBox error={add.error} />
            </div>
          )}
          <Field label="Prénom">
            {(i) => <Input id={i} required maxLength={80} {...register('first_name')} />}
          </Field>
          <Field label="Nom">
            {(i) => <Input id={i} required maxLength={80} {...register('last_name')} />}
          </Field>
          <Field label="Courriel">{(i) => <Input id={i} type="email" {...register('email')} />}</Field>
          <Field label="Téléphone">{(i) => <Input id={i} maxLength={40} {...register('phone')} />}</Field>
          <Field label="Source">{(i) => <Input id={i} maxLength={80} {...register('source')} />}</Field>
          <Button type="submit" loading={add.isPending}>
            Ajouter
          </Button>
        </form>
      )}
      {act.isError && <ErrorBox error={act.error} />}
      {apps.isLoading ? (
        <Skeleton rows={2} />
      ) : apps.isError ? (
        <ErrorBox error={apps.error} />
      ) : apps.data!.length === 0 ? (
        <EmptyState title="Aucune candidature" />
      ) : (
        <Table head={['Candidat', 'Contact', 'Étape', 'Note moy.', '']}>
          {apps.data!.map((a) => (
            <tr key={a.id}>
              <Td>
                {a.first_name} {a.last_name}
                {a.source && <span className="block text-xs text-slate-500">via {a.source}</span>}
                {a.rejection_reason && (
                  <span className="block text-xs text-slate-500">{a.rejection_reason}</span>
                )}
              </Td>
              <Td>
                {a.email ?? '—'}
                {a.phone && <span className="block text-xs text-slate-500">{a.phone}</span>}
              </Td>
              <Td>
                {a.hired_employee_id || opening.status !== 'open' ? (
                  <Badge
                    tone={a.stage_kind === 'hired' ? 'green' : a.stage_kind === 'rejected' ? 'red' : 'blue'}
                  >
                    {a.stage_label}
                  </Badge>
                ) : (
                  <Select
                    aria-label={`Étape de ${a.first_name} ${a.last_name}`}
                    value={a.stage_id}
                    onChange={(e) => {
                      const st = movable.find((s) => s.id === e.target.value)
                      let note: string | null = null
                      if (st?.kind === 'rejected') {
                        note = prompt('Motif du refus (obligatoire)')
                        if (!note) return
                      }
                      act.mutate({
                        path: `/recruitment/applications/${a.id}/move`,
                        body: { stage_id: e.target.value, note },
                      })
                    }}
                  >
                    {movable.map((s) => (
                      <option key={s.id} value={s.id}>
                        {s.label}
                      </option>
                    ))}
                  </Select>
                )}
              </Td>
              <Td className="tabular-nums">{a.average_rating ? a.average_rating.toFixed(1) : '—'}</Td>
              <Td className="text-right">
                {a.hired_employee_id && (
                  <Link className="text-brand-600 hover:underline" to={`/employees/${a.hired_employee_id}`}>
                    Fiche employé
                  </Link>
                )}
                {!a.hired_employee_id && opening.status === 'open' && a.stage_kind === 'active' && (
                  <>
                    <Button
                      variant="ghost"
                      onClick={() => {
                        const r = prompt('Note de 1 à 5')
                        if (!r) return
                        const comment = prompt('Commentaire (facultatif)')
                        act.mutate({
                          path: `/recruitment/applications/${a.id}/evaluations`,
                          body: { rating: Number(r), comment: comment || null },
                        })
                      }}
                    >
                      Évaluer
                    </Button>{' '}
                    <Button
                      variant="secondary"
                      onClick={() => {
                        const matricule = prompt('Matricule du nouvel employé')
                        if (!matricule) return
                        const hire_date = prompt("Date d'embauche (AAAA-MM-JJ)")
                        if (!hire_date) return
                        const contract_type = prompt(
                          'Type de contrat : cdi, cdd, stage, journalier ou consultant',
                        )
                        if (!contract_type) return
                        act.mutate({
                          path: `/recruitment/applications/${a.id}/hire`,
                          body: { matricule, hire_date, contract_type },
                        })
                      }}
                    >
                      Embaucher
                    </Button>
                  </>
                )}
                {!a.anonymized && a.stage_kind !== 'active' && (
                  <Button
                    variant="ghost"
                    onClick={() => {
                      if (
                        confirm(
                          'Anonymiser ce candidat ? Ses données personnelles seront effacées, de façon irréversible.',
                        )
                      )
                        act.mutate({ path: `/recruitment/candidates/${a.candidate_id}/anonymize`, body: {} })
                    }}
                  >
                    Anonymiser
                  </Button>
                )}
              </Td>
            </tr>
          ))}
        </Table>
      )}
    </div>
  )
}

export default function RecruitmentPage() {
  const { me, can } = useAuth()
  const qc = useQueryClient()
  const manage = can('recruitment_manage')
  const [selected, setSelected] = useState<string | null>(null)
  const q = useQuery({
    queryKey: ['openings', me?.active_tenant_id],
    queryFn: () => api.get<JobOpening[]>('/recruitment/openings'),
  })
  const status = useMutation({
    mutationFn: (v: { id: string; status: string }) =>
      api.post(`/recruitment/openings/${v.id}/status`, { status: v.status }),
    onSuccess: () => qc.invalidateQueries({ queryKey: ['openings'] }),
  })
  const current = q.data?.find((o) => o.id === selected)
  return (
    <>
      <PageHeader
        title="Recrutement"
        subtitle="Postes, candidatures et embauche. Données personnelles de candidats : accès réservé aux RH."
      />
      <div className="space-y-6">
        {manage && <NewOpening />}
        <Card title="Postes">
          {status.isError && <ErrorBox error={status.error} />}
          {q.isLoading ? (
            <Skeleton rows={3} />
          ) : q.isError ? (
            <ErrorBox error={q.error} />
          ) : q.data!.length === 0 ? (
            <EmptyState title="Aucun poste" />
          ) : (
            <Table head={['Intitulé', 'Statut', 'Candidatures', 'Embauchés / postes', '']}>
              {q.data!.map((o) => (
                <tr key={o.id}>
                  <Td>
                    <button
                      className="text-brand-600 hover:underline"
                      onClick={() => setSelected(selected === o.id ? null : o.id)}
                    >
                      {o.title}
                    </button>
                  </Td>
                  <Td>
                    <Badge tone={OPENING[o.status].tone}>{OPENING[o.status].label}</Badge>
                  </Td>
                  <Td className="tabular-nums">{o.applications}</Td>
                  <Td className="tabular-nums">
                    {o.hired} / {o.headcount}
                  </Td>
                  <Td className="text-right">
                    {manage && o.status === 'draft' && (
                      <Button variant="secondary" onClick={() => status.mutate({ id: o.id, status: 'open' })}>
                        Ouvrir
                      </Button>
                    )}{' '}
                    {manage && o.status === 'open' && (
                      <Button variant="ghost" onClick={() => status.mutate({ id: o.id, status: 'closed' })}>
                        Clore
                      </Button>
                    )}{' '}
                    {manage && (o.status === 'draft' || o.status === 'open') && (
                      <Button
                        variant="ghost"
                        onClick={() => status.mutate({ id: o.id, status: 'cancelled' })}
                      >
                        Annuler
                      </Button>
                    )}
                  </Td>
                </tr>
              ))}
            </Table>
          )}
        </Card>
        {current && (
          <Card title={`Candidatures — ${current.title}`}>
            <Pipeline opening={current} />
          </Card>
        )}
      </div>
    </>
  )
}
