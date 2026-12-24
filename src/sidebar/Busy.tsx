import { useApp, type State } from '../store'
import { text } from '../text'

const Light = ({ asks }: { asks: boolean }) => <i className="busy" data-asks={asks} role="img" aria-label={asks ? text.agent.ask.label : text.side.busy} />

/** The small light beside a chat that is being answered, or that waits for the person. */
export function Busy({ chat }: { chat: string }) {
  const busy = useApp((s) => s.busy.includes(chat))
  const asks = useApp((s) => s.asking.some((q) => q.chat === chat))
  return busy ? <Light asks={asks} /> : null
}

/** The same for all chats of a project together. */
export function BusyProject({ id }: { id: string }) {
  const has = (s: State, chats: string[]) => s.chats.some((c) => c.projectId === id && chats.includes(c.id))
  const busy = useApp((s) => has(s, s.busy))
  const asks = useApp((s) => has(s, s.asking.map((q) => q.chat)))
  return busy ? <Light asks={asks} /> : null
}
