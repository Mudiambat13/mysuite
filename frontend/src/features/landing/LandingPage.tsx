import { useState } from 'react'
import {
  ArrowRight,
  ArrowUpRight,
  BarChart3,
  Building2,
  Calculator,
  CalendarDays,
  Check,
  Clock3,
  FileCheck2,
  FileText,
  KeyRound,
  LockKeyhole,
  Menu,
  ScrollText,
  ShieldCheck,
  UsersRound,
  X,
  type LucideIcon,
} from 'lucide-react'
import { Link } from 'react-router-dom'
import ThemeSwitch from '../../components/ThemeSwitch'

const NAVIGATION = [
  { label: 'Présentation', href: '#presentation' },
  { label: 'Modules', href: '#modules' },
  { label: 'Sécurité', href: '#securite' },
  { label: 'À propos', href: '#apropos' },
]

const MODULES: { title: string; text: string; icon: LucideIcon }[] = [
  {
    title: 'Dossiers employés',
    text: 'Centralisez les fiches, les coordonnées, les pièces et l’historique professionnel de vos collaborateurs.',
    icon: UsersRound,
  },
  {
    title: 'Contrats et documents',
    text: 'Suivez les contrats, leurs échéances et les documents RH dans un espace organisé.',
    icon: FileText,
  },
  {
    title: 'Congés et absences',
    text: 'Recevez les demandes, suivez les soldes et organisez les approbations.',
    icon: CalendarDays,
  },
  {
    title: 'Pointage et présence',
    text: 'Consultez les pointages, gérez les corrections motivées et suivez les présences.',
    icon: Clock3,
  },
  {
    title: 'Paie configurable',
    text: 'Préparez des simulations avec des règles versionnées, saisies et approuvées par votre société.',
    icon: Calculator,
  },
  {
    title: 'Rapports et statistiques',
    text: 'Explorez les indicateurs RH disponibles et exportez vos rapports en CSV.',
    icon: BarChart3,
  },
]

const GUARANTEES: { title: string; text: string; icon: LucideIcon }[] = [
  {
    title: 'Règles versionnées',
    text: 'Les règles de paie sont datées, sourcées et approuvées avant toute utilisation.',
    icon: FileCheck2,
  },
  {
    title: 'Bulletins immuables',
    text: 'Après validation, un bulletin ne se réécrit pas : une correction passe par une régularisation.',
    icon: LockKeyhole,
  },
  {
    title: 'Données isolées',
    text: 'Chaque société accède à ses propres données, avec une isolation appliquée côté serveur.',
    icon: Building2,
  },
  {
    title: 'Authentification sécurisée',
    text: 'Sessions révocables, protection contre les tentatives répétées et MFA configurable.',
    icon: KeyRound,
  },
  {
    title: 'Journal d’audit',
    text: 'Les opérations sensibles sont conservées dans un journal en ajout seul.',
    icon: ScrollText,
  },
  {
    title: 'Échanges maîtrisés',
    text: 'Adaptez les modèles d’import et d’export aux formats de votre banque ou opérateur Mobile Money.',
    icon: ShieldCheck,
  },
]

const BENEFITS = [
  'Les informations RH sont réunies dans un espace partagé.',
  'Les contrats, absences et présences sont plus faciles à suivre.',
  'Les actions importantes restent traçables.',
  'Les règles de paie sont paramétrées par votre société.',
  'Les besoins des entreprises congolaises sont pris en compte.',
  'Plusieurs sociétés peuvent être gérées sur une même instance.',
]

const SCREENSHOTS = [
  {
    id: 'apercu-tableau',
    title: 'Tableau de bord',
    description: 'Une vue d’ensemble de l’activité RH.',
    src: '/marketing/tableau-de-bord.png',
    alt: 'Capture réelle du tableau de bord MySuite en mode démonstration.',
  },
  {
    id: 'apercu-employes',
    title: 'Dossiers employés',
    description: 'La liste des collaborateurs et leurs informations.',
    src: '/marketing/employes.png',
    alt: 'Capture réelle de la liste des employés dans MySuite.',
  },
  {
    id: 'apercu-conges',
    title: 'Congés et absences',
    description: 'Demandes, soldes et approbations.',
    src: '/marketing/conges.png',
    alt: 'Capture réelle de l’écran de gestion des congés dans MySuite.',
  },
  {
    id: 'apercu-paie',
    title: 'Interface de paie',
    description: 'Périodes, calculs et règles de paie.',
    src: '/marketing/paie.png',
    alt: 'Capture réelle de l’interface de paie MySuite en simulation.',
  },
]

function Logo() {
  return (
    <span className="landing-logo">
      <span className="landing-logo-mark" aria-hidden="true">
        M
      </span>
      <span>MySuite</span>
    </span>
  )
}

