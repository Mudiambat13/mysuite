import { useState } from 'react'
import { Link } from 'react-router-dom'
import { useForm } from 'react-hook-form'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { api } from '../../lib/api'
import { useAuth } from '../../app/auth'
import { date, money } from '../../lib/format'
import type { BackPay, Employee, Page } from '../../lib/types'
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

const STATUS: Record<BackPay['status'], { label: string; tone: 'amber' | 'blue' | 'green' | 'slate' }> = {
  pending: { label: 'En attente', tone: 'amber' },
  approved: { label: 'Approuvé', tone: 'blue' },
  applied: { label: 'Appliqué à une paie', tone: 'green' },
  cancelled: { label: 'Annulé', tone: 'slate' },
}

interface Form {
  employee_id: string
  label: string
  amount: string
  origin_from: string
  origin_to: string
  payment_date: string
  reason: string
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
      api.post(`/employees/${v.employee_id}/back-pays`, {
        label: v.label,
        amount: v.amount,
        origin_from: v.origin_from,
        origin_to: v.origin_to,
        payment_date: v.payment_date,
        reason: v.reason || null,
      }),
    onSuccess: async () => {
      reset()
      await qc.invalidateQueries({ queryKey: ['back-pays'] })
    },
  })
  return (
    <Card title="Saisir un rappel de salaire">
      <p className="mb-3 text-sm text-slate-600 dark:text-slate-300">
        Le rappel est payé, et imposé, dans le mois de sa date de paiement. La période d'origine, la date de
        paiement et le montant sont enregistrés et ne peuvent plus être modifiés. Si la période d'origine figure
        déjà dans une paie validée ou clôturée, c'est une <strong>régularisation</strong> : un motif est obligatoire
        et le bulletin d'origine n'est jamais modifié. Un rappel doit être approuvé par une autre personne.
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
        <Field label="Libellé">{(i) => <Input id={i} required {...register('label')} />}</Field>
        <Field label="Montant">
          {(i) => <Input id={i} type="number" step="0.01" min="0.01" required {...register('amount')} />}
        </Field>
        <Field label="Période d'origine : du (mois)">
          {(i) => <Input id={i} type="month" required {...register('origin_from')} />}
        </Field>
        <Field label="Période d'origine : au (mois)">
          {(i) => <Input id={i} type="month" required {...register('origin_to')} />}
        </Field>
        <Field label="Date de paiement">
          {(i) => <Input id={i} type="date" required {...register('payment_date')} />}
        </Field>
        <div className="sm:col-span-2 lg:col-span-3">
          <Field label="Motif de régularisation (obligatoire si la période d'origine est déjà payée)">
            {(i) => <Input id={i} maxLength={500} {...register('reason')} />}
          </Field>
        </div>
        <div>
          <Button type="submit" loading={create.isPending}>
            Enregistrer le rappel
          </Button>
        </div>
      </form>
    </Card>
  )
}

const month = (d: string) => d.slice(0, 7)

export default function BackPaysPage() {
  const { me, can } = useAuth()
  const qc = useQueryClient()
  const manage = can('payroll_manage')
  const [status, setStatus] = useState('')
  const q = useQuery({
    queryKey: ['back-pays', me?.active_tenant_id, status],
    queryFn: () => api.get<BackPay[]>(`/payroll/back-pays${status ? `?status=${status}` : ''}`),
  })
  const act = useMutation({
    mutationFn: (v: { id: string; action: 'approve' | 'cancel'; reason?: string }) =>
      api.post(`/payroll/back-pays/${v.id}/${v.action}`, v.action === 'cancel' ? { reason: v.reason } : {}),
    onSuccess: () => qc.invalidateQueries({ queryKey: ['back-pays'] }),
  })
  const currency = me?.tenants.find((t) => t.id === me.active_tenant_id)?.currency ?? 'USD'
  return (
    <>
      <PageHeader
        title="Rappels de salaire"
        subtitle="Arriérés et régularisations, traçables et approuvés à deux"
      />
      <div className="space-y-6">
        {manage && <CreateForm />}
        <Card title="Rappels">
          <div className="mb-3 max-w-xs">
            <Select aria-label="Filtrer par statut" value={status} onChange={(e) => setStatus(e.target.value)}>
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
            <EmptyState title="Aucun rappel" />
          ) : (
            <Table head={['Employé', 'Libellé', 'Montant', 'Origine', 'Payé le', 'Statut', '']}>
              {q.data!.map((b) => (
                <tr key={b.id}>
                  <Td>
                    <Link className="text-brand-600 hover:underline" to={`/employees/${b.employee_id}`}>
                      {b.employee_name}
                    </Link>
                  </Td>
                  <Td>
                    {b.label}
                    {b.regularization_of_run_id && (
                      <>
                        {' '}
                        <Badge tone="amber">régularisation</Badge>
                      </>
                    )}
                    {b.reason && <span className="block text-xs text-slate-500">Motif : {b.reason}</span>}
                  </Td>
                  <Td className="tabular-nums">{money(b.amount, currency)}</Td>
                  <Td>
                    {month(b.origin_from) === month(b.origin_to)
                      ? month(b.origin_from)
                      : `${month(b.origin_from)} → ${month(b.origin_to)}`}
                  </Td>
                  <Td>{date(b.payment_date)}</Td>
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
