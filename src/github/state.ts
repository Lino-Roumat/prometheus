// The connection to GitHub, and the repository of a project.

import { useEffect } from 'react'
import { asProblem, call, shell } from '../host'
import { put } from '../projects/state'
import { attempt, get, notify, set, useApp } from '../store'
import type { GitHubStatus } from './types'
import type { Project } from '../types'

export async function lookAtGitHub() {
  const github = await attempt(call<GitHubStatus>('github'))
  if (github) set({ github })
}

/** Null until it is known. */
export function useGitHub(): GitHubStatus | null {
  useEffect(() => void lookAtGitHub(), [])
  return useApp((s) => s.github)
}

export async function disconnectGitHub() {
  await attempt(call('disconnect_github'))
  await lookAtGitHub()
}

/** Runs again whenever the person comes back to the window, because they do some things on GitHub itself. */
export function useReturning(work: () => void, on: unknown[]) {
  useEffect(() => {
    work()
    window.addEventListener('focus', work)
    return () => window.removeEventListener('focus', work)
  }, on)
}

export const openLink = (url: string) => void attempt(shell('open_link', { url }))

/** The person chooses where it goes in a window of Windows, and can go on with something else meanwhile. */
export async function downloadRepo(id: string, repo: string) {
  if (get().downloads[id]) return
  set({ downloads: { ...get().downloads, [id]: { repo, percent: null } } })
  try {
    const p = await shell<Project | null>('download_repo', { id, repo })
    if (p) put(p)
  } catch (e) {
    if (asProblem(e).code !== 'stopped') notify(e)
  }
  const { [id]: _, ...rest } = get().downloads
  set({ downloads: rest })
}
