// Writes a text where the user is writing in the page, as a paste would. Says whether it could.
((text) => {
  const fits = (field) => field && !field.disabled && !field.readOnly && field.offsetWidth > 40 && field.offsetHeight > 10
    && (field.isContentEditable || field.matches('textarea, input:not([type]), input[type=text], input[type=search], input[type=email]'))
  let field = document.activeElement
  while (field?.shadowRoot?.activeElement) field = field.shadowRoot.activeElement
  if (!fits(field)) field = [...document.querySelectorAll('textarea, [contenteditable=""], [contenteditable="true"], [role=textbox]')].filter(fits).at(-1)
  if (!field) return false
  field.focus()
  try {
    const data = new DataTransfer()
    data.setData('text/plain', text)
    const paste = new ClipboardEvent('paste', { clipboardData: data, bubbles: true, cancelable: true, composed: true })
    field.dispatchEvent(paste)
    // Editors that handle pasting themselves say so.
    if (paste.defaultPrevented) return true
  } catch {}
  return document.execCommand('insertText', false, text)
})