export default function LandingPage() {
  const [menuOpen, setMenuOpen] = useState(false)
  const closeMenu = () => setMenuOpen(false)

  return (
    <div className="landing-page">
      <a className="landing-skip-link" href="#contenu">
        Aller au contenu
      </a>

      <header className="landing-header">
        <div className="landing-container landing-header-inner">
          <Link to="/" className="landing-brand" aria-label="MySuite, accueil" onClick={closeMenu}>
            <Logo />
          </Link>

          <nav
            id="navigation-principale"
            aria-label="Navigation principale"
            className={`landing-navigation${menuOpen ? ' is-open' : ''}`}
          >
            {NAVIGATION.map((item) => (
              <a key={item.href} href={item.href} className="landing-nav-link" onClick={closeMenu}>
                {item.label}
              </a>
            ))}
            <a href="#modules" className="landing-nav-discover" onClick={closeMenu}>
              Découvrir MySuite <ArrowUpRight size={16} aria-hidden="true" />
            </a>
            <ThemeSwitch className="landing-theme-switch" />
            <Link to="/login" className="landing-button landing-button-primary landing-login" onClick={closeMenu}>
              Se connecter
            </Link>
          </nav>

          <button
            type="button"
            className="landing-menu-toggle"
            aria-label={menuOpen ? 'Fermer le menu' : 'Ouvrir le menu'}
            aria-expanded={menuOpen}
            aria-controls="navigation-principale"
            onClick={() => setMenuOpen((open) => !open)}
          >
            {menuOpen ? <X size={22} aria-hidden="true" /> : <Menu size={22} aria-hidden="true" />}
          </button>
        </div>
      </header>

      <main id="contenu">
        <section id="presentation" className="landing-hero landing-container">
          <div className="landing-hero-copy">
            <p className="landing-eyebrow">
              <span className="landing-eyebrow-mark" aria-hidden="true" />
              Gestion RH et paie pour les entreprises
            </p>
            <h1>La gestion RH et la paie, enfin réunies dans une seule plateforme.</h1>
            <p className="landing-hero-description">
              Gérez vos collaborateurs, contrats, congés, présences et paie dans un environnement sécurisé, conçu pour
              les réalités des entreprises congolaises.
            </p>
            <div className="landing-hero-actions">
              <a href="#modules" className="landing-button landing-button-primary">
                Découvrir les fonctionnalités <ArrowRight size={18} aria-hidden="true" />
              </a>
              <Link to="/login" className="landing-button landing-button-secondary">
                Accéder à mon espace
              </Link>
            </div>
            <ul className="landing-hero-points" aria-label="Points forts de MySuite">
              <li>
                <Check size={16} aria-hidden="true" /> Multi-entreprises
              </li>
              <li>
                <Check size={16} aria-hidden="true" /> Règles maîtrisées par votre société
              </li>
            </ul>
          </div>

          <div className="landing-hero-visual">
            <div className="landing-hero-orb landing-hero-orb-one" aria-hidden="true" />
            <div className="landing-hero-orb landing-hero-orb-two" aria-hidden="true" />
            <div className="landing-browser-frame">
              <div className="landing-browser-bar">
                <span className="landing-browser-dots" aria-hidden="true">
                  <i />
                  <i />
                  <i />
                </span>
                <span>MySuite · Tableau de bord</span>
                <span className="landing-browser-label">Aperçu produit</span>
              </div>
              <img
                src="/marketing/tableau-de-bord.png"
                alt="Capture réelle du tableau de bord MySuite affichant la navigation, l’effectif, les absences et les graphiques."
                className="landing-hero-image"
                fetchPriority="high"
              />
            </div>
            <p className="landing-visual-caption">
              <span className="landing-caption-icon">
                <ShieldCheck size={17} aria-hidden="true" />
              </span>
              Une vue claire sur toute votre activité RH
            </p>
          </div>
        </section>

        <section id="modules" className="landing-section landing-section-soft">
          <div className="landing-container">
            <div className="landing-section-heading">
              <p className="landing-kicker">Une suite, plusieurs besoins</p>
              <h2>Tout votre département RH dans un seul espace.</h2>
              <p className="landing-muted">
                Des dossiers du personnel à la paie, les outils essentiels restent accessibles dans la même plateforme.
              </p>
            </div>
            <div className="landing-module-grid">
              {MODULES.map(({ title, text, icon: Icon }) => (
                <article key={title} className="landing-card landing-module-card">
                  <span className="landing-icon-tile">
                    <Icon size={21} strokeWidth={1.8} aria-hidden="true" />
                  </span>
                  <h3>{title}</h3>
                  <p>{text}</p>
                  <a href="#apercu" className="landing-card-link">
                    Voir un aperçu <ArrowRight size={16} aria-hidden="true" />
                  </a>
                </article>
              ))}
            </div>
          </div>
        </section>

        <section id="apercu" className="landing-section landing-container">
          <div className="landing-section-heading landing-section-heading-centered">
            <p className="landing-kicker">MySuite en situation réelle</p>
            <h2>Une interface claire, pensée pour le quotidien.</h2>
            <p className="landing-muted">
              Découvrez de vraies captures de l’application, sans écran reconstitué.
            </p>
          </div>
          <div className="landing-screenshot-grid">
            {SCREENSHOTS.map((screenshot) => (
              <figure key={screenshot.id} id={screenshot.id} className="landing-screenshot-card">
                <div className="landing-screenshot-image">
                  <img src={screenshot.src} alt={screenshot.alt} loading="lazy" decoding="async" />
                </div>
                <figcaption>
                  <span>
                    <strong>{screenshot.title}</strong>
                    <span className="landing-muted">{screenshot.description}</span>
                  </span>
                  <ArrowUpRight size={18} aria-hidden="true" />
                </figcaption>
              </figure>
            ))}
          </div>
          <p className="landing-screenshot-note">
            Captures de la version de démonstration ; les données affichées sont fictives.
          </p>
        </section>

        <section id="securite" className="landing-section landing-security-section">
          <div className="landing-container">
            <div className="landing-security-heading">
              <div>
                <p className="landing-kicker landing-kicker-light">Sécurité et fiabilité</p>
                <h2>Une paie fiable doit être vérifiable.</h2>
              </div>
              <p>
                Chaque étape importante est conçue pour rester compréhensible, contrôlable et liée à votre organisation.
              </p>
            </div>
            <div className="landing-guarantee-grid">
              {GUARANTEES.map(({ title, text, icon: Icon }) => (
                <article key={title} className="landing-guarantee">
                  <Icon size={22} strokeWidth={1.8} aria-hidden="true" />
                  <h3>{title}</h3>
                  <p>{text}</p>
                </article>
              ))}
            </div>
          </div>
        </section>

        <section id="apropos" className="landing-section landing-container">
          <div className="landing-benefits-panel">
            <div className="landing-benefits-intro">
              <p className="landing-kicker">À propos de MySuite</p>
              <h2>Pourquoi choisir MySuite&nbsp;?</h2>
              <p className="landing-muted">
                Une plateforme cohérente pour organiser la gestion des équipes et garder la maîtrise des règles de paie.
              </p>
              <span className="landing-benefits-mark" aria-hidden="true">
                <Building2 size={28} />
              </span>
            </div>
            <ul className="landing-benefits-list">
              {BENEFITS.map((benefit) => (
                <li key={benefit}>
                  <span>
                    <Check size={15} aria-hidden="true" />
                  </span>
                  {benefit}
                </li>
              ))}
            </ul>
          </div>
        </section>

        <section className="landing-container landing-cta-section">
          <div className="landing-cta-panel">
            <span className="landing-cta-icon" aria-hidden="true">
              <UsersRound size={24} />
            </span>
            <div>
              <p className="landing-kicker landing-kicker-light">MySuite vous accompagne</p>
              <h2>Prêt à moderniser votre gestion RH&nbsp;?</h2>
              <p>Connectez-vous à votre espace MySuite et simplifiez la gestion quotidienne de vos équipes.</p>
            </div>
            <Link to="/login" className="landing-button landing-button-on-blue">
              Accéder à mon espace <ArrowRight size={18} aria-hidden="true" />
            </Link>
          </div>
        </section>
      </main>

      <footer className="landing-footer">
        <div className="landing-container">
          <div className="landing-footer-main">
            <div className="landing-footer-about">
              <Link to="/" className="landing-brand" aria-label="MySuite, accueil">
                <Logo />
              </Link>
              <p>
                La plateforme RH et paie conçue pour accompagner les entreprises congolaises dans la gestion de leurs
                équipes.
              </p>
            </div>
            <div className="landing-footer-column">
              <h2>Navigation</h2>
              {NAVIGATION.map((item) => (
                <a key={item.href} href={item.href}>
                  {item.label}
                </a>
              ))}
            </div>
            <div className="landing-footer-column">
              <h2>Modules</h2>
              <a href="#modules">Employés et contrats</a>
              <a href="#modules">Congés et présence</a>
              <a href="#modules">Paie et rapports</a>
            </div>
            <div className="landing-footer-column">
              <h2>Espace sécurisé</h2>
              <a href="#securite">Sécurité</a>
              <Link to="/login">Se connecter</Link>
            </div>
          </div>
          <div className="landing-footer-bottom">
            <span>© {new Date().getFullYear()} MySuite. Tous droits réservés.</span>
            <span>Conçu pour simplifier la gestion RH et la paie.</span>
          </div>
        </div>
      </footer>
    </div>
  )
}
