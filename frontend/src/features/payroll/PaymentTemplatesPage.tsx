import { useState } from 'react'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { api } from '../../lib/api'
import { useAuth } from '../../app/auth'
import type { PaymentTemplate } from '../../lib/types'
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

const SOURCES = [
  ['matricule', 'Matricule'],
  ['employee_name', "Nom de l'employé"],
  ['method', 'Mode de paiement'],
  ['provider', 'Banque ou opérateur'],
  ['account', 'Compte / numéro'],
  ['holder_name', 'Titulaire'],
  ['net', 'Net à payer'],
  ['currency', 'Devise'],
  ['reference', 'Référence'],
  ['period', 'Période'],
  ['period_end', 'Fin de période'],
  ['row_number', 'N° de ligne'],
  ['literal:', 'Valeur fixe…'],
] as const
const DELIMS: [string, string][] = [
  [',', 'Virgule'],
  [';', 'Point-virgule'],
  ['\t', 'Tabulation'],
  ['|', 'Barre verticale'],
]
const KINDS: [string, string][] = [
  ['generic', 'Générique'],
  ['bank', 'Banque'],
  ['mobile_money', 'Mobile money'],
]
const METHODS: [string, string][] = [
  ['bank', 'Virement bancaire'],
  ['mobile_money', 'Mobile money'],
  ['cash', 'Espèces'],
]
const IMPORT_FIELDS: [string, string][] = [
  ['matricule', 'Matricule'],
  ['method', 'Mode'],
  ['provider', 'Banque ou opérateur'],
  ['account', 'Compte'],
  ['holder_name', 'Titulaire'],
]

interface Col {
  header: string
  source: string
  literal: string
}

