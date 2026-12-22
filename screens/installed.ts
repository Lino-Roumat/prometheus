// The window of the installed Windows app. It must be running with its browser open on port 9222.

import { chromium, type Browser, type Page } from 'playwright'

const connect = async (tries: number): Promise<Browser> => {
  try {
    return await chromium.connectOverCDP('http://127.0.0.1:9222')
  } catch (e) {
    if (!tries) throw e
    await new Promise((ok) => setTimeout(ok, 1000))
    return connect(tries - 1)
  }
}

export const installedApp = async (): Promise<Page> => (await connect(20)).contexts()[0]!.pages()[0]!
