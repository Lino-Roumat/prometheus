// What the core says about GitHub.

/** One the person let Prometheus use. */
export interface RepoOffer {
  name: string
  about: string
  private: boolean
}

/** How a project's folder stands. Without a repository only `found`: the one it seems to be a copy of. */
export interface RepoState {
  branch?: string | null
  changed?: number
  unsent?: number
  found?: string | null
}

/** What would go to GitHub with a new repository. */
export interface NewRepoLook {
  /** The project's folder becomes its copy. */
  joins: boolean
  files: object[]
  kept: string[]
  mark: string | null
}

export interface GitHubStatus {
  /** Null when not connected. */
  login: string | null
  web: string
  /** The page where the person chooses repositories. */
  choose: string
}
