import { useState } from 'react'
import { useParams } from 'react-router-dom'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { api } from '../../lib/api'
import { useAuth } from '../../app/auth'
import { money, periodLabel } from '../../lib/format'
import type { PaymentsPreview, PaymentTemplate, PayslipDetail, RunDetail } from '../../lib/types'
import {
  Badge,
  Button,
  Card,
  ErrorBox,
  Kpi,
  PageHeader,
  Select,
  Skeleton,
  StatusBadge,
  Table,
  Td,
} from '../../components/ui'
import { Link } from 'react-router-dom'
import { Download } from 'lucide-react'
import PayslipView from './PayslipView'

const METHOD: Record<string, string> = {
  bank: 'Virement bancaire',
  mobile_money: 'Mobile money',
  cash: 'Espèces',
}

function PaymentOrders({ id, currency }: { id: string; currency: string }) {
  const [tpl, setTpl] = useState('')
  const tpls = useQuery({
    queryKey: ['payment-templates', 'export'],
    queryFn: () => api.get<PaymentTemplate[]>('/payment-templates?direction=export'),
  })
  const q = useQuery({
    queryKey: ['payments', id],
    queryFn: () => api.get<PaymentsPreview>(`/payroll/runs/${id}/payments`),
  })
  if (q.isLoading) return <Skeleton rows={2} />
  if (q.isError) return <ErrorBox error={q.error} />
  const p = q.data!
  return (
    <Card title="Ordres de paiement">
      <p className="mb-3 text-sm text-slate-600 dark:text-slate-300">
        {p.ready.length} ordre(s) prêt(s), total{' '}
        {money(
          p.ready.reduce((a, r) => a + Number(r.net), 0),
          p.currency || currency,
        )}
        . Le CSV est générique : adaptez-le au format de votre banque ou opérateur.
      </p>
      {p.missing.length > 0 && (
        <div
          role="alert"
          className="mb-3 rounded-lg bg-amber-50 p-3 text-sm text-amber-900 dark:bg-amber-950 dark:text-amber-200"
        >
          Sans coordonnées de paiement (exclus du CSV) :{' '}
          {p.missing.map((m, i) => (
            <span key={m.employee_id}>
              {i > 0 && ', '}
              <Link className="font-medium underline" to={`/employees/${m.employee_id}`}>
                {m.employee_name}
              </Link>
            </span>
          ))}
          .
        </div>
      )}
      <Table head={['Matricule', 'Employé', 'Mode', 'Banque ou opérateur', 'Compte', 'Net']}>
        {p.ready.map((r) => (
          <tr key={r.employee_id}>
            <Td className="font-mono text-xs">{r.matricule}</Td>
            <Td>{r.employee_name}</Td>
            <Td>{METHOD[r.method ?? ''] ?? r.method}</Td>
            <Td>{r.provider ?? '—'}</Td>
            <Td className="font-mono text-xs">{r.account_masked ?? '—'}</Td>
            <Td className="tabular-nums">{money(r.net, p.currency)}</Td>
          </tr>
        ))}
      </Table>
      {tpls.data && tpls.data.length > 0 && (
        <div className="mt-4 max-w-sm">
          <Select aria-label="Modèle d'export" value={tpl} onChange={(e) => setTpl(e.target.value)}>
            <option value="">CSV générique par défaut</option>
            {tpls.data.map((t) => (
              <option key={t.id} value={t.id}>
                {t.name} v{t.version}
              </option>
            ))}
          </Select>
        </div>
      )}
      <a
        href={`/api/v1/payroll/runs/${id}/payments.csv${tpl ? `?template_id=${tpl}` : ''}`}
        className="mt-4 inline-flex items-center gap-2 rounded-lg border border-slate-300 px-3.5 py-2 text-sm font-medium hover:bg-slate-50 dark:border-slate-700 dark:hover:bg-slate-800"
      >
        <Download className="h-4 w-4" aria-hidden /> Exporter les paiements (CSV)
      </a>
    </Card>
  )
}

