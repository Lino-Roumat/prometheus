// The projects on screen, and what can be done with them.

import { call } from '../host'
import { drafts } from '../chat/drafts'
import { addFile } from '../chat/files'
import { attempt, get, goTo, leave, notify, refreshChats, set, type State } from '../store'
import type { Chat, Project } from '../types'

export type ProjectChange = Partial<Pick<Project, 'name' | 'about' | 'instructions' | 'icon' | 'colour' | 'pinned' | 'archived'>>

/** Shows a project as the core gave it back. */
export function put(p: Project) {
  set({ projects: [p, ...get().projects.filter((x) => x.id !== p.id)] })
}

export async function saveProject(id: string | null, change: ProjectChange): Promise<Project | null> {
  const p = await attempt(call<Project>('save_project', { id, ...change }))
  if (p) put(p)
  return p
}

export async function deleteProject(id: string) {
  const inside = get().chats.filter((c) => c.projectId === id).map((c) => c.id)
  // off the screen first, because the answers in its chats are stopped
  leave((o) => o.chat.projectId === id)
  if (get().projectId === id || (get().view === 'chat' && !get().open)) goTo('projects')
  if ((await attempt(call('delete_project', { id }).then(() => true))) !== null) {
    set({ projects: get().projects.filter((p) => p.id !== id), busy: get().busy.filter((c) => !inside.includes(c)) })
    for (const words of [id, `new:${id}`, ...inside]) drafts.delete(words)
  }
  await refreshChats()
}

export async function addProjectFiles(id: string, files: File[]) {
  for (const f of files) {
    try {
      const info = await addFile(f, !!projectOf(get(), id)?.folder)
      put(await call<Project>('add_project_file', { id, file: info.id }))
    } catch (e) {
      notify(e)
    }
  }
}

export async function removeProjectFile(id: string, file: string) {
  const p = await attempt(call<Project>('remove_project_file', { id, file }))
  if (p) put(p)
}

export const projectOf = (s: State, id: string | null | undefined): Project | null => s.projects.find((p) => p.id === id) ?? null
export const mainOf = (s: State, projectId: string | null): Chat | undefined => s.chats.find((c) => c.main && c.projectId === projectId)

/** When something last happened in it, its chats included. */
export const lastUse = (p: Project, chats: Chat[]) => Math.max(p.updatedAt, ...chats.filter((c) => c.projectId === p.id).map((c) => c.updatedAt))

export const byName = (a: Project, b: Project) => a.name.localeCompare(b.name)
