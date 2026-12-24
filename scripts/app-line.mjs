// Builds the Rust part of the phone app and puts it where Gradle takes it from.
// Usage: node scripts/app-line.mjs [--debug]. Needs the Android tools at ANDROID_HOME.

import { spawnSync } from 'node:child_process'
import { copyFileSync, mkdirSync, readFileSync } from 'node:fs'

const [, version] = /ndkVersion = "([\d.]+)"/.exec(readFileSync('android/app/build.gradle.kts', 'utf8'))
const tools = `${process.env.ANDROID_HOME}/ndk/${version}/toolchains/llvm/prebuilt/linux-x86_64/bin`
const debug = process.argv.includes('--debug')
/** The names that Rust and Android have for the same processors: phones, and the pretend phone on GitHub. */
const kinds = { 'aarch64-linux-android': 'arm64-v8a', 'x86_64-linux-android': 'x86_64' }

const env = { ...process.env }
for (const kind in kinds) {
  const name = kind.replaceAll('-', '_')
  env[`CC_${name}`] = env[`CARGO_TARGET_${name.toUpperCase()}_LINKER`] = `${tools}/${kind}29-clang`
  env[`AR_${name}`] = `${tools}/llvm-ar`
}
const args = ['build', '--locked', '-p', 'prometheus-app', ...Object.keys(kinds).flatMap((k) => ['--target', k]), ...(debug ? [] : ['--release'])]
const { status } = spawnSync('cargo', args, { env, stdio: 'inherit' })
if (status) process.exit(status)
for (const [kind, folder] of Object.entries(kinds)) {
  mkdirSync(`android/app/src/main/jniLibs/${folder}`, { recursive: true })
  copyFileSync(`${process.env.CARGO_TARGET_DIR ?? 'target'}/${kind}/${debug ? 'debug' : 'release'}/libprometheus_app.so`, `android/app/src/main/jniLibs/${folder}/libprometheus_app.so`)
}