export default function RunDetailPage() {
  const { id = '' } = useParams()
  const { me, can } = useAuth()
  const qc = useQueryClient()
  const [open, setOpen] = useState<string | null>(null)
  const q = useQuery({ queryKey: ['run', id], queryFn: () => api.get<RunDetail>(`/payroll/runs/${id}`) })
  const slip = useQuery({
    queryKey: ['payslip', open],
    queryFn: () => api.get<PayslipDetail>(`/payslips/${open}`),
    enabled: !!open,
  })
  const act = useMutation({
    mutationFn: (a: 'recalculate' | 'validate' | 'close') => api.post(`/payroll/runs/${id}/${a}`),
    onSuccess: async () => {
      await qc.invalidateQueries({ queryKey: ['run', id] })
      await qc.invalidateQueries({ queryKey: ['runs'] })
    },
  })
  const currency = me?.tenants.find((t) => t.id === me.active_tenant_id)?.currency ?? 'USD'
  if (q.isLoading) return <Skeleton rows={4} />
  if (q.isError) return <ErrorBox error={q.error} />
  const { run, items } = q.data!
  const manage = can('payroll_manage')

  return (
    <>
      <PageHeader
        title={`Paie ${periodLabel(run.year, run.month)}`}
        subtitle={`${run.rule_set_name} v${run.rule_version}`}
        actions={
          <>
            <StatusBadge status={run.status} />
            {run.simulation && <Badge tone="amber">Simulation</Badge>}
          </>
        }
      />
      {run.simulation && (
        <div
          role="note"
          className="mb-4 rounded-lg bg-amber-50 p-3 text-sm text-amber-900 dark:bg-amber-950 dark:text-amber-200"
        >
          Simulation : le jeu de règles n'est pas approuvé. Cette paie ne peut pas être validée ni clôturée,
          et les bulletins ne sont pas diffusés aux employés.
        </div>
      )}
      {act.isError && (
        <div className="mb-4">
          <ErrorBox error={act.error} />
        </div>
      )}
      <div className="mb-6 grid gap-4 sm:grid-cols-3">
        <Kpi label="Total brut" value={money(run.total_gross, currency)} />
        <Kpi label="Total net" value={money(run.total_net, currency)} />
        <Kpi label="Coût employeur" value={money(run.total_employer_cost, currency)} />
      </div>
      {manage && run.status !== 'closed' && (
        <div className="mb-6 flex flex-wrap gap-2">
          {run.status === 'draft' && (
            <Button variant="secondary" loading={act.isPending} onClick={() => act.mutate('recalculate')}>
              Recalculer
            </Button>
          )}
          {run.status === 'draft' && (
            <Button disabled={run.simulation} loading={act.isPending} onClick={() => act.mutate('validate')}>
              Valider
            </Button>
          )}
          {run.status === 'validated' && (
            <Button
              loading={act.isPending}
              onClick={() => {
                if (confirm('Clôturer cette paie ? Elle sera définitivement figée.')) act.mutate('close')
              }}
            >
              Clôturer
            </Button>
          )}
        </div>
      )}
      {q.data!.warnings.length > 0 && (
        <ul className="mb-4 list-disc pl-5 text-sm text-amber-800">
          {q.data!.warnings.map((w) => (
            <li key={w}>{w}</li>
          ))}
        </ul>
      )}
      {manage && !run.simulation && run.status !== 'draft' && (
        <div className="mb-6">
          <PaymentOrders id={id} currency={currency} />
        </div>
      )}
      <Card title="Détail par employé">
        <Table head={['Matricule', 'Employé', 'Brut', 'Net', 'Coût employeur', '']}>
          {items.map((i) => (
            <tr key={i.id}>
              <Td className="font-mono text-xs">{i.matricule}</Td>
              <Td className="font-medium">{i.employee_name}</Td>
              <Td className="tabular-nums">{money(i.gross, currency)}</Td>
              <Td className="tabular-nums">{money(i.net, currency)}</Td>
              <Td className="tabular-nums">{money(i.employer_cost, currency)}</Td>
              <Td className="text-right">
                <Button variant="ghost" onClick={() => setOpen(open === i.id ? null : i.id)}>
                  {open === i.id ? 'Masquer' : 'Voir le calcul'}
                </Button>
              </Td>
            </tr>
          ))}
        </Table>
      </Card>
      {open && (
        <div className="mt-6">
          {slip.isLoading ? (
            <Skeleton rows={4} />
          ) : slip.isError ? (
            <ErrorBox error={slip.error} />
          ) : (
            <PayslipView slip={slip.data!} />
          )}
        </div>
      )}
    </>
  )
}
