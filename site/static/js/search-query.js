// The search's query language (explained to readers on /search-syntax/, search-syntax.md):
// what a query typed into the search box asks of the index, and the page it names, if any.
// Without the page or the network, so that tools/search_query_test.js can check it.
//
//   Übersicht Darstellung    every word (the last one also as the beginning of a word)
//   "nach der Regel"         exactly this
//   *spiel, "Regel folg*"    any letters in place of the *
//   -Wort                    without it (also before a phrase, has:, in: …)
//   has:maths                what a remark has besides words
//   mark:slash               a mark in its margin (the Reading text's; /marginal-marks/)
//   in:Ms-114, in:PI         where it is; a document, page or remark also without in:
//   in:published             in any work
//   version:PI               in a work, or another version of a remark that is
//   OR, |                    between alternatives
(function (root) {
  "use strict";

  // The index ignores no words, so that phrases are exact. Outside phrases these are left out.
  var COMMON = " der die das den dem des ein eine einer und oder the a an and or of to ";

  var HAS = { maths: "maths", math: "maths", logic: "logic", music: "music", drawing: "drawing", drawings: "drawing" };

  // The marks by their ids (marginal-marks/reference.tsv).
  var MARKS = (" slash double-slash reverse pointed cross crossed-double grid loop-return upright dash plus kringel" +
    " tick double-tick v insertion-v barred-v asterisk long-s barred-s small-s question dotted-s wavy number-point" +
    " capital-a c k ll u marked-u ");

  // Sigla of works that are words in lower case ("war", the "z" of "z.B."): these name
  // the work only in capitals, the others also in lower case.
  var WORDS = { war: 1, z: 1 };

  var ROMAN = { i: 1, ii: 2, iii: 3, iv: 4, v: 5, vi: 6, vii: 7, viii: 8 };

  // The most searches a query may take (each word that a * stands for is one).
  var LIMIT = 1000;

  // A query that can't be answered, with a message for the reader.
  class QueryError extends Error {}

  function quote(s) {
    return '"' + String(s).replace(/["\\]/g, "") + '"';
  }

  function fold(s) {
    return s.toLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g, "");
  }

  // --- Places ------------------------------------------------------------------------------

  var DOC = "(?:ms|ts)[- ]?\\d{3}[a-z]?\\d?";
  // After the document's comma: remarks ("1[2]", "1[2]et2[1]"; a space may precede them), or a
  // page ("1", "12r").
  var REMARKS = "\\s?[\\w-]+\\[\\d+\\][^\\s|\"]*";
  var PLACE = new RegExp("^(" + DOC + ")(?:,(" + REMARKS + "|[\\w-]*))?$", "i");

  // A document, page, remark, work or part of a work, or "published" (any work), or null. `pages` are the slugs of the
  // site's documents and works ("ms-114", "w-rfm-3").
  function place(s, pages) {
    s = s.trim();
    if (/^(ms|ts)$/i.test(s)) return { type: s[0].toUpperCase() + "s" };
    if (/^published$/i.test(s)) return { published: true };
    var m = PLACE.exec(s);
    if (m) {
      var name = m[1].replace(/[- ]/, "").toLowerCase();
      var slug = name.slice(0, 2) + "-" + name.slice(2);
      var doc = { doc: slug[0].toUpperCase() + slug.slice(1), slug: slug };
      var at = (m[2] || "").trim();
      if (at.indexOf("[") > 0) doc.remarks = at.replace(/(\](?:\.\d+)?)et/gi, "$1 ").split(" ");
      else if (at) doc.page = at;
      return doc;
    }
    var parts = s.toLowerCase().replace(/^w-/, "").split(/[\s,.-]+/).filter(Boolean);
    if (!parts.length) return null;
    var work = "w-" + parts.map(function (p, i) { return i && ROMAN[p] ? ROMAN[p] : p; }).join("-");
    var known = pages.some(function (p) { return p === work || p.indexOf(work + "-") === 0; });
    return known ? { work: work, slug: work } : null;
  }

  // Whether one of the works in a field of the index is this one, or a part of it, or any.
  function workFilter(field, p) {
    if (p.published) return field + " EXISTS";
    return "(" + field + " = " + quote(p.work) + " OR " + field + " STARTS WITH " + quote(p.work + "-") + ")";
  }

  function placeFilter(p) {
    if (p.type) return "doctype = " + quote(p.type);
    if (p.work || p.published) return workFilter("works.page", p);
    // "Ts-227" is Ts-227a and Ts-227b.
    var filter = "(doc = " + quote(p.doc) + " OR doc STARTS WITH " + quote(p.doc) + ")";
    if (p.remarks) {
      // The edition divides a few remarks: "110b[1]" is 110b[1] and 110b[1].2.
      p.remarks.forEach(function (r) {
        filter += " AND (page_refs = " + quote(r) + " OR page_refs STARTS WITH " + quote(r + ".") + ")";
      });
    } else if (p.page) {
      // Page 12 of a document whose leaves are numbered is 12r and 12v.
      var sides = /^\d+$/.test(p.page) ? ["", "r", "v", "a", "b"] : [""];
      filter += " AND (" + sides.map(function (x) { return "page_refs STARTS WITH " + quote(p.page + x + "["); }).join(" OR ") + ")";
    }
    return "(" + filter + ")";
  }

  // --- Reading a query ---------------------------------------------------------------------

  // A bar, a document (with its page or remark), or a word or phrase, the last two with a "-"
  // and "in:", "has:", "mark:" or "version:" before them. An unclosed quote runs to the end.
  var TOKEN = new RegExp(
    "\\s*(?:(\\|)|(-?)(in:|has:|mark:|version:)?(?:(" + DOC + "(?:," + REMARKS + "|,[\\w-]*)?)(?=$|[\\s|])|(\"[^\"]*(?:\"|$)|[^\\s|\"]+)))", "iy");

  // The work that the query is just the name of, or null.
  function wholeWork(q, pages) {
    var alone = q.trim();
    var word = WORDS[alone.toLowerCase()] && alone !== alone.toUpperCase();
    var whole = /^[a-z][a-z0-9 .-]*$/i.test(alone) && !word ? place(alone, pages) : null;
    return whole && whole.work ? whole : null;
  }

  // Whether the word being typed has only its first letter yet, which is too early to search for
  // it. With a space after it, a letter is a word of its own (p, q); in "LW I" it completes the
  // name of a work.
  function isUnfinished(q, pages) {
    return /(^|[\s|])-?"?[\p{L}\p{N}]$/u.test(q) && (q.trim().length === 1 || !wholeWork(q, pages));
  }

  // The query as alternatives, each a list of terms:
  // { not, text: '"a phrase"' or 'word' }, or { not, filter } with what it asks of the index's
  // other fields, and for in: also { in: place }.
  function parse(q, pages) {
    var whole = wholeWork(q, pages);
    if (whole) return [[{ in: whole, filter: placeFilter(whole) }]];

    var alternatives = [[]];
    var m;
    TOKEN.lastIndex = 0;
    while (TOKEN.lastIndex < q.length && (m = TOKEN.exec(q))) {
      var key = (m[3] || "").toLowerCase();
      var text = m[4] || m[5];
      if (!key && /^(in|has|mark|version):$/i.test(text)) {
        key = text.toLowerCase(); // nothing after it (yet)
        text = "";
      }
      if (m[1] || (text === "OR" && !key && !m[2])) {
        alternatives.push([]);
        continue;
      }
      var term = { not: !!m[2] };
      var value = text.replace(/"/g, "").trim();
      if (key === "has:") {
        var kind = HAS[value.toLowerCase()];
        if (kind) term.filter = "has = " + quote(kind);
        else throw new QueryError("“has:” finds remarks with maths, logic, music, or a drawing, e.g. “has:maths”.");
      } else if (key === "mark:") {
        var mark = value.toLowerCase().replace(/\s+/g, "-");
        if (mark && MARKS.indexOf(" " + mark + " ") >= 0) term.filter = "marks = " + quote(mark);
        else throw new QueryError("“mark:” finds remarks with a mark in the margin, e.g. “mark:slash” or “mark:cross”. The page on marginal marks lists them all.");
      } else if (key === "version:") {
        var work = place(value, pages);
        if (work && (work.work || work.published)) term.filter = workFilter("versions", work);
        else throw new QueryError("“version:” finds the remarks of a work and their other versions, e.g. “version:PI”.");
      } else if (key === "in:" || m[4]) {
        term.in = place(value, pages);
        if (term.in) term.filter = placeFilter(term.in);
        else throw new QueryError("“in:” finds remarks in a document or work, e.g. “in:Ms-114” or “in:PI”.");
      } else {
        if (!value) continue;
        term.text = text[0] === '"' ? quote(value) : text;
      }
      alternatives[alternatives.length - 1].push(term);
    }
    return alternatives.filter(function (a) { return a.length; });
  }

  // --- Wildcards ---------------------------------------------------------------------------

  function hasStar(term) {
    return !!term.text && term.text.indexOf("*") >= 0;
  }

  // Every way to read a word or phrase with *, as phrases (which the index finds exactly).
  function expand(text, words) {
    var phrases = [[]];
    text.replace(/"/g, "").split(/[\s-]+/).filter(Boolean).forEach(function (part) {
      var found = [part];
      if (part.indexOf("*") >= 0) {
        if (part.replace(/\*/g, "").length < 2) {
          throw new QueryError("“" + part + "” finds too many words. Use at least two letters with the *.");
        }
        var pattern = new RegExp("^" + fold(part).split("*").map(function (s) {
          return s.replace(/[.+?^${}()|[\]\\]/g, "\\$&");
        }).join(".*") + "$");
        found = words.filter(function (w) { return pattern.test(w); });
      }
      if (phrases.length * found.length > LIMIT) {
        throw new QueryError("“" + part + "” finds too many words (" + found.length.toLocaleString("en") + "). Add a letter or two.");
      }
      var next = [];
      phrases.forEach(function (p) { found.forEach(function (w) { next.push(p.concat(w)); }); });
      phrases = next;
    });
    return phrases.map(function (p) { return quote(p.join(" ")); });
  }

  // --- What to ask the index ---------------------------------------------------------------

  // The searches for a query, [{ q, filter }], whose results together are the query's. `words`:
  // the word list, needed if a term has a * (needsWords). `loose`: words may be left out to
  // find something, which the index never does with what is in quotes.
  function searches(alternatives, words, loose) {
    var out = [];
    alternatives.forEach(function (terms) {
      var texts = terms.filter(function (t) { return t.text; });
      var last = texts.length - 1;
      var filter = [];
      terms.forEach(function (t) {
        if (t.filter) filter.push((t.not ? "NOT " : "") + t.filter);
      });
      var qs = [""];
      texts.forEach(function (t, i) {
        var add;
        if (hasStar(t)) {
          add = expand(t.text, words);
          if (t.not) add = [add.map(function (w) { return "-" + w; }).join(" ")];
        } else if (!t.not && i < last && COMMON.indexOf(" " + t.text.toLowerCase() + " ") >= 0) {
          return;
        } else if (!t.not && !loose && /^[\p{L}\p{N}]$/u.test(t.text)) {
          add = [quote(t.text)]; // as a word, not as the beginning of one
        } else {
          add = [(t.not ? "-" : "") + t.text];
        }
        if (qs.length * add.length > LIMIT) {
          throw new QueryError("The words with a * find too many combinations. Use fewer, or add letters.");
        }
        var next = [];
        qs.forEach(function (q) { add.forEach(function (a) { next.push((q + " " + a).trim()); }); });
        qs = next;
      });
      qs.forEach(function (q) { out.push({ q: q, filter: filter }); });
    });
    if (out.length > LIMIT) throw new QueryError("The words with a * find too many words. Use fewer, or add letters.");
    return out;
  }

  // Whether leaving out words could find something where all of them together don't.
  function hasLooseWords(alternatives) {
    return alternatives.some(function (terms) {
      return terms.filter(function (t) { return t.text && !t.not && t.text[0] !== '"' && !hasStar(t); }).length > 1;
    });
  }

  // --- The page a query names --------------------------------------------------------------

  function label(p) {
    if (p.doc) return p.doc + (p.remarks ? "," + p.remarks.join("et") : p.page ? "," + p.page : "");
    var names = Object.keys(ROMAN);
    return p.work.split("-").slice(1).map(function (s, i) {
      if (i === 1 && names[s - 1]) return names[s - 1].toUpperCase();
      return s === "app" ? "App." : s === "ms" ? "Ms" : s.toUpperCase();
    }).join(" ").replace(/Ms (?=\d)/, "Ms-");
  }

  // If the query is just one place that has a page: { label, slug } and, for a remark or the
  // page of a document, `filter`, which finds it.
  function target(alternatives, pages) {
    var term = alternatives.length === 1 && alternatives[0].length === 1 && alternatives[0][0];
    var p = term && !term.not && term.in;
    if (!p || pages.indexOf(p.slug) < 0) return null;
    return { label: label(p), slug: p.slug, filter: p.remarks || p.page ? placeFilter(p) : null };
  }

  // Whether the query only says where to look or for what besides words (in:, has: …): its
  // remarks are shown whole then, as there are no words to show them around.
  function isWordless(alternatives) {
    return alternatives.every(function (terms) {
      return terms.every(function (t) { return !t.text || t.not; });
    });
  }

  root.SearchQuery = {
    QueryError: QueryError,
    parse: parse,
    isWordless: isWordless,
    isUnfinished: isUnfinished,
    needsWords: function (alternatives) {
      return alternatives.some(function (terms) { return terms.some(hasStar); });
    },
    searches: searches,
    hasLooseWords: hasLooseWords,
    target: target,
  };
})(typeof window === "undefined" ? globalThis : window);
