// Clicking the § beside a remark (or the ¶ beside a section heading) also copies its full
// URL to the clipboard (the link itself still jumps to the heading, and works without this
// script).
document.addEventListener("click", (e) => {
  const a = e.target.closest?.("a.fragment-link");
  if (!a || !navigator.clipboard) return;
  navigator.clipboard.writeText(new URL(a.getAttribute("href"), location.href).href).catch(() => {});
});

// A remark whose margin (anything left of its text: the margin columns, the gap between them,
// the room below their entries) the pointer is over gets the class margin-hover, which shows
// its § (style.css). Without this script, they show while the document's or page's
// entries themselves are hovered.
let marginHover = null;
function setMarginHover(section) {
  if (section === marginHover) return;
  marginHover?.classList.remove("margin-hover");
  section?.classList.add("margin-hover");
  marginHover = section;
}
document.addEventListener(
  "pointermove",
  (e) => {
    const section = e.target.closest?.("main > section");
    const text = section?.querySelector(":scope > h3 ~ div");
    setMarginHover(text && e.clientX < text.getBoundingClientRect().left ? section : null);
  },
  { passive: true },
);
document.documentElement.addEventListener("pointerleave", () => setMarginHover(null));
