"use strict";

// Canvas messages: a toast at the bottom of the canvas with a kind-specific
// icon and color. The toolbar keeps only the compact node count and progress.

const KINDS = new Set(["info", "success", "warning", "error"]);

// Callers can name the kind. Untyped messages are classified by their wording:
// refusals are errors, required choices and stale state are warnings, and
// completed actions are successes.
const ERROR = /\b(cannot|can't|could not|couldn't|failed|fails|invalid|refused|not allowed|no longer exists|reversed link|error)\b/i;
const WARNING = /^(incomplete glsl|showing part|the (shader|selection|input) changed|this connection changed|choose |select |enter |open |place |replace or remove|pixel reads still)|instead\.$/i;
const SUCCESS = /\b(copied|applied|saved|created|inserted|connected|exported|loaded|edited)$/i;

function toastKind(text, kind) {
  if (KINDS.has(kind)) return kind;
  const message = String(text || "").trim();
  if (ERROR.test(message)) return "error";
  if (WARNING.test(message)) return "warning";
  if (SUCCESS.test(message.replace(/[.!]$/, ""))) return "success";
  return "info";
}

// Longer messages stay longer. Errors and warnings stay longest.
function toastDuration(text, kind) {
  const base = { error: 8000, warning: 6000 }[kind] || 4000;
  return Math.min(base + 6000, base + String(text).length * 40);
}

function createToast({ toast, text, close }) {
  let timer;
  const open = () => toast.dataset.open === "true";
  function hide() {
    clearTimeout(timer);
    toast.dataset.open = "false";
    toast.dataset.sticky = "false";
    if (toast.contains(document.activeElement)) document.activeElement.blur();
    close.hidden = true;
  }
  function schedule() {
    clearTimeout(timer);
    timer = setTimeout(hide, toastDuration(text.textContent, toast.dataset.kind));
  }
  // A sticky toast describes an ongoing state, such as incomplete GLSL. It stays
  // until dismissed or until the state clears.
  function show(message, { kind, sticky = false } = {}) {
    const resolved = toastKind(message, kind);
    toast.dataset.kind = resolved;
    toast.dataset.open = "true";
    toast.dataset.sticky = String(sticky);
    close.hidden = false;
    // Errors interrupt; everything else waits for a pause.
    text.setAttribute("aria-live", resolved === "error" ? "assertive" : "polite");
    text.textContent = message;
    if (sticky) clearTimeout(timer);
    else if (!toast.matches(":hover, :focus-within")) schedule();
  }
  const resume = () => open() && toast.dataset.sticky !== "true" && schedule();
  toast.addEventListener("mouseenter", () => clearTimeout(timer));
  toast.addEventListener("focusin", () => clearTimeout(timer));
  toast.addEventListener("mouseleave", resume);
  toast.addEventListener("focusout", resume);
  toast.addEventListener("keydown", event => {
    if (event.key !== "Escape") return;
    event.stopPropagation();
    hide();
  });
  close.onclick = hide;
  return { show, hide, sticky: () => open() && toast.dataset.sticky === "true" };
}

module.exports = { toastKind, toastDuration, createToast };
