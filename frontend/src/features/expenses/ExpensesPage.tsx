import { Fragment, useState } from 'react'
import { useFieldArray, useForm } from 'react-hook-form'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { api } from '../../lib/api'
import { money } from '../../lib/format'
import { useAuth } from '../../app/auth'
import type { ExpenseCategory, ExpenseClaim, ExpenseLine } from '../../lib/types'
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
  ExpenseClaim['status'],
  { label: string; tone: 'amber' | 'blue' | 'green' | 'slate' | 'red' }
> = {
  submitted: { label: 'En attente', tone: 'amber' },
  approved: { label: 'Approuvée', tone: 'blue' },
  rejected: { label: 'Refusée', tone: 'red' },
  paid: { label: 'Remboursée', tone: 'green' },
  cancelled: { label: 'Annulée', tone: 'slate' },
}

interface ClaimForm {
  title: string
  currency: string
  lines: { spent_on: string; category_id: string; description: string; amount: string; receipt_ref: string }[]
}

function NewClaim({ categories, currency }: { categories: ExpenseCategory[]; currency: string }) {
  const qc = useQueryClient()
  const active = categories.filter((c) => c.active)
  const { register, control, handleSubmit, reset } = useForm<ClaimForm>({
    defaultValues: {
      currency,
      lines: [{ spent_on: '', category_id: '', description: '', amount: '', receipt_ref: '' }],
    },
  })
  const { fields, append, remove } = useFieldArray({ control, name: 'lines' })
  const create = useMutation({
    mutationFn: (v: ClaimForm) =>
      api.post('/expenses/claims', {
        title: v.title,
        currency: v.currency,
        lines: v.lines.map((l) => ({ ...l, receipt_ref: l.receipt_ref || null })),
      }),
    onSuccess: async () => {
      reset()
      await qc.invalidateQueries({ queryKey: ['expense-claims'] })
    },
  })
  return (
    <Card title="Nouvelle note de frais">
      <p className="mb-3 text-sm text-slate-600 dark:text-slate-300">
        Les catégories, plafonds par ligne et justificatifs obligatoires sont définis par votre société. Une
        note soumise ne peut plus être modifiée (l'annuler tant qu'elle est en attente, puis en créer une
        autre).
      </p>
      <form onSubmit={handleSubmit((v) => create.mutate(v))} className="space-y-3">
        {create.isError && <ErrorBox error={create.error} />}
        <div className="grid gap-3 sm:grid-cols-3">
          <div className="sm:col-span-2">
            <Field label="Titre">
              {(i) => <Input id={i} required maxLength={120} {...register('title')} />}
            </Field>
          </div>
          <Field label="Devise">
            {(i) => <Input id={i} required maxLength={3} pattern="[A-Za-z]{3}" {...register('currency')} />}
          </Field>
        </div>
        {fields.map((f, idx) => (
          <div key={f.id} className="grid items-end gap-2 sm:grid-cols-6">
            <Field label="Date">
              {(i) => <Input id={i} type="date" required {...register(`lines.${idx}.spent_on`)} />}
            </Field>
            <Field label="Catégorie">
              {(i) => (
                <Select id={i} required {...register(`lines.${idx}.category_id`)}>
                  <option value="">Choisir…</option>
                  {active.map((c) => (
                    <option key={c.id} value={c.id}>
                      {c.label}
                      {c.max_amount ? ` (max ${c.max_amount})` : ''}
                      {c.receipt_required ? ' · justificatif' : ''}
                    </option>
                  ))}
                </Select>
              )}
            </Field>
            <div className="sm:col-span-2">
              <Field label="Description">
                {(i) => <Input id={i} required maxLength={200} {...register(`lines.${idx}.description`)} />}
              </Field>
            </div>
            <Field label="Montant">
              {(i) => (
                <Input
                  id={i}
                  type="number"
                  step="0.01"
                  min="0.01"
                  required
                  {...register(`lines.${idx}.amount`)}
                />
              )}
            </Field>
            <Field label="N° justificatif">
              {(i) => <Input id={i} maxLength={120} {...register(`lines.${idx}.receipt_ref`)} />}
            </Field>
            {fields.length > 1 && (
              <Button type="button" variant="ghost" onClick={() => remove(idx)}>
                Retirer la ligne
              </Button>
            )}
          </div>
        ))}
        <div className="flex gap-2">
          <Button
            type="button"
            variant="secondary"
            onClick={() =>
              append({ spent_on: '', category_id: '', description: '', amount: '', receipt_ref: '' })
            }
          >
            Ajouter une ligne
          </Button>
          <Button type="submit" loading={create.isPending}>
            Soumettre
          </Button>
        </div>
      </form>
    </Card>
  )
}

