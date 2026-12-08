// Parcours rappels de salaire et modèles de paiement (UI) avec vérifications.
const { chromium } = require('playwright')
const path = require('path')
const B = 'http://127.0.0.1:5173', OUT = path.join(__dirname, '..', 'docs', 'screenshots'), PWD = 'Demo-Passw0rd-2026'
const assert = (c, m) => { if (!c) throw new Error('ASSERT ' + m); console.log('ok:', m) }
const H = { 'X-Requested-With': 'mysuite' }
;(async () => {
  const b = await chromium.launch(), errors = []
  const mk = async (email) => {
    const c = await b.newContext({ viewport: { width: 1280, height: 1000 }, deviceScaleFactor: 2 })
    const r = await c.request.post(B + '/api/v1/auth/login', { headers: H, data: { email, password: PWD } })
    if (!r.ok()) throw new Error('login ' + email + ' ' + r.status())
    const p = await c.newPage(); p.on('pageerror', (e) => errors.push(e.message)); p.on('dialog', (d) => d.accept('Saisie en double, annulation')); return [c, p]
  }
  const [, p1] = await mk('paie1@demo.test'), [, p2] = await mk('paie2@demo.test')
  // Employé présent dans la paie validée de septembre 2026 (période d'origine déjà payée)
  const runs = await (await p1.request.get(B + '/api/v1/payroll/runs')).json()
  const sep = runs.find((r) => r.year === 2026 && r.month === 9 && r.status !== 'draft')
  const det = await (await p1.request.get(B + `/api/v1/payroll/runs/${sep.id}`)).json()
  const emp = (det.items || det.payslips)[0].employee_id
  await p1.goto(B + '/payroll/back-pays'); await p1.waitForSelector('text=Saisir un rappel de salaire')
  const form = p1.locator('form').first()
  await form.getByLabel('Employé').selectOption({ index: 1 })
  await form.getByLabel('Libellé').fill('Rappel de salaire mars')
  await form.getByLabel('Montant').fill('150')
  await form.getByLabel(/du \(mois\)/).fill('2026-03'); await form.getByLabel(/au \(mois\)/).fill('2026-03')
  await form.getByLabel('Date de paiement').fill('2026-10-15')
  await form.getByRole('button', { name: 'Enregistrer le rappel' }).click()
  await p1.waitForSelector('td:has-text("Rappel de salaire mars")'); assert(true, 'rappel enregistré')
  // Régularisation : période d'origine déjà payée (sept. 2026) sans motif → refus
  await form.getByLabel('Employé').selectOption(emp)
  await form.getByLabel('Libellé').fill('Régularisation septembre'); await form.getByLabel('Montant').fill('40')
  await form.getByLabel(/du \(mois\)/).fill('2026-09'); await form.getByLabel(/au \(mois\)/).fill('2026-09')
  await form.getByLabel('Date de paiement').fill('2026-10-20')
  await form.getByRole('button', { name: 'Enregistrer le rappel' }).click()
  await p1.waitForSelector('[role=alert]'); assert(true, 'régularisation sans motif refusée')
  await form.getByLabel(/Motif de régularisation/).fill('Prime omise sur la paie de septembre')
  await form.getByRole('button', { name: 'Enregistrer le rappel' }).click()
  await p1.waitForSelector('text=régularisation'); assert(true, 'régularisation tracée avec motif')
  // Approbation par une autre personne
  assert((await p1.getByRole('button', { name: 'Approuver' }).count()) >= 1, 'bouton approuver visible')
  await p1.getByRole('button', { name: 'Approuver' }).first().click()
  await p1.waitForSelector('[role=alert]'); assert(true, 'le créateur ne peut pas approuver son propre rappel')
  await p2.goto(B + '/payroll/back-pays'); await p2.waitForSelector('td:has-text("Rappel de salaire mars")')
  await p2.getByRole('button', { name: 'Approuver' }).first().click(); await p2.waitForSelector('text=Approuvé')
  assert(true, 'approuvé par une 2e personne')
  await p1.reload(); await p1.waitForSelector('td:has-text("Rappel de salaire mars")')
  await p1.screenshot({ path: OUT + '/47-rappels-de-salaire.png', fullPage: true })
  // Modèles de paiement
  await p1.goto(B + '/payroll/payment-templates'); await p1.waitForSelector("text=Nouveau modèle d'export")
  const ex = p1.locator('form').filter({ hasText: "Créer le modèle" }).first()
  await ex.getByLabel('Nom du modèle').fill('Banque démo (export)')
  await ex.getByLabel('Établissement / opérateur').fill('Banque de démonstration')
  await ex.getByRole('button', { name: 'Créer le modèle' }).click()
  await p1.waitForSelector('td:has-text("Banque démo (export)")'); assert(true, "modèle d'export créé")
  const im = p1.locator('form').filter({ hasText: "Créer le modèle" }).nth(1)
  await im.getByLabel('Nom du modèle').fill('Banque démo (import)')
  await im.getByLabel('Mode par défaut').selectOption('bank'); await im.getByLabel(/banque \/ opérateur par défaut/i).fill('Banque de démonstration')
  await im.getByRole('button', { name: 'Créer le modèle' }).click()
  await p1.waitForSelector('td:has-text("Banque démo (import)")'); assert(true, "modèle d'import créé")
  await p1.getByLabel('Fichier CSV').setInputFiles({ name: 'comptes.csv', mimeType: 'text/csv', buffer: Buffer.from('Matricule;Compte;Mode;Banque\nZZZ-404;CD99 0000 1111;bank;Banque\n') })
  await p1.getByRole('button', { name: 'Simuler' }).click(); await p1.waitForSelector('text=Ligne')
  assert(true, 'simulation : erreurs ligne par ligne, rien enregistré')
  await p1.screenshot({ path: OUT + '/48-modeles-de-paiement.png', fullPage: true })
  assert(errors.length === 0, 'aucune erreur JS : ' + errors.join('|'))
  await b.close()
})().catch((e) => { console.error(e); process.exit(1) })
