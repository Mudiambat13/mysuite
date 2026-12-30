import { fireEvent, render, screen } from '@testing-library/react'
import { MemoryRouter } from 'react-router-dom'
import { beforeEach, describe, expect, it } from 'vitest'
import LandingPage from './LandingPage'

describe('LandingPage', () => {
  beforeEach(() => {
    localStorage.setItem('mysuite-theme', 'light')
  })

  it('présente les modules et les captures authentiques de l’application', () => {
    render(
      <MemoryRouter>
        <LandingPage />
      </MemoryRouter>,
    )

    expect(
      screen.getByRole('heading', {
        level: 1,
        name: 'La gestion RH et la paie, enfin réunies dans une seule plateforme.',
      }),
    ).toBeInTheDocument()
    expect(screen.getAllByRole('link', { name: /Voir un aperçu/ })).toHaveLength(6)
    expect(screen.getByRole('img', { name: /Capture réelle du tableau de bord MySuite/ })).toBeInTheDocument()
    expect(screen.getByText(/les données affichées sont fictives/)).toBeInTheDocument()
  })

  it('ouvre le menu mobile et le referme après le choix d’une section', () => {
    render(
      <MemoryRouter>
        <LandingPage />
      </MemoryRouter>,
    )

    fireEvent.click(screen.getByRole('button', { name: 'Ouvrir le menu' }))
    expect(screen.getByRole('button', { name: 'Fermer le menu' })).toHaveAttribute('aria-expanded', 'true')
    expect(screen.getByRole('navigation', { name: 'Navigation principale' })).toHaveClass('is-open')

    fireEvent.click(screen.getByRole('link', { name: 'Modules', exact: true }))
    expect(screen.getByRole('button', { name: 'Ouvrir le menu' })).toHaveAttribute('aria-expanded', 'false')
  })
})