function Categories({ categories }: { categories: ExpenseCategory[] }) {
  const qc = useQueryClient()
  const { register, handleSubmit, reset } = useForm<{
    code: string
    label: string
    max_amount: string
    receipt_required: boolean
  }>()
  const create = useMutation({
    mutationFn: (v: { code: string; label: string; max_amount: string; receipt_required: boolean }) =>
      api.post('/expenses/categories', { ...v, max_amount: v.max_amount || null }),
    onSuccess: async () => {
      reset()
      await qc.invalidateQueries({ queryKey: ['expense-categories'] })
    },
  })
  const toggle = useMutation({
    mutationFn: (v: { id: string; active: boolean }) =>
      api.post(`/expenses/categories/${v.id}/active`, { active: v.active }),
    onSuccess: () => qc.invalidateQueries({ queryKey: ['expense-categories'] }),
  })
  return (
    <Card title="Catégories de dépenses">
      <p className="mb-3 text-sm text-slate-600 dark:text-slate-300">
        Plafond par ligne et justificatif obligatoire sont facultatifs : aucune valeur n'est imposée par
        défaut.
      </p>
      <form
        onSubmit={handleSubmit((v) => create.mutate(v))}
        className="mb-4 grid items-end gap-3 sm:grid-cols-5"
      >
        {create.isError && (
          <div className="sm:col-span-5">
            <ErrorBox error={create.error} />
          </div>
        )}
        <Field label="Code">
          {(i) => <Input id={i} required maxLength={20} pattern="[A-Za-z0-9_]+" {...register('code')} />}
        </Field>
        <Field label="Libellé">
          {(i) => <Input id={i} required maxLength={80} {...register('label')} />}
        </Field>
        <Field label="Plafond par ligne">
          {(i) => <Input id={i} type="number" step="0.01" min="0.01" {...register('max_amount')} />}
        </Field>
        <label className="flex items-center gap-2 text-sm">
          <input type="checkbox" {...register('receipt_required')} /> Justificatif obligatoire
        </label>
        <Button type="submit" loading={create.isPending}>
          Ajouter
        </Button>
      </form>
      {categories.length === 0 ? (
        <EmptyState title="Aucune catégorie" />
      ) : (
        <Table head={['Code', 'Libellé', 'Plafond', 'Justificatif', 'Actif']}>
          {categories.map((c) => (
            <tr key={c.id}>
              <Td>{c.code}</Td>
              <Td>{c.label}</Td>
              <Td className="tabular-nums">{c.max_amount ?? '—'}</Td>
              <Td>{c.receipt_required ? 'Oui' : 'Non'}</Td>
              <Td>
                <input
                  type="checkbox"
                  aria-label={`Actif : ${c.label}`}
                  checked={c.active}
                  onChange={(e) => toggle.mutate({ id: c.id, active: e.target.checked })}
                />
              </Td>
            </tr>
          ))}
        </Table>
      )}
    </Card>
  )
}

function Detail({ id }: { id: string }) {
  const q = useQuery({
    queryKey: ['expense-claim', id],
    queryFn: () => api.get<{ claim: ExpenseClaim; lines: ExpenseLine[] }>(`/expenses/claims/${id}`),
  })
  if (q.isLoading) return <Skeleton rows={2} />
  if (q.isError) return <ErrorBox error={q.error} />
  const { claim, lines } = q.data!
  return (
    <div className="space-y-2 text-sm">
      {claim.decision_comment && <p>Commentaire : {claim.decision_comment}</p>}
      {claim.payment_reference && <p>Référence de paiement : {claim.payment_reference}</p>}
      <Table head={['Date', 'Catégorie', 'Description', 'Justificatif', 'Montant']}>
        {lines.map((l) => (
          <tr key={l.id}>
            <Td>{l.spent_on}</Td>
            <Td>{l.category_label}</Td>
            <Td>{l.description}</Td>
            <Td>{l.receipt_ref ?? '—'}</Td>
            <Td className="tabular-nums">{money(l.amount, claim.currency)}</Td>
          </tr>
        ))}
      </Table>
    </div>
  )
}

