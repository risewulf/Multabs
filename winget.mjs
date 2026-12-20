// Writes the three files winget needs to install a release, from the files of that release.
// node winget.mjs <folder with the files> <version> <folder to write in>
// They then go to https://github.com/microsoft/winget-pkgs, in manifests/r/risewulf/Multabs/<version>.
import { createHash } from 'node:crypto'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const [folder, version, out] = process.argv.slice(2)
const file = 'Multabs-windows-x64.exe'
const hash = createHash('sha256').update(readFileSync(join(folder, file))).digest('hex').toUpperCase()
const id = 'risewulf.Multabs', schema = '1.10.0'
const about = { PackageIdentifier: id, PackageVersion: version }
const locale = (language, kind, texts) => ['locale.' + language, {
  ...about, PackageLocale: language, Publisher: 'risewulf', PublisherUrl: 'https://github.com/risewulf', PublisherSupportUrl: 'https://github.com/risewulf/Multabs/issues',
  PackageName: 'Multabs', PackageUrl: texts.url, License: 'MIT', LicenseUrl: 'https://github.com/risewulf/Multabs/blob/main/LICENSE',
  PrivacyUrl: 'https://github.com/risewulf/Multabs/blob/main/docs/privacy.md', ShortDescription: texts.short, Description: texts.long,
  ...(kind === 'defaultLocale' ? { Moniker: 'multabs' } : {}), Tags: texts.tags, ReleaseNotesUrl: `https://github.com/risewulf/Multabs/releases/tag/v${version}`,
}, kind]
const files = [
  ['', { ...about, DefaultLocale: 'en-US' }, 'version'],
  ['installer', {
    ...about, InstallerType: 'nullsoft', Scope: 'user', InstallModes: ['interactive', 'silent'], UpgradeBehavior: 'install',
    Installers: [{ Architecture: 'x64', InstallerUrl: `https://github.com/risewulf/Multabs/releases/download/v${version}/${file}`, InstallerSha256: hash }],
  }, 'installer'],
  locale('en-US', 'defaultLocale', {
    url: 'https://risewulf.xyz/multabs/en/', short: 'All your accounts, side by side, in one window.',
    long: 'Multabs keeps several accounts of any website signed in at once: two Discords, three GitHubs, work and personal Gmail. Each account has its own isolated session, its own colour and its own tabs.',
    tags: ['accounts', 'browser', 'discord', 'multi-account', 'sessions', 'tabs'],
  }),
  locale('fr-FR', 'locale', {
    url: 'https://risewulf.xyz/multabs/', short: 'Tous tes comptes, côte à côte, dans une seule fenêtre.',
    long: 'Multabs garde plusieurs comptes de n’importe quel site connectés en même temps : deux Discord, trois GitHub, le Gmail perso et celui du travail. Chaque compte a sa session, sa couleur et ses onglets.',
    tags: ['comptes', 'discord', 'multi-comptes', 'navigateur', 'onglets', 'sessions'],
  }),
]

const value = (v) => (/^[\w./:-]+$/.test(v) && !/^[\d.]+$/.test(v) ? v : JSON.stringify(v))
const yaml = (entries) => Object.entries(entries).map(([key, v]) => {
  if (!Array.isArray(v)) return `${key}: ${value(v)}`
  return `${key}:\n${v.map((item) => (typeof item === 'string' ? `- ${value(item)}` : `- ${yaml(item).replace(/\n/g, '\n  ')}`)).join('\n')}`
}).join('\n')

mkdirSync(out, { recursive: true })
for (const [part, content, kind] of files) {
  const text = `# yaml-language-server: $schema=https://aka.ms/winget-manifest.${kind}.${schema}.schema.json\n\n${yaml({ ...content, ManifestType: kind, ManifestVersion: schema })}\n`
  writeFileSync(join(out, `${id}${part ? `.${part}` : ''}.yaml`), text)
}
console.log(`the files of ${id} ${version} are in ${out}`)
