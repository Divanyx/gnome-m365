// "Sign in" in the banner of an expired session asks Teams for a token, which
// fails for the very reason the banner is there. Open the sign-in instead; the
// app reloads once it is through.
document.addEventListener('click', (e) => {
  if (!e.target.closest?.('[data-tid^="banner-notification-action-auth-banner"]')) return;
  // The silent attempt that failed names the account and tenant.
  const tried = performance.getEntriesByType('resource')
    .findLast((r) => /^https:\/\/login\.[^/]+\/[^?]*\/oauth2\/v2\.0\/authorize\?/.test(r.name));
  if (!tried) return;
  e.preventDefault();
  e.stopImmediatePropagation();
  const url = new URL(tried.name);
  url.searchParams.delete('prompt');
  url.hash = 'gnoteams-signin';
  open(url.href, '_blank', 'width=520,height=680');
}, true);
