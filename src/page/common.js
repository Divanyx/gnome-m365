// True while text someone is writing would be lost by a reload.
window.__m365Busy = () => {
  for (const e of document.querySelectorAll('[contenteditable="true"], textarea')) {
    if (e.offsetParent === null) continue;
    if ((e.tagName === 'TEXTAREA' ? e.value : e.textContent).trim()) return true;
  }
  return false;
};
