// The one door between the screen and the rest of the app. In the installed app it talks to Rust;
// on a phone it talks to the Prometheus on the PC, see src/phone/door.ts;
// in the tests it talks to the same Rust code through a small web server.

import { door } from './phone/door'
import { onPhone } from './phone/on'
import type { CoreEvent, Problem } from './types'

interface Host {
  call(name: string, args: object): Promise<unknown>
  /** Things only the computer can do: file windows, links, the window itself. */
  shell(name: string, args: object): Promise<unknown>
  listen(on: (e: CoreEvent) => void): Promise<void>
}

async function installed(): Promise<Host> {
  const { invoke } = await import('@tauri-apps/api/core')
  const { listen } = await import('@tauri-apps/api/event')
  return {
    call: (name, args) => invoke('call', { name, args }),
    shell: (name, args) => invoke(name, { ...args }),
    listen: async (on) => void (await listen<CoreEvent>('core', (e) => on(e.payload))),
  }
}

async function simulated(): Promise<Host> {
  const post = async (path: string, body: object) => {
    const r = await fetch(path, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(body) })
    const v = await r.json()
    if (!r.ok) throw v
    return v
  }
  return {
    call: (name, args) => post(`/api/call/${name}`, args),
    shell: (name, args) => post(`/api/shell/${name}`, args),
    listen: (on) =>
      new Promise((ready) => {
        const events = new EventSource('/api/events')
        events.onmessage = (e) => on(JSON.parse(e.data))
        events.onopen = () => ready()
      }),
  }
}

const host: Promise<Host> = onPhone ? Promise.resolve(door) : '__TAURI_INTERNALS__' in window ? installed() : simulated()

export const call = async <T = null>(name: string, args: object = {}): Promise<T> => (await host).call(name, args) as Promise<T>
export const shell = async <T = null>(name: string, args: object = {}): Promise<T> => (await host).shell(name, args) as Promise<T>
export const listen = async (on: (e: CoreEvent) => void) => (await host).listen(on)

/** Whatever was thrown, as something that can be explained. */
export function asProblem(e: unknown): Problem {
  if (e && typeof e === 'object' && 'code' in e && typeof e.code === 'string') return e as Problem
  return { code: 'unexpected', detail: e instanceof Error ? e.message : String(e) }
}
