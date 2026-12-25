import '@fontsource-variable/host-grotesk'
import '@fontsource-variable/inter'
import '@fontsource-variable/jetbrains-mono'
import { createRoot } from 'react-dom/client'
import { TextMenu } from './ui/Popup'
import { App } from './App'
import { shell } from './host'
import { begin } from './phone/begin'
import { onPhone } from './phone/on'
import { notify, start } from './store'
import { tourAfterUpdate } from './tour/state'
import { comeBack } from './updates/restart'
import './ui/tokens.css'
import './ui/parts.css'
import './ui/layout.css'
import './chat/chat.css'
import './chat/markdown.css'
import './settings/settings.css'
import './projects/projects.css'
import './memory/memory.css'
import './updates/updates.css'
import './phone/phone.css'
import './phone/pages.css'
import './tour/tour.css'

createRoot(document.getElementById('root')!).render(<><App /><TextMenu /></>)
// the window stays hidden until there is something to see
const started = onPhone ? begin().then((goes) => (goes ? start().then(comeBack) : undefined)) : start().then(comeBack).then(tourAfterUpdate)
started.catch(notify).finally(() => void shell('ready'))