export default function ExpensesPage() {
  const { me, can } = useAuth()
  const qc = useQueryClient()
  const currency = me?.tenants.find((t) => t.id === me.active_tenant_id)?.currency ?? 'USD'
  const scopes = [
    can('expense_own') && { v: 'mine', l: 'Mes notes' },
    can('expense_approve') && { v: 'team', l: 'À décider (équipe)' },
    can('expense_read_all') && { v: 'all', l: 'Toutes les notes' },
  ].filter(Boolean) as { v: string; l: string }[]
  const [scope, setScope] = useState(scopes[0]?.v ?? 'mine')
  const [status, setStatus] = useState('')
  const [open, setOpen] = useState<string | null>(null)
  const cats = useQuery({
    queryKey: ['expense-categories', me?.active_tenant_id],
    queryFn: () => api.get<ExpenseCategory[]>('/expenses/categories'),
  })
  const q = useQuery({
    queryKey: ['expense-claims', me?.active_tenant_id, scope, status],
    queryFn: () =>
      api.get<ExpenseClaim[]>(`/expenses/claims?scope=${scope}${status ? `&status=${status}` : ''}`),
  })
  const act = useMutation({
    mutationFn: (v: { id: string; path: string; body: unknown }) =>
      api.post(`/expenses/claims/${v.id}/${v.path}`, v.body),
    onSuccess: () => qc.invalidateQueries({ queryKey: ['expense-claims'] }),
  })
  return (
    <>
      <PageHeader
        title="Notes de frais"
        subtitle="Soumission, approbation par le responsable ou les RH, remboursement"
      />
      <div className="space-y-6">
        {can('expense_own') && cats.data && <NewClaim categories={cats.data} currency={currency} />}
        <Card title="Notes">
          <div className="mb-3 flex flex-wrap gap-3">
            <Select aria-label="Périmètre" value={scope} onChange={(e) => setScope(e.target.value)}>
              {scopes.map((s) => (
                <option key={s.v} value={s.v}>
                  {s.l}
                </option>
              ))}
            </Select>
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
            <EmptyState title="Aucune note de frais" />
          ) : (
            <Table head={['Employé', 'Titre', 'Total', 'Statut', '']}>
              {q.data!.map((c) => (
                <Fragment key={c.id}>
                  <tr>
                    <Td>{c.employee_name}</Td>
                    <Td>
                      <button
                        className="text-brand-600 hover:underline"
                        onClick={() => setOpen(open === c.id ? null : c.id)}
                      >
                        {c.title}
                      </button>
                    </Td>
                    <Td className="tabular-nums">{money(c.total, c.currency)}</Td>
                    <Td>
                      <Badge tone={STATUS[c.status].tone}>{STATUS[c.status].label}</Badge>
                    </Td>
                    <Td className="text-right">
                      {scope !== 'mine' && can('expense_approve') && c.status === 'submitted' && (
                        <>
                          <Button
                            variant="secondary"
                            onClick={() =>
                              act.mutate({ id: c.id, path: 'decision', body: { approve: true } })
                            }
                          >
                            Approuver
                          </Button>{' '}
                          <Button
                            variant="ghost"
                            onClick={() => {
                              const comment = prompt('Motif du refus')
                              if (comment)
                                act.mutate({ id: c.id, path: 'decision', body: { approve: false, comment } })
                            }}
                          >
                            Refuser
                          </Button>
                        </>
                      )}
                      {can('expense_pay') && c.status === 'approved' && scope !== 'mine' && (
                        <Button
                          variant="secondary"
                          onClick={() => {
                            const reference = prompt('Référence du paiement (virement, caisse…)')
                            if (reference) act.mutate({ id: c.id, path: 'pay', body: { reference } })
                          }}
                        >
                          Marquer remboursée
                        </Button>
                      )}
                      {scope === 'mine' && c.status === 'submitted' && (
                        <Button
                          variant="ghost"
                          onClick={() => act.mutate({ id: c.id, path: 'cancel', body: {} })}
                        >
                          Annuler
                        </Button>
                      )}
                    </Td>
                  </tr>
                  {open === c.id && (
                    <tr key={`${c.id}-d`}>
                      <td colSpan={5} className="px-4 py-3">
                        <Detail id={c.id} />
                      </td>
                    </tr>
                  )}
                </Fragment>
              ))}
            </Table>
          )}
        </Card>
        {can('expense_categories_manage') && cats.data && <Categories categories={cats.data} />}
      </div>
    </>
  )
}
