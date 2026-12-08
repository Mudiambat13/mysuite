import { useState } from 'react'
import { Link } from 'react-router-dom'
import { useForm } from 'react-hook-form'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { api } from '../../lib/api'
import { money } from '../../lib/format'
import { useAuth } from '../../app/auth'
import type { Loan, Employee, Page } from '../../lib/types'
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

const STATUS: Record<Loan['status'], { label: string; tone: 'amber' | 'blue' | 'green' | 'slate' }> = {
  pending: { label: 'En attente', tone: 'amber' },
  approved: { label: 'Approuvé', tone: 'blue' },
  cancelled: { label: 'Annulé', tone: 'slate' },
}

interface Form {
  employee_id: string
  kind: 'advance' | 'loan'
  label: string
  principal: string
  installment_amount: string
  first: string
  reason: string
}

function CreateForm() {
  const qc = useQueryClient()
  const emps = useQuery({
    queryKey: ['employees-select'],
    queryFn: () => api.get<Page<Employee>>('/employees?limit=100&status=active'),
  })
  const { register, handleSubmit, reset } = useForm<Form>({ defaultValues: { kind: 'advance' } })
  const create = useMutation({
    mutationFn: (v: Form) =>
      api.post(`/employees/${v.employee_id}/loans`, {
        kind: v.kind,
        label: v.label,
        principal: v.principal,
        installment_amount: v.installment_amount,
        first_year: Number(v.first.slice(0, 4)),
        first_month: Number(v.first.slice(5, 7)),
        reason: v.reason || null,
      }),
    onSuccess: async () => {
      reset()
      await qc.invalidateQueries({ queryKey: ['loans'] })
    },
  })
  return (
    <Card title="Saisir une avance ou un prêt">
      <p className="mb-3 text-sm text-slate-600 dark:text-slate-300">
        Remboursement par retenues mensuelles sur la paie, sans intérêt : chaque échéance a le montant choisi,
        la dernière reçoit le solde. L'échéancier ne peut plus être modifié (annuler et recréer). Une demande
        doit être approuvée par une autre personne. Une limite de retenue éventuelle est un paramètre du jeu
        de règles.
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
        <Field label="Type">
          {(i) => (
            <Select id={i} {...register('kind')}>
              <option value="advance">Avance sur salaire</option>
              <option value="loan">Prêt</option>
            </Select>
          )}
        </Field>
        <Field label="Libellé">
          {(i) => <Input id={i} required maxLength={120} {...register('label')} />}
        </Field>
        <Field label="Montant total">
          {(i) => <Input id={i} type="number" step="0.01" min="0.01" required {...register('principal')} />}
        </Field>
        <Field label="Montant de l'échéance mensuelle">
          {(i) => (
            <Input id={i} type="number" step="0.01" min="0.01" required {...register('installment_amount')} />
          )}
        </Field>
        <Field label="Première retenue (mois)">
          {(i) => <Input id={i} type="month" required {...register('first')} />}
        </Field>
        <div className="sm:col-span-2 lg:col-span-3">
          <Field label="Motif">{(i) => <Input id={i} maxLength={500} {...register('reason')} />}</Field>
        </div>
        <div>
          <Button type="submit" loading={create.isPending}>
            Enregistrer
          </Button>
        </div>
      </form>
    </Card>
  )
}

export default function LoansPage() {
  const { me, can } = useAuth()
  const qc = useQueryClient()
  const manage = can('payroll_manage')
  const currency = me?.tenants.find((t) => t.id === me.active_tenant_id)?.currency ?? 'USD'
  const [status, setStatus] = useState('')
  const q = useQuery({
    queryKey: ['loans', me?.active_tenant_id, status],
    queryFn: () => api.get<Loan[]>(`/payroll/loans${status ? `?status=${status}` : ''}`),
  })
  const act = useMutation({
    mutationFn: (v: { id: string; action: 'approve' | 'cancel'; reason?: string }) =>
      api.post(`/payroll/loans/${v.id}/${v.action}`, v.action === 'cancel' ? { reason: v.reason } : {}),
    onSuccess: () => qc.invalidateQueries({ queryKey: ['loans'] }),
  })
  return (
    <>
      <PageHeader title="Avances et prêts" subtitle="Retenues mensuelles sur la paie, approuvées à deux" />
      <div className="space-y-6">
        {manage && <CreateForm />}
        <Card title="Demandes">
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
            <EmptyState title="Aucune avance ni prêt" />
          ) : (
            <Table head={['Employé', 'Libellé', 'Total', 'Échéance', 'Remboursé', 'Restant', 'Statut', '']}>
              {q.data!.map((b) => (
                <tr key={b.id}>
                  <Td>
                    <Link className="text-brand-600 hover:underline" to={`/employees/${b.employee_id}`}>
                      {b.employee_name}
                    </Link>
                  </Td>
                  <Td>
                    {b.kind === 'loan' ? 'Prêt' : 'Avance'} : {b.label}
                    <span className="block text-xs text-slate-500">
                      {b.installments} échéance(s) dès{' '}
                      {`${b.first_year}-${String(b.first_month).padStart(2, '0')}`}
                    </span>
                  </Td>
                  <Td className="tabular-nums">{money(b.principal, currency)}</Td>
                  <Td className="tabular-nums">{money(b.installment_amount, currency)}</Td>
                  <Td className="tabular-nums">{money(b.repaid, currency)}</Td>
                  <Td className="tabular-nums">{money(b.remaining, currency)}</Td>
                  <Td>
                    <Badge tone={STATUS[b.status].tone}>{STATUS[b.status].label}</Badge>
                  </Td>
                  <Td className="text-right">
                    {manage && b.status === 'pending' && (
                      <Button variant="secondary" onClick={() => act.mutate({ id: b.id, action: 'approve' })}>
                        Approuver
                      </Button>
                    )}{' '}
                    {manage && b.status !== 'cancelled' && (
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
