import { useEffect } from 'react'
import { app, tellApp } from '../phone/app'
import { useApp } from '../store'

/** Light or dark, how large the words are, and whether Nano moves. */
export function useLook() {
  const { theme = 'windows', size = 'medium', animate = true } = useApp((s) => s.settings)
  useEffect(() => {
    const dark = matchMedia('(prefers-color-scheme: dark)')
    const apply = () => {
      const root = document.documentElement.dataset
      root.theme = theme === 'windows' ? (dark.matches ? 'dark' : 'light') : theme
      root.size = size
      root.still = String(!animate)
      if (app) tellApp({ do: 'look', paper: getComputedStyle(document.documentElement).getPropertyValue('--bg'), dark: root.theme === 'dark' })
    }
    apply()
    dark.addEventListener('change', apply)
    return () => dark.removeEventListener('change', apply)
  }, [theme, size, animate])
}
