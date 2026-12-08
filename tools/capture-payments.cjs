// Parcours paiements : coordonnées d'un employé (UI), paie validée (API), ordres de paiement et export CSV (UI).
const { chromium } = require('playwright')
const path = require('path'), fs = require('fs')
const B = 'http://127.0.0.1:5173', OUT = path.join(__dirname, '..', 'docs', 'screenshots'), PWD = 'Demo-Passw0rd-2026'
const assert = (c, m) => { if (!c) throw new Error('ASSERT ' + m); console.log('ok:', m) }
const H = { 'X-Requested-With': 'mysuite' }
;(async () => {
  const b = await chromium.launch(), errors = []
  const mk = async (email) => {
    const c = await b.newContext({ viewport: { width: 1280, height: 1000 }, deviceScaleFactor: 2, acceptDownloads: true })
    const r = await c.request.post(B + '/api/v1/auth/login', { headers: H, data: { email, password: PWD } })
    if (!r.ok()) throw new Error('login ' + email + ' ' + r.status())
    const p = await c.newPage(); p.on('pageerror', (e) => errors.push(e.message)); return [c, p]
  }
  const [hrc, hr] = await mk('rh@demo.test'), [p1c, p1] = await mk('paie1@demo.test'), [p2c] = await mk('paie2@demo.test')
  // Coordonnées via l'interface
  await hr.goto(B + '/employees'); await hr.getByRole('link', { name: /Employée/ }).first().click()
  await hr.getByRole('tab', { name: 'Rémunération' }).click(); await hr.waitForSelector('text=Coordonnées de paiement')
  const card = hr.locator('form:has(select)').filter({ hasText: 'Compte ou numéro' })
  await card.getByLabel('Banque ou opérateur').fill('Banque de démonstration')
  await card.getByLabel('Compte ou numéro').fill('CD12 3456 7890')
  await card.getByLabel('Effectif au').fill('2026-01-01')
  await card.getByRole('button', { name: 'Enregistrer' }).click()
  await hr.waitForSelector('td:text-is("••••7890")'); assert(true, 'compte enregistré et masqué à l\'écran')
  // Paie validée via l'API (jeu de règles issu du modèle, approuvé par une 2e personne)
  const tpl = await (await p1c.request.get(B + '/api/v1/payroll/rule-set-templates')).json()
  const rs = await (await p1c.request.post(B + '/api/v1/payroll/rule-sets', { headers: H, data: { country: 'CD', name: 'Démo paiements', effective_from: '2026-01-01', params: tpl[0].params } })).json()
  const ap = await p2c.request.post(B + `/api/v1/payroll/rule-sets/${rs.id}/approve`, { headers: H, data: { source: 'Jeu de règles de démonstration pour les captures', verified_on: '2026-11-01' } })
  assert(ap.ok(), 'jeu de règles approuvé par une autre personne')
  const period = await (await p1c.request.post(B + '/api/v1/payroll/periods', { headers: H, data: { year: 2026, month: 9 } })).json()
  const run = await (await p1c.request.post(B + '/api/v1/payroll/runs', { headers: H, data: { period_id: period.id, rule_set_id: rs.id } })).json()
  const v = await p1c.request.post(B + `/api/v1/payroll/runs/${run.run.id}/validate`, { headers: H, data: {} })
  assert(v.ok(), 'paie validée')
  await p1.goto(B + `/payroll/runs/${run.run.id}`); await p1.waitForSelector('text=Ordres de paiement')
  await p1.waitForSelector('text=Sans coordonnées de paiement'); assert(true, 'employés sans coordonnées signalés')
  assert((await p1.locator('text=3456').count()) === 0, 'compte jamais affiché en clair')
  await p1.screenshot({ path: OUT + '/46-ordres-de-paiement.png', fullPage: true })
  const [dl] = await Promise.all([p1.waitForEvent('download'), p1.getByRole('link', { name: /Exporter les paiements/ }).click()])
  const csv = fs.readFileSync(await dl.path(), 'utf8')
  assert(csv.includes('CD1234567890') && csv.includes('PAIE-2026-09-'), 'CSV avec compte complet et référence')
  assert(errors.length === 0, 'aucune erreur JS : ' + errors.join('|'))
  await b.close()
})().catch((e) => { console.error(e); process.exit(1) })
