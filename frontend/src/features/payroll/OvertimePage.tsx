import { useState } from 'react'
import { Link } from 'react-router-dom'
import { useForm } from 'react-hook-form'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { api } from '../../lib/api'
import { useAuth } from '../../app/auth'
import type { Overtime, Employee, Page } from '../../lib/types'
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

const STATUS: Record<Overtime['status'], { label: string; tone: 'amber' | 'blue' | 'green' | 'slate' }> = {
  pending: { label: 'En attente', tone: 'amber' },
  approved: { label: 'Approuvé', tone: 'blue' },
  applied: { label: 'Appliqué à une paie', tone: 'green' },
  cancelled: { label: 'Annulé', tone: 'slate' },
}

interface Form {
  employee_id: string
  period: string
  tier: string
  hours: string
  note: string
}

function CreateForm() {
  const qc = useQueryClient()
  const emps = useQuery({
    queryKey: ['employees-select'],
    queryFn: () => api.get<Page<Employee>>('/employees?limit=100&status=active'),
  })
  const { register, handleSubmit, reset } = useForm<Form>()
  const create = useMutation({
    mutationFn: (v: Form) =>
      api.post(`/employees/${v.employee_id}/overtime`, {
        year: Number(v.period.slice(0, 4)),
        month: Number(v.period.slice(5, 7)),
        tier: v.tier.trim(),
        hours: v.hours,
        note: v.note || null,
      }),
    onSuccess: async () => {
      reset()
      await qc.invalidateQueries({ queryKey: ['overtime'] })
    },
  })
  return (
    <Card title="Saisir des heures supplémentaires">
      <p className="mb-3 text-sm text-slate-600 dark:text-slate-300">
        Le code de palier doit exister dans le jeu de règles utilisé pour la paie : paliers, coefficients,
        diviseur horaire et plafond sont paramétrés là, jamais ici. Sans paramétrage, le calcul de la paie
        refuse les heures saisies. Une saisie doit être approuvée par une autre personne et n'est plus
        possible dans un mois dont la paie est validée.
      </p>
      <form
        onSubmit={handleSubmit((v) => create.mutate(v))}
        className="grid items-end gap-3 sm:grid-cols-2 lg:grid-cols-3"
      >
        {create.isError && (
          <div className="sm:col-span-2 lg:col-span-3">
            <ErrorBox error={create.error} />
          </div>
        )}
        <Field label="Employé">
          {(i) => (
            <Select id={i} required {...register('employee_id')}>
              <option value="">Choisir…</option>
              {emps.data?.items.map((e) => (
                <option key={e.id} value={e.id}>
                  {e.matricule} {e.first_name} {e.last_name}
                </option>
              ))}
            </Select>
          )}
        </Field>
        <Field label="Mois de paie">
          {(i) => <Input id={i} type="month" required {...register('period')} />}
        </Field>
        <Field label="Code du palier">
          {(i) => <Input id={i} required maxLength={20} pattern="[A-Za-z0-9_]+" {...register('tier')} />}
        </Field>
        <Field label="Heures">
          {(i) => (
            <Input id={i} type="number" step="0.01" min="0.01" max="744" required {...register('hours')} />
          )}
        </Field>
        <Field label="Note">{(i) => <Input id={i} maxLength={500} {...register('note')} />}</Field>
        <div>
          <Button type="submit" loading={create.isPending}>
            Enregistrer
          </Button>
        </div>
      </form>
    </Card>
  )
}

export default function OvertimesPage() {
  const { me, can } = useAuth()
  const qc = useQueryClient()
  const manage = can('payroll_manage')
  const [status, setStatus] = useState('')
  const q = useQuery({
    queryKey: ['overtime', me?.active_tenant_id, status],
    queryFn: () => api.get<Overtime[]>(`/payroll/overtime${status ? `?status=${status}` : ''}`),
  })
  const act = useMutation({
    mutationFn: (v: { id: string; action: 'approve' | 'cancel'; reason?: string }) =>
      api.post(`/payroll/overtime/${v.id}/${v.action}`, v.action === 'cancel' ? { reason: v.reason } : {}),
    onSuccess: () => qc.invalidateQueries({ queryKey: ['overtime'] }),
  })
  return (
    <>
      <PageHeader
        title="Heures supplémentaires"
        subtitle="Saisies par palier, approuvées à deux et appliquées à la paie"
      />
      <div className="space-y-6">
        {manage && <CreateForm />}
        <Card title="Saisies">
          <div className="mb-3 max-w-xs">
            <Select
              aria-label="Filtrer par statut"
              value={status}
              onChange={(e) => setStatus(e.target.value)}
            >
              <option value="">Tous les statuts</option>
              {Object.entries(STATUS).map(([k, v]) => (
                <option key={k} value={k}>
                  {v.label}
                </option>
              ))}
            </Select>
          </div>
          {act.isError && <ErrorBox error={act.error} />}
          {q.isLoading ? (
            <Skeleton rows={3} />
          ) : q.isError ? (
            <ErrorBox error={q.error} />
          ) : q.data!.length === 0 ? (
            <EmptyState title="Aucune saisie" />
          ) : (
            <Table head={['Employé', 'Mois', 'Palier', 'Heures', 'Statut', '']}>
              {q.data!.map((b) => (
                <tr key={b.id}>
                  <Td>
                    <Link className="text-brand-600 hover:underline" to={`/employees/${b.employee_id}`}>
                      {b.employee_name}
                    </Link>
                  </Td>
                  <Td>{`${b.year}-${String(b.month).padStart(2, '0')}`}</Td>
                  <Td>
                    {b.tier}
                    {b.note && <span className="block text-xs text-slate-500">{b.note}</span>}
                  </Td>
                  <Td className="tabular-nums">{b.hours}</Td>
                  <Td>
                    <Badge tone={STATUS[b.status].tone}>{STATUS[b.status].label}</Badge>
                  </Td>
                  <Td className="text-right">
                    {manage && b.status === 'pending' && (
                      <Button variant="secondary" onClick={() => act.mutate({ id: b.id, action: 'approve' })}>
                        Approuver
                      </Button>
                    )}{' '}
                    {manage && (b.status === 'pending' || b.status === 'approved') && (
                      <Button
                        variant="ghost"
                        onClick={() => {
                          const reason = prompt("Motif d'annulation (5 caractères minimum)")
                          if (reason) act.mutate({ id: b.id, action: 'cancel', reason })
                        }}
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
      </div>
    </>
  )
}
