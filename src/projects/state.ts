// The projects on screen, and what can be done with them.

import { call } from '../host'
import { addFile } from '../chat/files'
import { attempt, get, goTo, notify, refreshChats, set, type State } from '../store'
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
  if ((await attempt(call('delete_project', { id }).then(() => true))) === null) return
  set({ projects: get().projects.filter((p) => p.id !== id) })
  if (get().projectId === id) goTo('projects')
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
