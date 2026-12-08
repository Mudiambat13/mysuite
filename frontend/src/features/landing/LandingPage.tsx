import { Link } from 'react-router-dom'
import ThemeSwitch from '../../components/ThemeSwitch'

const MODULES: { title: string; text: string }[] = [
  {
    title: 'Dossiers employés',
    text: 'Fiches, organisation, pièces justificatives et coordonnées de paiement, avec historique et droits par rôle.',
  },
  {
    title: 'Contrats',
    text: 'Types, échéances, alertes de fin de contrat et génération de contrats PDF à partir de modèles personnalisés.',
  },
  {
    title: 'Congés et absences',
    text: 'Demandes, validation par le manager, soldes et calendrier des équipes.',
  },
  {
    title: 'Pointage',
    text: 'Pointage web ou par terminal, corrections tracées, synthèse mensuelle et export.',
  },
  {
    title: 'Paie paramétrable',
    text: 'Moteur déterministe : cotisations, impôt, SMIG, rappels de salaire, conversion de devise, bulletins et ordres de paiement.',
  },
  {
    title: 'Rapports',
    text: 'Effectifs, mouvements, absences et coût de la paie, exportables en CSV.',
  },
]

const GUARANTEES: { title: string; text: string }[] = [
  {
    title: 'Règles de paie versionnées',
    text: 'Aucun taux n’est codé en dur : chaque jeu de règles est daté, sourcé et approuvé par une deuxième personne avant d’être utilisé.',
  },
  {
    title: 'Bulletins immuables',
    text: 'Une paie validée ne se modifie plus. Toute correction passe par une régularisation tracée, jamais par une réécriture.',
  },
  {
    title: 'Isolation entre sociétés',
    text: 'Chaque entreprise ne voit que ses données, garanti côté serveur et vérifié par des tests automatisés.',
  },
  {
    title: 'Accès sécurisé',
    text: 'Authentification à deux facteurs (obligatoire si la société le décide), sessions révocables, verrouillage et limitation des tentatives.',
  },
  {
    title: 'Journal d’audit',
    text: 'Chaque action sensible est enregistrée dans un journal en ajout seul : qui, quoi, quand.',
  },
  {
    title: 'Import et export à votre format',
    text: 'Modèles d’import et d’export personnalisables par banque ou opérateur Mobile Money, sans format imposé.',
  },
]

function Logo() {
  return (
    <span className="flex items-center gap-2 text-lg font-semibold tracking-tight">
      <span className="flex h-8 w-8 items-center justify-center rounded-lg bg-brand-600 text-base font-bold text-white">
        M
      </span>
      MySuite
    </span>
  )
}

export default function LandingPage() {
  return (
    <div className="min-h-screen">
      <header className="mx-auto flex max-w-6xl items-center justify-between px-4 py-4 sm:px-6">
        <Logo />
        <nav aria-label="Navigation principale" className="flex items-center gap-3">
          <a href="#modules" className="hidden text-sm text-slate-600 hover:underline sm:inline dark:text-slate-300">
            Modules
          </a>
          <a href="#garanties" className="hidden text-sm text-slate-600 hover:underline sm:inline dark:text-slate-300">
            Garanties
          </a>
          <ThemeSwitch />
          <Link
            to="/login"
            className="rounded-lg bg-brand-600 px-4 py-2 text-sm font-medium text-white hover:bg-brand-700 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-brand-600"
          >
            Se connecter
          </Link>
        </nav>
      </header>

      <main>
        <section className="mx-auto max-w-6xl px-4 pb-16 pt-12 sm:px-6 sm:pt-20">
          <p className="mb-3 text-sm font-medium text-brand-600">Gestion des ressources humaines et de la paie</p>
          <h1 className="max-w-3xl text-4xl font-semibold tracking-tight sm:text-5xl">
            Une seule suite pour vos équipes, vos contrats et votre paie.
          </h1>
          <p className="mt-5 max-w-2xl text-lg text-slate-600 dark:text-slate-300">
            MySuite réunit dossiers du personnel, congés, pointage et paie dans un outil pensé pour les entreprises
            congolaises : paramétrable, traçable et sécurisé.
          </p>
          <div className="mt-8 flex flex-wrap gap-3">
            <Link
              to="/login"
              className="rounded-lg bg-brand-600 px-5 py-2.5 text-sm font-medium text-white hover:bg-brand-700"
            >
              Accéder à mon espace
            </Link>
            <a
              href="#modules"
              className="rounded-lg border border-slate-300 px-5 py-2.5 text-sm font-medium hover:bg-slate-50 dark:border-slate-700 dark:hover:bg-slate-800"
            >
              Découvrir les modules
            </a>
          </div>
        </section>

        <section id="modules" className="border-y border-slate-200 bg-slate-50 py-16 dark:border-slate-800 dark:bg-slate-900/50">
          <div className="mx-auto max-w-6xl px-4 sm:px-6">
            <h2 className="text-2xl font-semibold tracking-tight">Tout ce qu’il faut pour gérer le personnel</h2>
            <ul className="mt-8 grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
              {MODULES.map((m) => (
                <li
                  key={m.title}
                  className="rounded-xl border border-slate-200 bg-white p-5 dark:border-slate-800 dark:bg-slate-900"
                >
                  <h3 className="font-medium">{m.title}</h3>
                  <p className="mt-2 text-sm text-slate-600 dark:text-slate-300">{m.text}</p>
                </li>
              ))}
            </ul>
          </div>
        </section>

        <section id="garanties" className="mx-auto max-w-6xl px-4 py-16 sm:px-6">
          <h2 className="text-2xl font-semibold tracking-tight">Conçu pour être vérifiable</h2>
          <p className="mt-2 max-w-2xl text-slate-600 dark:text-slate-300">
            Une paie doit pouvoir être expliquée et contrôlée. MySuite garde la trace de chaque règle et de chaque
            décision.
          </p>
          <ul className="mt-8 grid gap-x-8 gap-y-6 sm:grid-cols-2 lg:grid-cols-3">
            {GUARANTEES.map((g) => (
              <li key={g.title}>
                <h3 className="font-medium">{g.title}</h3>
                <p className="mt-1 text-sm text-slate-600 dark:text-slate-300">{g.text}</p>
              </li>
            ))}
          </ul>
        </section>

        <section className="mx-auto max-w-6xl px-4 pb-20 sm:px-6">
          <div className="rounded-2xl bg-brand-600 px-6 py-10 text-white sm:px-10">
            <h2 className="text-2xl font-semibold tracking-tight">Prêt à vous connecter ?</h2>
            <p className="mt-2 max-w-xl text-brand-100">
              Accédez à votre espace avec les identifiants fournis par l’administrateur de votre société.
            </p>
            <Link
              to="/login"
              className="mt-6 inline-block rounded-lg bg-white px-5 py-2.5 text-sm font-medium text-brand-700 hover:bg-brand-50"
            >
              Se connecter
            </Link>
          </div>
        </section>
      </main>

      <footer className="border-t border-slate-200 py-6 text-center text-sm text-slate-500 dark:border-slate-800">
        MySuite — suite RH et paie. Les règles de paie sont configurées et approuvées par chaque société.
      </footer>
    </div>
  )
}
