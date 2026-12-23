// Keeps a copy of the empty screens on the phone, so the app opens and can say that the PC is off.
// Nothing the person wrote is ever kept here: everything under /api and /preview passes by untouched.
const KEPT = 'screens-VERSION'

self.addEventListener('install', (e) => {
  self.skipWaiting()
  e.waitUntil(caches.open(KEPT).then((c) => c.add('/')))
})

self.addEventListener('activate', (e) => {
  const old = (names) => names.filter((n) => n !== KEPT)
  e.waitUntil(caches.keys().then((names) => Promise.all(old(names).map((n) => caches.delete(n)))).then(() => self.clients.claim()))
})

/** The newest page when the PC answers soon, otherwise the one kept here, which is the same until an update. */
async function page(request) {
  const kept = await caches.open(KEPT)
  try {
    const fresh = await fetch(request, { signal: AbortSignal.timeout(2000) })
    if (!fresh.ok) throw fresh
    await kept.put('/', fresh.clone())
    return fresh
  } catch {
    return (await kept.match('/')) ?? Response.error()
  }
}

/** Files whose name changes with what is in them never have to be asked for twice. */
async function asset(request) {
  const kept = await caches.open(KEPT)
  const known = await kept.match(request)
  if (known) return known
  const fresh = await fetch(request)
  if (fresh.ok) await kept.put(request, fresh.clone())
  return fresh
}

self.addEventListener('fetch', (e) => {
  const at = new URL(e.request.url)
  if (e.request.method !== 'GET' || at.origin !== location.origin) return
  if (at.pathname === '/') e.respondWith(page(e.request))
  else if (at.pathname.startsWith('/assets/')) e.respondWith(asset(e.request))
})
