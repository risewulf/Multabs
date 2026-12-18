import '@fontsource-variable/onest'
import './page.css'

const still = matchMedia('(prefers-reduced-motion: reduce)').matches

// On Windows there is one installer, so the buttons fetch it directly. Elsewhere the release page offers the choice.
if (/Windows NT/.test(navigator.userAgent)) {
  for (const link of document.querySelectorAll<HTMLAnchorElement>('[data-download]')) {
    link.href = 'https://github.com/risewulf/Multabs/releases/latest/download/Multabs-windows-x64.exe'
  }
}

// Showcase: choosing a tab crossfades its picture. It also turns by itself until someone chooses.
const tabs = [...document.querySelectorAll<HTMLButtonElement>('.plate-tabs button')]
const plates = [...document.querySelectorAll('.plate-view figure')]
const choose = (index: number) => {
  tabs.forEach((tab, i) => tab.setAttribute('aria-pressed', String(i === index)))
  plates.forEach((plate, i) => plate.classList.toggle('on', i === index))
}
let current = 0
let visible = false
const plateView = document.querySelector('.plate-view')!
new IntersectionObserver(([entry]) => {
  visible = !!entry?.isIntersecting
}).observe(plateView)
const turning = still ? 0 : window.setInterval(() => {
  if (visible && !document.hidden) choose((current = (current + 1) % plates.length))
}, 5500)
tabs.forEach((tab, index) => tab.addEventListener('click', () => {
  clearInterval(turning)
  choose((current = index))
}))

// Features: the line under the pointer explains itself in one fixed spot.
const note = document.querySelector<HTMLElement>('.note')!
for (const item of document.querySelectorAll<HTMLElement>('[data-note]')) {
  const tell = () => {
    note.textContent = item.dataset['note']!
    document.querySelector('[data-note].on')?.classList.remove('on')
    item.classList.add('on')
  }
  item.addEventListener('pointerenter', tell)
  item.addEventListener('focus', tell)
}

// Entrances. Content is visible without this: the class that hides it is added here.
if (!still) {
  const parts = document.querySelectorAll<HTMLElement>(
    '.plate-view, .plate-tabs, .plate h2, .plate-text > div > p, .cells a, .index h2, .group, .note, .poster h2, .poster li, .faq h2, .pair, .band-word, .foot-top > *, .cropped',
  )
  const seen = new IntersectionObserver((entries) => {
    entries.filter((e) => e.isIntersecting).forEach((entry, order) => {
      const element = entry.target as HTMLElement
      element.style.transitionDelay = `${Math.min(order, 5) * 70}ms`
      element.classList.remove('wait')
      seen.unobserve(element)
    })
  }, { rootMargin: '0px 0px -8% 0px' })
  parts.forEach((part) => {
    if (part.getBoundingClientRect().top < innerHeight) return
    part.classList.add('enter', 'wait')
    seen.observe(part)
  })
}