function ExportForm({ onDone }: { onDone: () => void }) {
  const [name, setName] = useState('')
  const [kind, setKind] = useState('generic')
  const [prov, setProv] = useState('')
  const [delimiter, setDelimiter] = useState(';')
  const [decSep, setDecSep] = useState('.')
  const [decimals, setDecimals] = useState(2)
  const [bom, setBom] = useState(true)
  const [crlf, setCrlf] = useState(false)
  const [header, setHeader] = useState(true)
  const [only, setOnly] = useState<string[]>([])
  const [filename, setFilename] = useState('paiements-{period}.csv')
  const [cols, setCols] = useState<Col[]>([
    { header: 'Matricule', source: 'matricule', literal: '' },
    { header: 'Compte', source: 'account', literal: '' },
    { header: 'Montant', source: 'net', literal: '' },
  ])
  const create = useMutation({
    mutationFn: () =>
      api.post('/payment-templates', {
        name,
        direction: 'export',
        provider_kind: kind,
        provider_name: prov || null,
        config: {
          delimiter,
          header,
          decimal_separator: decSep,
          amount_decimals: decimals,
          bom,
          crlf,
          only_methods: only,
          filename,
          columns: cols.map((c) => ({
            header: c.header,
            source: c.source === 'literal:' ? `literal:${c.literal}` : c.source,
          })),
        },
      }),
    onSuccess: () => {
      setName('')
      onDone()
    },
  })
  const setCol = (i: number, p: Partial<Col>) => setCols(cols.map((c, j) => (j === i ? { ...c, ...p } : c)))
  return (
    <Card title="Nouveau modèle d'export">
      <form
        onSubmit={(e) => {
          e.preventDefault()
          create.mutate()
        }}
        className="space-y-4"
      >
        {create.isError && <ErrorBox error={create.error} />}
        <div className="grid gap-3 sm:grid-cols-3">
          <Field label="Nom du modèle">{(i) => <Input id={i} required value={name} onChange={(e) => setName(e.target.value)} />}</Field>
          <Field label="Type">
            {(i) => (
              <Select id={i} value={kind} onChange={(e) => setKind(e.target.value)}>
                {KINDS.map(([v, l]) => (
                  <option key={v} value={v}>{l}</option>
                ))}
              </Select>
            )}
          </Field>
          <Field label="Établissement / opérateur">
            {(i) => <Input id={i} value={prov} onChange={(e) => setProv(e.target.value)} />}
          </Field>
          <Field label="Séparateur">
            {(i) => (
              <Select id={i} value={delimiter} onChange={(e) => setDelimiter(e.target.value)}>
                {DELIMS.map(([v, l]) => (
                  <option key={v} value={v}>{l}</option>
                ))}
              </Select>
            )}
          </Field>
          <Field label="Séparateur décimal">
            {(i) => (
              <Select id={i} value={decSep} onChange={(e) => setDecSep(e.target.value)}>
                <option value=".">Point</option>
                <option value=",">Virgule</option>
              </Select>
            )}
          </Field>
          <Field label="Décimales (0 à 4)">
            {(i) => (
              <Input id={i} type="number" min={0} max={4} value={decimals} onChange={(e) => setDecimals(Number(e.target.value))} />
            )}
          </Field>
          <Field label="Nom du fichier ({period}, {template})">
            {(i) => <Input id={i} value={filename} onChange={(e) => setFilename(e.target.value)} />}
          </Field>
        </div>
        <div className="flex flex-wrap gap-4 text-sm">
          {(
            [
              ['Ligne d’en-tête', header, setHeader],
              ['BOM UTF-8 (Excel)', bom, setBom],
              ['Fins de ligne CRLF', crlf, setCrlf],
            ] as const
          ).map(([l, v, set]) => (
            <label key={l} className="flex items-center gap-2">
              <input type="checkbox" checked={v} onChange={(e) => set(e.target.checked)} /> {l}
            </label>
          ))}
        </div>
        <fieldset className="text-sm">
          <legend className="mb-1 font-medium">Modes exportés (aucun coché = tous)</legend>
          <div className="flex flex-wrap gap-4">
            {METHODS.map(([v, l]) => (
              <label key={v} className="flex items-center gap-2">
                <input
                  type="checkbox"
                  checked={only.includes(v)}
                  onChange={(e) => setOnly(e.target.checked ? [...only, v] : only.filter((x) => x !== v))}
                />{' '}
                {l}
              </label>
            ))}
          </div>
        </fieldset>
        <div className="space-y-2">
          <p className="text-sm font-medium">Colonnes du fichier</p>
          {cols.map((c, i) => (
            <div key={i} className="grid items-end gap-2 sm:grid-cols-[1fr_1fr_1fr_auto]">
              <Input aria-label={`En-tête colonne ${i + 1}`} placeholder="En-tête" value={c.header} onChange={(e) => setCol(i, { header: e.target.value })} />
              <Select aria-label={`Source colonne ${i + 1}`} value={c.source} onChange={(e) => setCol(i, { source: e.target.value })}>
                {SOURCES.map(([v, l]) => (
                  <option key={v} value={v}>{l}</option>
                ))}
              </Select>
              {c.source === 'literal:' ? (
                <Input aria-label={`Valeur fixe ${i + 1}`} placeholder="Valeur" value={c.literal} onChange={(e) => setCol(i, { literal: e.target.value })} />
              ) : (
                <span />
              )}
              <Button type="button" variant="ghost" onClick={() => setCols(cols.filter((_, j) => j !== i))} disabled={cols.length <= 1}>
                Retirer
              </Button>
            </div>
          ))}
          <Button type="button" variant="secondary" onClick={() => setCols([...cols, { header: '', source: 'matricule', literal: '' }])}>
            Ajouter une colonne
          </Button>
        </div>
        <Button type="submit" loading={create.isPending}>Créer le modèle</Button>
      </form>
    </Card>
  )
}

