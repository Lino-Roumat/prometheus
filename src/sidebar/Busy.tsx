import { useApp } from '../store'
import { text } from '../text'

/** The small light beside a chat that is being answered, or that waits for the person. */
export function Busy({ chat }: { chat: string }) {
  const busy = useApp((s) => s.busy.includes(chat))
  const asks = useApp((s) => s.asking.some((q) => q.chat === chat))
  return busy ? <i className="busy" data-asks={asks} role="img" aria-label={asks ? text.agent.ask.label : text.side.busy} /> : null
}
