// Live search, inlined on the home and browse pages and on the Nachlass Map's. Hand-rolled,
// no dependencies. Queries Meilisearch directly with a read-only search key, and shows the
// hits
// - "As list": cropped, highlighted snippets in the site's normal layout (reference in the
//   left margin, text in the main column), 100 at a time, by relevance and, among equally
//   relevant hits, in the chosen ordering of the Nachlass Map (By name, By date, By format:
//   each remark's position in it is a sortable field of the index, see tools/search-index);
// - "As map" / "As bars": every remark as a block of the Nachlass Map (from /map/'s
//   data.json, styled by css/map.css), all the hits marked, on peach that is stronger the
//   denser they are (see mark). Of each hit only its place is asked for (document and
//   heading id).
// On the home page the list is the default and the map is drawn here, below the results. On
// the Nachlass Map (.search-embedded, see layouts/partials/search.html) the map is the page's
// own and the default; the orderings and layouts apply to it without a search too, and
// js/map.js announces the query of a ready-made search ("map:query").
//
// What a query means is worked out by js/search-query.js: which searches to make of it, and
// whether it names a document, work or remark, which Enter then opens.
(function () {
  "use strict";

  var root = document.querySelector(".search");
  if (!root) return; // no-JS message / unconfigured build — nothing to do
  var host = (root.dataset.host || "").replace(/\/+$/, "");
  var key = root.dataset.key || "";
  var index = root.dataset.index || "";
  var configured = !!(host && key && index);
  var embedded = root.classList.contains("search-embedded");
  if (!configured && !embedded) return;
  var defaultView = root.dataset.defaultView || "list";
  // By name on the home page, by date on the Nachlass Map (layouts/partials/search.html).
  var defaultOrder = root.dataset.defaultOrder || (embedded ? "date" : "name");

  var input = root.querySelector(".search-input");
  var langs = root.querySelector(".search-langs");
  var langButtons = root.querySelectorAll(".search-langs button");
  var viewButtons = root.querySelectorAll(".search-views button");
  var orderButtons = root.querySelectorAll(".search-orders button");
  var status = root.querySelector(".search-status");
  var results = root.querySelector(".search-results");
  var more = root.querySelector(".search-more");
  var end = root.querySelector(".search-end"); // more results, clear the search, the syntax
  var mapBox = root.querySelector(".search-map"); // the home page's map (drawn here)
  var lightboxes = root.querySelector(".search-lightboxes");

  function query() {
    return input ? input.value.trim() : "";
  }

  // The box is as high as its text, to show all of a long query (without this where CSS does
  // it: field-sizing in style.css).
  function fit() {
    if (!input || (window.CSS && CSS.supports("field-sizing", "content"))) return;
    input.style.height = "auto";
    input.style.height = input.scrollHeight + input.offsetHeight - input.clientHeight + "px";
  }

  function setQuery(q) {
    input.value = q;
    fit();
  }

  // Private-use code points as highlight delimiters: they never occur in the corpus, so we can
  // HTML-escape the whole snippet first and only then turn them into <mark>, avoiding any
  // injection from the indexed text.
  var OPEN = String.fromCharCode(0xe000);
  var CLOSE = String.fromCharCode(0xe001);

  function esc(s) {
    return String(s).replace(/[&<>"']/g, function (c) {
      return { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c];
    });
  }

  function highlight(formatted) {
    return esc(formatted).split(OPEN).join("<mark>").split(CLOSE).join("</mark>");
  }

  // The indexed text has a private-use character in place of each formula or drawing, the nth
  // from U+E100 for the nth of the hit's `images` (tools/search-index).
  function withImages(html, images) {
    return html.replace(/[\ue100-\ue13f]/g, function (c) {
      var image = (images || [])[c.charCodeAt(0) - 0xe100];
      if (!image) return "";
      return (
        '<img src="' + esc(image.src) + '" alt="' + esc(image.alt || "") + '" loading="lazy"' +
        (image["class"] ? ' class="' + esc(image["class"]) + '"' : "") +
        (image.style ? ' style="' + esc(image.style) + '"' : "") + ">"
      );
    });
  }

  function currentLang() {
    for (var i = 0; i < langButtons.length; i++) {
      if (langButtons[i].hasAttribute("aria-current")) return langButtons[i].dataset.lang;
    }
    return "de";
  }

  function currentOrder() {
    for (var i = 0; i < orderButtons.length; i++) {
      if (orderButtons[i].hasAttribute("aria-current")) return orderButtons[i].dataset.order;
    }
    return "date";
  }

  function currentView() {
    for (var i = 0; i < viewButtons.length; i++) {
      if (viewButtons[i].hasAttribute("aria-current")) return viewButtons[i].dataset.view;
    }
    return defaultView;
  }

  // The facsimile id used on the document pages, e.g. ".../Ms-101/1r.webp" -> "Ms-101-1r".
  function facId(hit) {
    var m = /\/([^/]+)\/([^/]+)\.webp(?:[?#].*)?$/.exec(hit.image_url || "");
    return m ? m[1] + "-" + m[2] : null;
  }

  // The margin columns, as on the reading pages: the document and the works (if any), linked to
  // the remark, then its page, which opens the facsimile lightbox on THIS page.
  function resultHtml(hit) {
    var url = esc(hit.url);
    // Separate links: the document (→ the remark on its page), then each work it was published
    // in (→ the remark within that work, e.g. /w-rfm-3/#…). Label and URL come from the index
    // exactly as the document pages show them (e.g. "RFM III"). One per line, each work's "&"
    // at the start of its line and part of its link, never apart from it: "Ms-114",
    // "& RFM III" (the line breaks are hidden where the margin runs inline).
    var parts = ['<a href="' + url + '">' + esc(hit.doc) + "</a>"];
    (hit.works || []).forEach(function (w) {
      if (!w || !w.url) return; // tolerate the pre-reindex format
      parts.push('<a href="' + esc(w.url) + '">&amp;&nbsp;' + esc(w.label || w.code || "") + "</a>");
    });
    var refs = esc((hit.page_refs || [])[0] || "");
    var fid = facId(hit);
    var facHref = fid ? "#fac-" + esc(fid) : url;
    var snippet = withImages(highlight((hit._formatted && hit._formatted.content) || hit.content || ""), hit.images);
    // English results use the same muted grey as the English column on the bilingual
    // pages. Results are language-filtered, so the active language applies to all of them.
    var langClass = currentLang() === "en" ? ' class="en"' : "";
    return (
      '<article class="search-result">' +
      "<h3>" + parts.join("<br>") + "</h3>" +
      '<span class="fac"><a href="' + facHref + '" title="' + refs + '">' + refs + "</a></span>" +
      "<div" + langClass + "><p>" + snippet + "</p></div>" +
      "</article>"
    );
  }

  // A self-contained facsimile lightbox (pure-CSS :target overlay, same markup as the reading
  // pages), so clicking a page reference opens the image without leaving the search page.
  function lightboxHtml(fid, imgUrl) {
    var id = esc(fid);
    var src = esc(imgUrl);
    return (
      '<div id="fac-' +
      id +
      '" class="lightbox">' +
      '<a class="lightbox-backdrop" href="#_"></a>' +
      '<a class="lightbox-close" href="#_">&times;</a>' +
      '<input type="checkbox" id="zoom-' +
      id +
      '" class="lightbox-zoom-toggle">' +
      '<label for="zoom-' +
      id +
      '" class="lightbox-zoom"><img src="' +
      src +
      '" loading="lazy"></label>' +
      "</div>"
    );
  }

  // The slugs of the site's documents and works ("ms-114", "w-rfm-3"), see search.html.
  var pages = (root.dataset.pages || "").split(" ").filter(Boolean);

  // What the query asks for (js/search-query.js): its alternatives, each a list of terms.
  // Throws a QueryError, with a message for the reader, if it can't be answered.
  function parse(q) {
    return SearchQuery.parse(q, pages);
  }

  // The words of the edition in the language searched, one per line, for a * (loaded with the
  // first query that has one; written by tools/search_words.py).
  var wordLists = {};

  function loadWords() {
    var lang = currentLang();
    if (!wordLists[lang]) {
      wordLists[lang] = fetch(root.dataset["words" + (lang === "en" ? "En" : "De")]).then(function (r) {
        if (!r.ok) throw new Error("HTTP " + r.status);
        return r.text();
      }).then(function (text) { return text.split("\n").filter(Boolean); });
      wordLists[lang].catch(function () { delete wordLists[lang]; });
    }
    return wordLists[lang];
  }

  // Search for q, with the other parameters in body (`filter`: an array). A query can take
  // several searches (its alternatives, and one for each word a * stands for): they are made
  // together as one federated multi-search, which merges their hits into one list: each remark
  // once, by relevance and, among equally relevant ones, by body.sort, as for a single query.
  // Its paging (page/hitsPerPage or limit), counts (totalHits, totalPages) and document facet
  // are those of the merged list, so the response reads like a single search's.
  function find(q, body) {
    var parsed = parse(q);
    var loose = body.matchingStrategy !== "all";
    if (!SearchQuery.needsWords(parsed)) return ask(SearchQuery.searches(parsed, null, loose), body);
    return loadWords().then(function (words) { return ask(SearchQuery.searches(parsed, words, loose), body); });
  }

  function ask(searches, body) {
    if (!searches.length) return Promise.resolve({ hits: [], totalHits: 0, page: 1, totalPages: 0 });
    function filtered(params, search) {
      return Object.assign({}, params, { q: search.q, filter: params.filter.concat(search.filter) });
    }
    if (searches.length < 2) return post("/indexes/" + encodeURIComponent(index) + "/search", filtered(body, searches[0]));
    var federation = {};
    var each = { indexUid: index }; // the parameters of every search
    Object.keys(body).forEach(function (k) {
      if (k === "page" || k === "hitsPerPage" || k === "limit" || k === "offset") {
        federation[k] = body[k];
      } else if (k === "facets") {
        federation.facetsByIndex = {};
        federation.facetsByIndex[index] = body.facets;
        federation.mergeFacets = {};
      } else {
        each[k] = body[k];
      }
    });
    // A search without words (has:, in:) can't be merged with one that has some, as it has no
    // relevance to compare. "Ms" and "Ts" find every document by its name instead.
    var worded = searches.some(function (s) { return s.q; });
    var queries = [];
    searches.forEach(function (s) {
      if (s.q || !worded) queries.push(filtered(each, s));
      else {
        ["Ms", "Ts"].forEach(function (type) {
          queries.push(Object.assign(filtered(each, s), {
            q: '"' + type + '"',
            attributesToSearchOn: ["doc"],
            attributesToHighlight: [],
          }));
        });
      }
    });
    return post("/multi-search", { federation: federation, queries: queries });
  }

  function post(path, body) {
    return fetch(host + path, {
      method: "POST",
      headers: { "Content-Type": "application/json", Authorization: "Bearer " + key },
      body: JSON.stringify(body),
    }).then(function (res) {
      if (!res.ok) {
        var err = new Error("HTTP " + res.status);
        err.status = res.status;
        throw err;
      }
      return res.json();
    });
  }

  function langFilter() {
    return ['language = "' + currentLang() + '"'];
  }

  // Every word of a search (of each alternative) is required (Meilisearch's matchingStrategy
  // "all"), so the count, the list and the map are exactly the remarks with all of them. Only
  // if no remark has them all is the search repeated with "frequency", which leaves out words
  // until there are results, the most common ones first (e.g. for a quotation that differs by
  // a word): the result says so (data.fallback, see showCount). run(strategy) searches.
  function allOrSome(q, run) {
    return run("all").then(function (data) {
      if (data.totalHits || (data.hits || []).length || !SearchQuery.hasLooseWords(parse(q))) return data;
      return run("frequency").then(function (some) {
        some.fallback = !!(some.totalHits || (some.hits || []).length);
        return some.fallback ? some : data;
      });
    });
  }

  // The first and last year of the remarks (md/dates.tsv).
  var FIRST = 1913, LAST = 1951;

  // The years of the results, "1929–51", and a bar for each year, as high as its share of the
  // most frequent one (as tools/mark_reference.py draws them for a mark). `dates` has the number
  // of results from "1930", or from "1930-1931": these count in equal parts for each year.
  function yearsOf(dates) {
    var years = {};
    Object.keys(dates).forEach(function (d) {
      var from = +d.slice(0, 4), to = +d.slice(-4);
      for (var y = from; y <= to; y++) years[y] = (years[y] || 0) + dates[d] / (to - from + 1);
    });
    var all = Object.keys(years).sort();
    if (!all.length) return null;
    var most = all.reduce(function (a, b) { return years[b] > years[a] ? b : a; });
    var bars = all.map(function (y) {
      return "M" + 3 * (y - FIRST) + " 16v-" + Math.max(2, Math.round((16 * years[y]) / years[most])) + "h2V16z";
    }).join("");
    var width = 3 * (LAST - FIRST + 1) - 1;
    var label = FIRST + " to " + LAST + ", most in " + most;
    var first = all[0], last = all[all.length - 1];
    return {
      text: first === last ? first : first + "–" + last.slice(2),
      chart: '<span class="year-bars" role="img" aria-label="' + label + '" title="' + label + '">' +
        '<svg viewBox="0 0 ' + width + ' 16" width="' + width + '" height="16" aria-hidden="true">' +
        '<path class="all" d="M0 15.5H' + width + '"/><path d="' + bars + '"/></svg></span>',
    };
  }

  // The count of the results, worded like a Nachlass Map view's count of its remarks
  // (tools/map/map.py), and their years; for the fallback above, with what it is.
  function showCount(q, total, docs, dates, fallback, first) {
    var years = yearsOf(dates);
    var count = total.toLocaleString("en") + (total === 1 ? " remark" : " remarks") +
      " in " + docs + " of " + (root.dataset.documents || "all") + " documents" +
      (years ? ", " + years.text : "");
    if (!total) status.textContent = "No results for “" + q + "”.";
    else status.textContent = count + (fallback ? ", none with all the words" : "") + (years ? "" : ".");
    if (years) status.insertAdjacentHTML("beforeend", "&ensp;" + years.chart);
    var page = SearchQuery.target(parse(q), pages);
    var url = page && (page.filter ? first && hitUrl(first) : pageUrl(page.slug));
    status.dataset.query = q;
    if (url) {
      status.insertAdjacentHTML("beforeend", "&ensp;" + openLink(url, page));
    }
  }

  // Instead of the count while the last word of the query is only a letter yet, which is not
  // searched for: what Enter does.
  function showWaiting() {
    var page = named();
    status.innerHTML = page && !page.filter ? openLink(pageUrl(page.slug), page) : "Press Enter to search for “" + esc(query()) + "”.";
  }

  function openLink(url, page) {
    return '<a class="search-open" href="' + esc(url) + '" title="Press Enter">Open ' + esc(page.label) + "&nbsp;↵</a>";
  }

  // The page of a document or work in the language searched.
  function pageUrl(slug) {
    return (currentLang() === "en" ? "/en/" : "/") + slug + "/";
  }

  function hitUrl(hit) {
    return pageUrl(hit.doc.toLowerCase()) + "#" + hit.fragment;
  }

  // The document, work or remark that the query names, or null.
  function named() {
    try {
      return SearchQuery.target(parse(query()), pages);
    } catch (err) {
      if (err instanceof SearchQuery.QueryError) return null; // runQuery shows its message
      throw err;
    }
  }

  // Enter: open the page of the document, work or remark that the query names (in a new tab
  // with Ctrl or ⌘), or else search at once.
  function openOrSearch(newTab) {
    var page = named();
    function open(url) {
      if (newTab) window.open(url, "_blank");
      else location.href = url;
    }
    if (page && !page.filter) return open(pageUrl(page.slug));
    var shown = page && status.dataset.query === query() && status.querySelector(".search-open");
    if (shown) return open(shown.href);
    runQuery();
    if (!page) return;
    var asked = query();
    ask([{ q: "", filter: [page.filter] }], { filter: langFilter(), limit: 1, sort: ["order_name:asc"], attributesToRetrieve: ["doc", "fragment"] })
      .then(function (data) {
        if (data.hits.length && query() === asked) open(hitUrl(data.hits[0]));
      })
      .catch(function () {}); // runQuery says that the search is unavailable
  }

  // No search: no results, and the map (if any) without marks.
  function clear() {
    list = null;
    if (!configured) return;
    status.textContent = "";
    results.innerHTML = "";
    lightboxes.innerHTML = "";
    if (more) more.hidden = true;
    unmark();
    if (embedded) showPageMap(true);
    else mapBox.hidden = true;
    place();
  }

  // The end of the results ("Show more results", "Clear results"), only while searching:
  // after the list, or after the map. On the home page that map is drawn inside the search,
  // above the end; on the Nachlass Map it is the page's own, after the search, so the end is
  // moved below it (and back for the list). The count of the results (status) stays above them,
  // whether a list or a map.
  function place() {
    if (!end) return;
    end.hidden = !query();
    var m = embedded && currentView() !== "list" && mapEl();
    if (m) m.after(end);
    else if (end.parentNode !== root) root.insertBefore(end, lightboxes);
  }

  // --- As list -----------------------------------------------------------------------------

  var PAGE = 100;
  var list = null; // the current list: {q, page, strategy}
  var boxes = {}; // facsimile lightboxes already on the page

  // One page of the list (with a matching strategy, see allOrSome). The first also counts
  // the documents and the years with hits (facets).
  function listPage(q, page, strategy) {
    var body = {
      matchingStrategy: strategy,
      hitsPerPage: PAGE,
      page: page,
      filter: langFilter(),
      sort: ["order_" + currentOrder() + ":asc"],
      attributesToHighlight: ["content"],
      attributesToCrop: SearchQuery.isWordless(parse(q)) ? [] : ["content"],
      cropLength: 40,
      highlightPreTag: OPEN,
      highlightPostTag: CLOSE,
    };
    if (page === 1) body.facets = ["doc", "years"];
    return find(q, body).catch(function (err) {
      // An index without the fields for these (before its next reindex): by relevance only, and
      // without the years.
      if (err.status !== 400) throw err;
      delete body.sort;
      if (body.facets) body.facets = ["doc"];
      return find(q, body);
    });
  }

  function appendList(data) {
    var hits = data.hits || [];
    var lbs = "";
    hits.forEach(function (hit) {
      var fid = facId(hit);
      if (fid && !boxes[fid]) {
        boxes[fid] = 1;
        lbs += lightboxHtml(fid, hit.image_url);
      }
    });
    results.insertAdjacentHTML("beforeend", hits.map(resultHtml).join(""));
    lightboxes.insertAdjacentHTML("beforeend", lbs);
    if (more) more.hidden = data.page >= data.totalPages;
  }

  function showList(q, data) {
    if (embedded) showPageMap(false);
    else mapBox.hidden = true;
    results.hidden = false;
    results.innerHTML = "";
    lightboxes.innerHTML = "";
    boxes = {};
    list = { q: q, page: 1, strategy: data.fallback ? "frequency" : "all" };
    var counts = data.facetDistribution || {};
    showCount(q, data.totalHits, Object.keys(counts.doc || {}).length, counts.years || {}, data.fallback, (data.hits || [])[0]);
    if (!data.totalHits) {
      if (more) more.hidden = true;
      return;
    }
    appendList(data);
  }

  if (more) {
    more.querySelector("button").addEventListener("click", function () {
      if (!list) return;
      var mine = list;
      more.hidden = true;
      listPage(mine.q, mine.page + 1, mine.strategy)
        .then(function (data) {
          if (list !== mine) return; // another search or ordering since
          mine.page = data.page;
          appendList(data);
        })
        .catch(function () {
          if (list === mine) status.textContent = "Search is temporarily unavailable.";
        });
    });
  }

  // Clear the search (on the home page this shows the rest of the page again, style.css)
  // and glide back to the search box, ready for the next search.
  var clearButton = root.querySelector(".search-clear button");
  if (clearButton) {
    clearButton.addEventListener("click", function () {
      setQuery("");
      syncUrl();
      runQuery("");
      var still = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
      window.scrollTo({
        top: Math.max(0, input.getBoundingClientRect().top + window.scrollY - 64),
        behavior: still ? "auto" : "smooth",
      });
      input.focus({ preventScroll: true });
    });
  }

  // --- As map / As bars --------------------------------------------------------------------

  // The map: the page's own on the Nachlass Map, otherwise drawn below the results.
  function mapEl() {
    return embedded ? document.querySelector(".map-page > .map") : mapBox.querySelector(".map");
  }

  // The page's map is hidden for the list.
  function showPageMap(on) {
    var m = mapEl();
    if (m) m.hidden = !on;
  }

  // The map's data and (on the home page) styles, loaded on first use. The home page's
  // blocks are built once (every remark, as on /map/); each search only marks its hits, and
  // an ordering only rearranges the documents.
  var mapData = null;
  var dataReady = null;
  var mapReady = null;
  var blocks = {}; // document -> heading id -> its block
  var marked = [];

  function loadData() {
    if (!dataReady) {
      dataReady = fetch(root.dataset.map).then(function (r) {
        if (!r.ok) throw new Error("HTTP " + r.status);
        return r.json();
      });
      dataReady.then(function (D) { mapData = D; }, function () { dataReady = null; });
    }
    return dataReady;
  }

  function loadMap() {
    if (mapReady) return mapReady;
    if (embedded) {
      mapReady = loadData().then(function (D) {
        indexBlocks(D);
        return D;
      });
    } else {
      var css = new Promise(function (resolve) {
        var link = document.createElement("link");
        link.rel = "stylesheet";
        link.href = "/css/map.css";
        link.onload = link.onerror = resolve;
        document.head.appendChild(link);
      });
      mapReady = Promise.all([loadData(), css]).then(function (all) {
        buildMap(all[0]);
        return all[0];
      });
    }
    mapReady.catch(function () { mapReady = null; }); // try again with the next search
    return mapReady;
  }

  // The markup of /map/ (tools/map/map.py, render_map): per document its sigil, then its
  // blocks in columns of four.
  function buildMap(D) {
    var out = [];
    Object.keys(D.anchors).forEach(function (doc) {
      var anchors = D.anchors[doc];
      var cols = "";
      for (var j = 0; j < anchors.length; j += 4) {
        var col = "";
        for (var i = j; i < Math.min(j + 4, anchors.length); i++) {
          col += '<i data-t="' + esc(doc + "," + D.refs[doc][i]) + '"></i>';
        }
        cols += '<span class="c">' + col + "</span>";
      }
      out.push(
        '<span class="d" data-doc="' + esc(doc) + '">' +
          '<a class="l" href="/' + esc(doc.toLowerCase()) + '/" data-t="' + esc(D.info[doc] || doc) + '">' +
          esc(doc.replace(/^(Ms|Ts)-/, "")) + "</a>" + cols + "</span>"
      );
    });
    mapBox.innerHTML = '<div class="map js">' + out.join(" ") + "</div>";
    indexBlocks(D);
    layout();
    arrange(currentOrder());
  }

  function indexBlocks(D) {
    blocks = {};
    marked = [];
    var m = mapEl();
    if (!m) return;
    m.querySelectorAll(".d").forEach(function (d) {
      var doc = d.dataset.doc;
      var ids = D.anchors[doc] || [];
      var places = {};
      ids.forEach(function (id, i) { places[id] = i; });
      blocks[doc] = { all: d.querySelectorAll(".c > i"), places: places };
    });
  }

  // The map's layout: documents running on like text (As map) or one per line (As bars).
  function layout() {
    var m = mapEl();
    if (m) m.classList.toggle("bars", currentView() === "bars");
  }

  // Arrange the documents in an ordering, a group's label (a year, Manuscripts/Typescripts,
  // a format) before its first document (the static pages are in date order).
  function arrange(order) {
    var m = mapEl();
    if (!m || !mapData) return;
    var docs = {};
    m.querySelectorAll(".d").forEach(function (d) { docs[d.dataset.doc] = d; });
    m.querySelectorAll(".g").forEach(function (g) { g.remove(); });
    var frag = document.createDocumentFragment();
    var long = false;
    mapData.orders[order].forEach(function (group) {
      group[1].forEach(function (name, k) {
        var d = docs[name];
        if (!d) return;
        if (k === 0) {
          var g = document.createElement("b");
          g.className = "g";
          g.textContent = group[0];
          if (group[0].length > 4) {
            g.className += " long"; // rotated along the divider in the bars layout
            long = true;
          }
          d.insertBefore(g, d.firstChild);
        }
        frag.appendChild(d);
        frag.appendChild(document.createTextNode(" "));
      });
    });
    m.textContent = "";
    m.appendChild(frag);
    m.classList.toggle("long-groups", long);
  }

  function rearrange() {
    if (embedded && currentOrder() === "date" && !mapData) return; // as the page is
    loadMap().then(function () { arrange(currentOrder()); });
  }

  if (mapBox) {
    // A block links to its remark, a sigil to its document, in the language searched (on the
    // Nachlass Map, js/map.js does this).
    mapBox.addEventListener("click", function (e) {
      var a = e.target.closest(".l");
      if (a) {
        if (currentLang() === "en") a.href = "/en" + a.getAttribute("href").replace(/^\/en/, "");
        return;
      }
      var b = e.target.closest(".c > i");
      if (!b || !mapData) return;
      var d = b.closest(".d");
      var i = Array.prototype.indexOf.call(d.querySelectorAll(".c > i"), b);
      location.href = (currentLang() === "en" ? "/en/" : "/") + d.dataset.doc.toLowerCase() + "/#" + mapData.anchors[d.dataset.doc][i];
    });
    // Popovers near the right edge of the window open to the left (as in js/map.js).
    mapBox.addEventListener("mouseover", function (e) {
      var el = e.target.closest(".c > i, .l");
      if (el) el.classList.toggle("left", el.getBoundingClientRect().left > window.innerWidth - 420);
    });
  }

  // Every hit (the index's maxTotalHits is above the number of remarks, see
  // tools/search-index), and of each only where it is and its years: no snippets or highlights.
  function allHits(q, strategy) {
    return find(q, {
      matchingStrategy: strategy,
      limit: 200000,
      filter: langFilter(),
      attributesToRetrieve: ["doc", "fragment", "years"],
    });
  }

  function unmark() {
    marked.forEach(function (b) { b.className = ""; });
    marked = [];
  }

  // How dense the hits are around each of a document's remarks (hit: 1 or 0 for each): every hit
  // counts, the less the further away it is. A remark that is no hit counts only as far as there
  // are hits on both sides of it, so that nothing shows around a lone hit.
  var FADE = Math.exp(-1 / 8); // a hit 8 remarks away counts about a third

  function density(hit) {
    var n = hit.length, before = [0], after = [];
    for (var i = 1; i < n; i++) before[i] = (before[i - 1] + hit[i - 1]) * FADE;
    after[n - 1] = 0;
    for (i = n - 2; i >= 0; i--) after[i] = (after[i + 1] + hit[i + 1]) * FADE;
    return hit.map(function (h, i) { return h ? 1 + before[i] + after[i] : 2 * Math.min(before[i], after[i]); });
  }

  // Mark the hits on the map, docs being a list of {all: a document's blocks, hit: as above}.
  // The peach is how dense the hits are around a remark, compared with the densest place of this
  // search (p1 to p10 in map.css); hits have at least some. A hit's block is ½ dark + ½ · the
  // share of hits among the NEAR remarks on either side (s5 to s10). tools/map/map.py marks the
  // home page's preview in the same way.
  // `few`, 0 to 1: how much more the hits stand out than that, to be found among all the remarks
  // if there are few: darker, and on a disc.
  var NEAR = 5;

  function fewness(hits) {
    // 1 up to 30 hits, then less and less (as the logarithm falls), 0 from 600 hits.
    return Math.max(0, Math.min(1, Math.log(600 / hits) / Math.log(600 / 30)));
  }

  function mark(docs, few) {
    var dense = docs.map(function (d) { return density(d.hit); });
    var most = 0;
    dense.forEach(function (d) { d.forEach(function (v) { most = Math.max(most, v); }); });
    docs.forEach(function (d, k) {
      d.hit.forEach(function (h, i) {
        var peach = Math.max(h, Math.round((10 * dense[k][i]) / most));
        if (!peach) return;
        var name = "near";
        if (h) {
          var around = d.hit.slice(Math.max(0, i - NEAR), i).concat(d.hit.slice(i + 1, i + 1 + NEAR));
          var share = around.length ? around.reduce(function (a, b) { return a + b; }) / around.length : 0;
          name = "hit s" + Math.round(5 + 5 * Math.max(share, few));
        }
        d.all[i].className = name + " p" + peach;
        marked.push(d.all[i]);
      });
    });
  }

  function showMap(q, data) {
    unmark();
    var hits = data.hits || [];
    var few = fewness(hits.length);
    var docs = {}; // document -> the places of its hits
    var dates = {}; // "1930" or "1930-1931" -> how many hits
    hits.forEach(function (hit) {
      if (hit.years) dates[hit.years] = (dates[hit.years] || 0) + 1;
      var places = docs[hit.doc] || (docs[hit.doc] = []);
      var i = blocks[hit.doc] ? blocks[hit.doc].places[hit.fragment] : undefined;
      if (i !== undefined) places.push(i);
    });
    mark(Object.keys(docs).filter(function (doc) { return blocks[doc]; }).map(function (doc) {
      var hit = Array.from(blocks[doc].all, function () { return 0; });
      docs[doc].forEach(function (i) { hit[i] = 1; });
      return { all: blocks[doc].all, hit: hit };
    }), few);
    var map = mapEl();
    if (map) {
      map.classList.toggle("few", few > 0);
      map.style.setProperty("--ring", 1 + 2 * few + "px");
    }
    list = null;
    results.hidden = true;
    results.innerHTML = "";
    lightboxes.innerHTML = "";
    if (more) more.hidden = true;
    if (embedded) showPageMap(true);
    else mapBox.hidden = false;
    showCount(q, hits.length, Object.keys(docs).length, dates, data.fallback, hits[0]);
  }

  // --- Searching ---------------------------------------------------------------------------

  // A link to a search ending in #search (the examples on /search-syntax/) glides down to it
  // once its results are shown: before them the page may be too short to scroll that far
  // (while searching, the rest of the home page is hidden). No element has that id, so the
  // browser itself does not jump there first.
  var glide = window.location.hash === "#search";

  function glideToSearch() {
    var still = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    window.scrollTo({
      top: Math.max(0, root.getBoundingClientRect().top + window.scrollY - 32),
      behavior: still ? "auto" : "smooth",
    });
  }

  var latest = 0;
  function runQuery() {
    var q = query();
    place();
    if (!q) {
      latest++; // cancel any in-flight render
      clear();
      return;
    }
    var seq = ++latest;
    var asMap = root.dataset.map && currentView() !== "list";
    Promise.resolve()
      .then(function () {
        if (!asMap) return allOrSome(q, function (s) { return listPage(q, 1, s); });
        return Promise.all([allOrSome(q, function (s) { return allHits(q, s); }), loadMap()]).then(function (r) { return r[0]; });
      })
      .then(function (data) {
        if (seq !== latest) return;
        if (asMap) showMap(q, data);
        else showList(q, data);
        if (glide) glideToSearch();
        glide = false;
        if (q !== query() && SearchQuery.isUnfinished(input.value, pages)) showWaiting(); // typed since
      })
      .catch(function (err) {
        if (seq === latest) {
          status.textContent = err instanceof SearchQuery.QueryError ? err.message : "Search is temporarily unavailable.";
          results.innerHTML = "";
          if (more) more.hidden = true;
          unmark();
        }
      });
  }

  // The current option of a switcher (style.css: .switch[aria-current]).
  function setCurrent(button, on) {
    if (on) button.setAttribute("aria-current", "true");
    else button.removeAttribute("aria-current");
  }

  function setLang(lang) {
    for (var j = 0; j < langButtons.length; j++) {
      setCurrent(langButtons[j], langButtons[j].dataset.lang === lang);
    }
  }

  function setView(view) {
    for (var j = 0; j < viewButtons.length; j++) {
      setCurrent(viewButtons[j], viewButtons[j].dataset.view === view);
    }
  }

  function setOrder(order) {
    for (var j = 0; j < orderButtons.length; j++) {
      setCurrent(orderButtons[j], orderButtons[j].dataset.order === order);
    }
  }

  // Keep the query, the language, the ordering and the view in the URL (like any search
  // parameter), so a search is fully shareable; the query and language only with a query.
  function syncUrl() {
    var url = new URL(window.location.href);
    var q = query();
    if (q) {
      url.searchParams.set("q", q);
      url.searchParams.set("lang", currentLang());
    } else {
      url.searchParams.delete("q");
      url.searchParams.delete("lang");
    }
    if (currentOrder() !== defaultOrder) url.searchParams.set("order", currentOrder());
    else url.searchParams.delete("order");
    if (currentView() !== defaultView) url.searchParams.set("view", currentView());
    else url.searchParams.delete("view");
    // On the home page a bare ordering or view (without a query) is not worth a URL.
    if (!q && !embedded) {
      url.searchParams.delete("order");
      url.searchParams.delete("view");
    }
    window.history.replaceState(history.state, "", url);
    markViews();
  }

  // In the Nachlass Map's list of searches, the ready-made one that the query is counts as the
  // current one; with any other query (or a changed one) that is "Search".
  function markViews() {
    if (!embedded) return;
    var links = Array.prototype.slice.call(document.querySelectorAll(".map-views a"));
    var current = links.filter(function (a) { return a.dataset.preset && a.dataset.preset === query(); })[0] ||
      links.filter(function (a) { return a.getAttribute("href") === "/map/"; })[0];
    links.forEach(function (a) {
      if (a === current) a.setAttribute("aria-current", "page");
      else a.removeAttribute("aria-current");
    });
  }

  if (input) {
    var timer;
    input.addEventListener("input", function () {
      if (/[\r\n]/.test(input.value)) { // pasted lines
        var at = input.selectionStart;
        input.value = input.value.replace(/[\r\n]/g, " ");
        input.setSelectionRange(at, at);
      }
      fit();
      clearTimeout(timer);
      timer = setTimeout(function () {
        if (SearchQuery.isUnfinished(input.value, pages)) {
          markViews();
          showWaiting(); // the results so far stay
          return;
        }
        syncUrl();
        runQuery();
      }, 300);
    });
    window.addEventListener("resize", fit);
    input.addEventListener("keydown", function (e) {
      if (e.isComposing) return;
      if (e.key === "Escape" && input.value) {
        clearTimeout(timer);
        setQuery("");
        syncUrl();
        runQuery();
      }
      // During the tour, Enter goes to its next step (js/tour.js).
      if (e.key !== "Enter" || document.querySelector(".tour")) return;
      e.preventDefault();
      if (e.repeat || e.altKey || e.shiftKey) return;
      clearTimeout(timer);
      syncUrl();
      openOrSearch(e.metaKey || e.ctrlKey);
    });
  }

  for (var i = 0; i < langButtons.length; i++) {
    langButtons[i].addEventListener("click", function () {
      if (this.hasAttribute("aria-current")) return;
      setLang(this.dataset.lang);
      syncUrl();
      runQuery();
    });
  }

  for (var k = 0; k < viewButtons.length; k++) {
    viewButtons[k].addEventListener("click", function () {
      if (this.hasAttribute("aria-current")) return;
      var wasList = currentView() === "list";
      setView(this.dataset.view);
      syncUrl();
      layout();
      // Between map and bars only the layout changes.
      if (wasList || this.dataset.view === "list") runQuery();
    });
  }

  for (var o = 0; o < orderButtons.length; o++) {
    orderButtons[o].addEventListener("click", function () {
      if (this.hasAttribute("aria-current")) return;
      setOrder(this.dataset.order);
      syncUrl();
      // The map's documents are rearranged (its marks stay); the list is searched again.
      if (currentView() === "list" && query()) runQuery();
      else rearrange();
    });
  }

  // A query from the Nachlass Map's list of searches, or from the history (js/map.js).
  document.addEventListener("map:query", function (e) {
    if (!input) return;
    clearTimeout(timer);
    setQuery(e.detail.q);
    setLang(e.detail.lang || "de");
    syncUrl();
    runQuery();
  });

  // Reveal the UI (it is hidden so the no-JS message shows when JS is unavailable).
  root.hidden = false;
  var params = new URLSearchParams(window.location.search);
  var initialLang = params.get("lang");
  if (initialLang === "de" || initialLang === "en") setLang(initialLang);
  var initialOrder = params.get("order");
  if (initialOrder === "name" || initialOrder === "date" || initialOrder === "format") setOrder(initialOrder);
  var initialView = params.get("view");
  for (var v = 0; v < viewButtons.length; v++) {
    if (viewButtons[v].dataset.view === initialView) setView(initialView);
  }
  if (embedded) {
    layout();
    rearrange();
  }
  if (input && params.get("q")) {
    setQuery(params.get("q"));
    markViews();
    runQuery();
  } else if (glide && input) {
    // Enter on a page without a search box leads here (js/launcher.js).
    glideToSearch();
    input.focus({ preventScroll: true });
  }
})();
