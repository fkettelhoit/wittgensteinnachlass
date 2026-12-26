// Nachlass Map (/map/): links from the blocks to the remarks, popovers that open to the left
// near the right edge, and the ready-made searches (tools/map): js/search.js, which does the
// search, the orderings and the layouts, is told their query ("map:query" event), which it puts
// into the box to be read and changed. Without JavaScript the page shows every remark in date
// order, with popovers.
(function () {
  "use strict";

  var page = document.querySelector(".map-page");
  if (!page || !page.querySelector(".map") || !page.dataset.src) return;

  // The remarks' heading ids, loaded on first use.
  var data = null;
  function load() {
    if (!data) data = fetch(page.dataset.src).then(function (r) { return r.json(); });
    return data;
  }

  function query() {
    var box = page.querySelector(".search-input");
    return box ? box.value.trim() : "";
  }

  function setQuery(q, lang) {
    document.dispatchEvent(new CustomEvent("map:query", { detail: { q: q, lang: lang } }));
  }

  function isPreset(q) {
    return Array.prototype.some.call(page.querySelectorAll(".map-views a"), function (a) { return a.dataset.preset === q; });
  }

  page.addEventListener("click", function (e) {
    var a = e.target.closest("a");
    // Another search (unless opened in a new tab or window).
    if (a && a.closest(".map-views")) {
      if (e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
      var box = page.querySelector(".search-input");
      if (!box) return;
      e.preventDefault();
      // "Search" after a ready-made one starts a new search; one of the reader's own is kept.
      var q = a.dataset.preset || (isPreset(query()) ? "" : query());
      if (q !== query()) {
        history.pushState({ map: true }, "", location.href);
        setQuery(q);
      }
      if (!q) box.focus({ preventScroll: true });
      return;
    }
    // A block links to its remark on the document page (the English one while searching in
    // English).
    var cell = e.target.closest(".map-page > .map .c > i");
    if (!cell) return;
    var d = cell.closest(".d");
    var i = Array.prototype.indexOf.call(d.querySelectorAll(".c > i"), cell);
    var en = page.querySelector(".search-langs [aria-current][data-lang=en]");
    load().then(function (D) {
      var id = (D.anchors[d.dataset.doc] || [])[i];
      location.href = (en ? "/en/" : "/") + d.dataset.doc.toLowerCase() + "/" + (id ? "#" + id : "");
    });
  });

  // Back and forward between searches. (Opening or closing a facsimile, #fac-…, fires popstate
  // too, with the same query.)
  window.addEventListener("popstate", function () {
    var params = new URLSearchParams(location.search);
    var q = params.get("q") || "";
    if (q !== query()) setQuery(q, params.get("lang"));
  });

  // Popovers (map.css) near the right edge of the window open to the left.
  page.addEventListener("mouseover", function (e) {
    var el = e.target.closest(".map .c > i, .map .l");
    if (el) el.classList.toggle("left", el.getBoundingClientRect().left > window.innerWidth - 420);
  });

  // Blocks are links (a pointer cursor) only with the script.
  page.querySelector(".map").classList.add("js");
  history.replaceState({ map: true }, "", location.href);
})();
