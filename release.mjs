// Signs the files of a release and writes latest.json, which tells installed apps about the new version.
// The key never leaves the computer that runs this.
// TAURI_SIGNING_PRIVATE_KEY_PATH=… TAURI_SIGNING_PRIVATE_KEY_PASSWORD=… node release.mjs <folder with the files> <version>
import { execFileSync } from 'node:child_process'
import { existsSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const [folder, version] = process.argv.slice(2)
const files = {
  'windows-x86_64': 'Multabs-windows-x64.exe',
  'darwin-aarch64': 'Multabs-mac-arm64.app.tar.gz',
  'darwin-x86_64': 'Multabs-mac-x64.app.tar.gz',
  'linux-x86_64': 'Multabs-linux-x86_64.AppImage',
}
const platforms = {}
for (const [platform, name] of Object.entries(files)) {
  const path = join(folder, name)
  if (!existsSync(path)) throw new Error(`${name} is missing`)
  execFileSync('npx', ['--yes', '@tauri-apps/cli@2', 'signer', 'sign', '--app-version', version, path], { stdio: ['ignore', 'ignore', 'inherit'] })
  platforms[platform] = {
    url: `https://github.com/risewulf/Multabs/releases/download/v${version}/${name}`,
    signature: readFileSync(`${path}.sig`, 'utf8'),
  }
  rmSync(`${path}.sig`)
}
writeFileSync(join(folder, 'latest.json'), JSON.stringify({ version, pub_date: new Date().toISOString(), platforms }, null, 2))
console.log(`latest.json is ready for ${version}`)
