// Creations and conversations that came from another chat, as the core gives them.

/** Where a file came from, when it was not from the person's PC: something a model made, or a conversation. */
export interface Link {
  creation?: string
  chat?: string
  kind: string
  language: string
  /** A model on this PC wrote some of it. */
  local: boolean
}

/** A version of a creation that no answer holds: linked or opened in a chat, or changed in another one. */
export interface Held {
  file: string
  creation: string
  name: string
  kind: 'web' | 'diagram' | 'code' | 'document'
  language: string
  content: string
  at: number
  /** The message of this chat that brought it. Null when it was changed in another one. */
  message: string | null
  chat: string | null
  changed: boolean
  /** The answer it was first made in is not there any more. */
  gone: boolean
}

/** What a model wants to know of the creations: all, or those of one project, and what one of them says. */
export interface Wanted {
  ask: string
  projectId: string | null
  whole: string | null
}
