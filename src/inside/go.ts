// The way from an answer to what was done in Prometheus.

import { openFile } from '../panel/state'
import { get, goTo, openChat, openProject, type State } from '../store'
import type { Step } from '../types'
import { value } from '../steps/field'

export interface Go {
  chat?: string
  project?: string
  /** One of its files. */
  file?: string
  view?: 'settings' | 'memory' | 'creations'
  /** The part of Settings. */
  part?: string
}

/** Where a step leads, unless what is there is gone or open already. */
export function goOf(s: Step, now: Pick<State, 'chats' | 'projects'>, here: string): Go | null {
  const go = value(s, 'go') as Go | undefined
  if (!go || go.chat === here) return null
  if (go.chat) return now.chats.some((c) => c.id === go.chat) ? go : null
  if (go.project) return now.projects.some((p) => p.id === go.project) ? go : null
  return go
}

export function goThere(go: Go) {
  if (go.chat) return void openChat(go.chat)
  if (go.project) {
    const chat = get().open?.chat
    // beside the chat, when that is in the same project
    return go.file && chat?.projectId === go.project ? openFile(chat.id, go.file) : openProject(go.project, go.file)
  }
  goTo(go.view ?? 'home')
  // once the page is there
  if (go.part) requestAnimationFrame(() => get().view === 'settings' && document.getElementById(`settings-${go.part}`)?.scrollIntoView())
}
