// The first moments on a phone, before anything of the person is asked for.

import { asProblem } from '../host'
import { set } from '../store'
import { text } from '../text'
import type { Problem } from '../types'
import { app, tellApp } from './app'
import { watchBack } from './back'
import { pair } from './door'
import { watchHomeScreen } from './HomeScreen'

/** What the browser says the phone is called, such as "Pixel 8". */
async function nameOfPhone(): Promise<string> {
  if (app) return app.phone
  const known = (navigator as { userAgentData?: { getHighEntropyValues(what: string[]): Promise<{ model?: string }> } }).userAgentData
  const model = await known?.getHighEntropyValues(['model']).then((v) => v.model, () => '')
  return model || (/Android/.test(navigator.userAgent) ? text.phone.names.android : text.phone.names.other)
}

/** Shows the code the camera found, if there is one. False when that failed, so there is nothing to open. */
export async function begin(): Promise<boolean> {
  watchHomeScreen()
  watchBack()
  void navigator.serviceWorker?.register('/worker.js').catch(() => null)
  const code = new URLSearchParams(location.hash.slice(1)).get('pair')
  if (!code) return true
  let problem: Problem | null = null
  try {
    await pair(code, await nameOfPhone())
    tellApp({ do: 'keep' })
  } catch (e) {
    problem = asProblem(e)
    // without an answer the code may still be good: this page can be opened again
    if (problem.code === 'pc_away') return true
  }
  // it works only once, and has no place in the history of the browser
  history.replaceState(null, '', '/')
  set({ stuck: problem, welcome: !problem })
  return !problem
}
