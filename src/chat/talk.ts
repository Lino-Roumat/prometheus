/** Lets other parts of the screen move a conversation to one of its messages. Each one fills in its own. */
export const talk = new Map<string, (message: string) => void>()
