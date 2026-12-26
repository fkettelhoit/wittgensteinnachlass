// Enter, while nothing on the page is focused, goes to the search box: the page's own, or on
// pages without one the home page's. With the name of a document, work or remark in the box,
// Enter then opens it (js/search.js), so that Enter, "PI", Enter leads to the Philosophical
// Investigations from anywhere.
(function () {
  "use strict";

  document.addEventListener("keydown", function (e) {
    if (e.key !== "Enter" || e.defaultPrevented || e.isComposing || e.repeat) return;
    if (e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) return;
    if (e.target !== document.body && e.target !== document.documentElement) return;
    // Not during the tour, where Enter goes to the next step, or over an open facsimile.
    if (document.querySelector(".tour, .lightbox:target")) return;
    e.preventDefault();

    var input = document.querySelector(".search:not([hidden]) .search-input:not([hidden])");
    if (!input) {
      location.href = (/^\/en\//.test(location.pathname) ? "/en/" : "/") + "#search";
      return;
    }
    var still = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    window.scrollTo({
      top: Math.max(0, input.getBoundingClientRect().top + window.scrollY - 64),
      behavior: still ? "auto" : "smooth",
    });
    input.focus({ preventScroll: true });
    input.select();
  });
})();
