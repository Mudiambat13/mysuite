// Parcours : présentation → connexion → tableau de bord → déconnexion → retour à la présentation.
const { chromium } = require('playwright')
const path = require('path')
const B = 'http://127.0.0.1:5173', OUT = path.join(__dirname, '..', 'docs', 'screenshots')
const assert = (c, m) => { if (!c) throw new Error('ASSERT ' + m); console.log('ok:', m) }
;(async () => {
  const b = await chromium.launch(), errors = []
  const ctx = await b.newContext({ viewport: { width: 1280, height: 900 }, deviceScaleFactor: 2 })
  const p = await ctx.newPage(); p.on('pageerror', (e) => errors.push(e.message))
  await p.goto(B + '/'); await p.waitForSelector('h1')
  assert((await p.locator('h1').innerText()).includes('Une seule suite'), 'la racine affiche la présentation')
  await p.screenshot({ path: OUT + '/49-presentation.png', fullPage: true })
  await p.getByRole('link', { name: 'Se connecter' }).first().click()
  await p.waitForURL('**/login'); assert(true, 'bouton → page de connexion')
  await p.goto(B + '/employees'); await p.waitForURL('**/login'); assert(true, 'page protégée → connexion')
  await p.getByLabel('Email').fill('rh@demo.test'); await p.getByLabel('Mot de passe').fill('Demo-Passw0rd-2026')
  await p.getByRole('button', { name: /Se connecter/ }).click(); await p.waitForURL(B + '/')
  await p.waitForSelector('text=Tableau de bord'); assert(true, 'connecté : tableau de bord sur /')
  await p.getByRole('button', { name: /Se déconnecter/ }).click()
  await p.waitForSelector('h1:has-text("Une seule suite")'); assert(p.url() === B + '/', 'déconnexion → présentation')
  // mobile
  const m = await b.newContext({ viewport: { width: 375, height: 800 } }); const mp = await m.newPage()
  await mp.goto(B + '/'); await mp.waitForSelector('h1')
  assert(await mp.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), 'pas de défilement horizontal sur mobile')
  assert(errors.length === 0, 'aucune erreur JS : ' + errors.join('|'))
  await b.close()
})().catch((e) => { console.error(e); process.exit(1) })
