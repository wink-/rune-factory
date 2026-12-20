// Rune exposes each control once in its semantic accessibility mirror. At Rune d8452f85 the focus proxy
// (id rune-focus-*) also carries the focused control's role and name, so a role query finds that control
// twice. Role queries leave the proxies out, and keep matching the page's own elements.
// This module imports nothing, so a script that loads Playwright its own way can use it too.
export const byRole = (page, ...args) =>
  page.getByRole(...args).and(page.locator(':not([id^="rune-focus-"])'));