function ImportForm({ onDone }: { onDone: () => void }) {
  const [name, setName] = useState('')
  const [kind, setKind] = useState('generic')
  const [prov, setProv] = useState('')
  const [delimiter, setDelimiter] = useState(';')
  const [hasHeader, setHasHeader] = useState(true)
  const [map, setMap] = useState<Record<string, string>>({ matricule: 'Matricule', account: 'Compte', method: 'Mode', provider: 'Banque' })
  const [methodMap, setMethodMap] = useState('')
  const [defMethod, setDefMethod] = useState('')
  const [defProv, setDefProv] = useState('')
  const create = useMutation({
    mutationFn: () => {
      const columns: Record<string, string | number> = {}
      for (const [k, v] of Object.entries(map)) {
        const t = v.trim()
        if (t) columns[k] = /^\d+$/.test(t) ? Number(t) : t
      }
      const method_map: Record<string, string> = {}
      for (const line of methodMap.split('\n')) {
        const [a, b] = line.split('=').map((x) => x.trim())
        if (a && b) method_map[a] = b
      }
      return api.post('/payment-templates', {
        name,
        direction: 'import',
        provider_kind: kind,
        provider_name: prov || null,
        config: {
          delimiter,
          has_header: hasHeader,
          columns,
          method_map,
          default_method: defMethod || null,
          default_provider: defProv || null,
        },
      })
    },
    onSuccess: () => {
      setName('')
      onDone()
    },
  })
  return (
    <Card title="Nouveau modèle d'import">
      <form
        onSubmit={(e) => {
          e.preventDefault()
          create.mutate()
        }}
        className="space-y-4"
      >
        {create.isError && <ErrorBox error={create.error} />}
        <div className="grid gap-3 sm:grid-cols-3">
          <Field label="Nom du modèle">{(i) => <Input id={i} required value={name} onChange={(e) => setName(e.target.value)} />}</Field>
          <Field label="Type">
            {(i) => (
              <Select id={i} value={kind} onChange={(e) => setKind(e.target.value)}>
                {KINDS.map(([v, l]) => (
                  <option key={v} value={v}>{l}</option>
                ))}
              </Select>
            )}
          </Field>
          <Field label="Établissement / opérateur">
            {(i) => <Input id={i} value={prov} onChange={(e) => setProv(e.target.value)} />}
          </Field>
          <Field label="Séparateur">
            {(i) => (
              <Select id={i} value={delimiter} onChange={(e) => setDelimiter(e.target.value)}>
                {DELIMS.map(([v, l]) => (
                  <option key={v} value={v}>{l}</option>
                ))}
              </Select>
            )}
          </Field>
          <label className="flex items-center gap-2 pt-6 text-sm">
            <input type="checkbox" checked={hasHeader} onChange={(e) => setHasHeader(e.target.checked)} /> Le fichier a une ligne d’en-tête
          </label>
        </div>
        <div>
          <p className="mb-1 text-sm font-medium">
            Colonnes du fichier (nom d’en-tête, ou position à partir de 1 sans en-tête)
          </p>
          <div className="grid gap-3 sm:grid-cols-3">
            {IMPORT_FIELDS.map(([k, l]) => (
              <Field key={k} label={l}>
                {(i) => <Input id={i} value={map[k] ?? ''} onChange={(e) => setMap({ ...map, [k]: e.target.value })} />}
              </Field>
            ))}
          </div>
        </div>
        <div className="grid gap-3 sm:grid-cols-3">
          <Field label="Mode par défaut">
            {(i) => (
              <Select id={i} value={defMethod} onChange={(e) => setDefMethod(e.target.value)}>
                <option value="">Aucun</option>
                {METHODS.map(([v, l]) => (
                  <option key={v} value={v}>{l}</option>
                ))}
              </Select>
            )}
          </Field>
          <Field label="Banque / opérateur par défaut">
            {(i) => <Input id={i} value={defProv} onChange={(e) => setDefProv(e.target.value)} />}
          </Field>
          <Field label="Correspondance des modes (libellé = bank | mobile_money | cash, un par ligne)">
            {(i) => (
              <textarea id={i} rows={3} className="w-full rounded-lg border border-slate-300 p-2 text-sm dark:border-slate-700 dark:bg-slate-900" value={methodMap} onChange={(e) => setMethodMap(e.target.value)} />
            )}
          </Field>
        </div>
        <Button type="submit" loading={create.isPending}>Créer le modèle</Button>
      </form>
    </Card>
  )
}

interface ImportResult {
  dry_run: boolean
  imported: number
  errors: { line: number; message: string }[]
  preview: { line: number; matricule: string; method: string; provider: string; account_masked: string | null }[]
}

