// The Prometheus app for Android, when these screens run inside it. The other end is Bridge.kt in android/.
// Everything here is optional: a screen must also work in an ordinary browser, and with an older app.

const said = /PrometheusApp\/([\d.]+) \((.*?)\)/.exec(globalThis.navigator?.userAgent ?? '')
/** Which app this is and what its phone is called, or null in an ordinary browser. */
export const app = said && { version: said[1]!, phone: decodeURIComponent(said[2]!) }

/** Where the newest app is. The same address is in the code that the PC shows, see phone/src/lib.rs. */
export const NEWEST_APP = 'https://github.com/Lino-Roumat/prometheus/releases/latest/download/Prometheus.apk'

type Wish =
  /** Opens the camera, and links this phone to the PC whose code it finds. */
  | { do: 'scan' }
  /** Tries the PC once more, from the page that comes with the app. */
  | { do: 'again' }
  /** Writes down at once that this phone is linked. The web view would only do so half a minute later. */
  | { do: 'keep' }
  /** Forgets the PC. */
  | { do: 'forget' }
  /** The colour of the page, so that the bars of the phone around it look the same. */
  | { do: 'look'; paper: string; dark: boolean }
  /** Opens a website in the browser. */
  | { do: 'open'; url: string }
  /** Puts a text into the person's downloads. */
  | { do: 'save'; name: string; text: string }

export function tellApp(wish: Wish) {
  (globalThis as { prometheusApp?: { postMessage(words: string): void } }).prometheusApp?.postMessage(JSON.stringify(wish))
}

/** Whether version `a` came out after `b`. */
export function newer(a: string, b: string): boolean {
  const [x, y] = [a, b].map((v) => v.split('.').map(Number))
  const at = x!.findIndex((n, i) => n !== (y![i] ?? 0))
  return at >= 0 && x![at]! > (y![at] ?? 0)
}