function ImportPanel({ templates }: { templates: PaymentTemplate[] }) {
  const imports = templates.filter((t) => t.direction === 'import' && !t.archived_at)
  const [tid, setTid] = useState('')
  const [csv, setCsv] = useState('')
  const [from, setFrom] = useState(new Date().toISOString().slice(0, 10))
  const run = useMutation({
    mutationFn: (dry: boolean) =>
      api.post<ImportResult>('/payment-details/import', {
        template_id: tid || imports[0]?.id,
        csv,
        effective_from: from,
        dry_run: dry,
      }),
  })
  if (imports.length === 0) return null
  const r = run.data
  return (
    <Card title="Importer des coordonnées de paiement">
      <p className="mb-3 text-sm text-slate-600 dark:text-slate-300">
        Tout ou rien : une seule ligne en erreur annule l'import. Commencez par une simulation.
      </p>
      <div className="grid gap-3 sm:grid-cols-3">
        <Field label="Modèle d'import">
          {(i) => (
            <Select id={i} value={tid || imports[0]?.id} onChange={(e) => setTid(e.target.value)}>
              {imports.map((t) => (
                <option key={t.id} value={t.id}>{t.name} v{t.version}</option>
              ))}
            </Select>
          )}
        </Field>
        <Field label="Date d'effet">
          {(i) => <Input id={i} type="date" value={from} onChange={(e) => setFrom(e.target.value)} />}
        </Field>
        <Field label="Fichier CSV">
          {(i) => (
            <input
              id={i}
              type="file"
              accept=".csv,text/csv,text/plain"
              onChange={async (e) => setCsv((await e.target.files?.[0]?.text()) ?? '')}
            />
          )}
        </Field>
      </div>
      <div className="mt-3 flex gap-2">
        <Button variant="secondary" disabled={!csv} loading={run.isPending} onClick={() => run.mutate(true)}>
          Simuler
        </Button>
        <Button disabled={!csv} loading={run.isPending} onClick={() => run.mutate(false)}>
          Importer
        </Button>
      </div>
      {run.isError && <div className="mt-3"><ErrorBox error={run.error} /></div>}
      {r && (
        <div className="mt-4 space-y-2 text-sm" role="status">
          {r.errors.length > 0 ? (
            <ul className="list-disc rounded-lg bg-rose-50 p-3 pl-6 text-rose-900 dark:bg-rose-950 dark:text-rose-200">
              {r.errors.map((e, i) => (
                <li key={i}>Ligne {e.line} : {e.message}</li>
              ))}
            </ul>
          ) : (
            <p className="font-medium">
              {r.dry_run ? `Simulation : ${r.preview.length} ligne(s) valide(s), rien n'a été enregistré.` : `${r.imported} coordonnée(s) importée(s).`}
            </p>
          )}
          {r.preview.length > 0 && (
            <Table head={['Ligne', 'Matricule', 'Mode', 'Banque / opérateur', 'Compte']}>
              {r.preview.slice(0, 20).map((p) => (
                <tr key={p.line}>
                  <Td>{p.line}</Td>
                  <Td className="font-mono text-xs">{p.matricule}</Td>
                  <Td>{p.method}</Td>
                  <Td>{p.provider}</Td>
                  <Td className="font-mono text-xs">{p.account_masked ?? '—'}</Td>
                </tr>
              ))}
            </Table>
          )}
        </div>
      )}
    </Card>
  )
}

export default function PaymentTemplatesPage() {
  const { me, can } = useAuth()
  const qc = useQueryClient()
  const manage = can('compensation_manage')
  const q = useQuery({
    queryKey: ['payment-templates', me?.active_tenant_id],
    queryFn: () => api.get<PaymentTemplate[]>('/payment-templates?include_archived=true'),
  })
  const refresh = () => qc.invalidateQueries({ queryKey: ['payment-templates'] })
  const archive = useMutation({
    mutationFn: (id: string) => api.post(`/payment-templates/${id}/archive`),
    onSuccess: refresh,
  })
  return (
    <>
      <PageHeader
        title="Modèles de paiement"
        subtitle="Formats d'import et d'export personnalisés par banque ou opérateur Mobile Money"
      />
      <div className="space-y-6">
        <Card title="Modèles">
          <p className="mb-3 text-sm text-slate-600 dark:text-slate-300">
            MySuite n'impose aucun format bancaire : chaque modèle est défini par votre établissement. Un modèle est
            versionné et immuable ; pour le modifier, créez-en une nouvelle version (même nom).
          </p>
          {archive.isError && <ErrorBox error={archive.error} />}
          {q.isLoading ? (
            <Skeleton rows={3} />
          ) : q.isError ? (
            <ErrorBox error={q.error} />
          ) : q.data!.length === 0 ? (
            <EmptyState title="Aucun modèle" hint="Sans modèle, l'export utilise le CSV générique par défaut." />
          ) : (
            <Table head={['Nom', 'Version', 'Sens', 'Type', 'Établissement', 'Statut', '']}>
              {q.data!.map((t) => (
                <tr key={t.id}>
                  <Td>{t.name}</Td>
                  <Td>v{t.version}</Td>
                  <Td>{t.direction === 'export' ? 'Export' : 'Import'}</Td>
                  <Td>{KINDS.find(([k]) => k === t.provider_kind)?.[1]}</Td>
                  <Td>{t.provider_name ?? '—'}</Td>
                  <Td>{t.archived_at ? <Badge tone="slate">Archivé</Badge> : <Badge tone="green">Actif</Badge>}</Td>
                  <Td className="text-right">
                    {manage && !t.archived_at && (
                      <Button variant="ghost" onClick={() => archive.mutate(t.id)}>Archiver</Button>
                    )}
                  </Td>
                </tr>
              ))}
            </Table>
          )}
        </Card>
        {manage && q.data && <ImportPanel templates={q.data} />}
        {manage && <ExportForm onDone={refresh} />}
        {manage && <ImportForm onDone={refresh} />}
      </div>
    </>
  )
}
