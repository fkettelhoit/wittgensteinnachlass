// The search's query language (site/static/js/search-query.js). Run by `make check-search`:
// node --test tools/search_query_test.js
const test = require("node:test");
const assert = require("node:assert");
require("../site/static/js/search-query.js");
const Q = globalThis.SearchQuery;

const PAGES = ["ms-114", "ms-124", "ts-227a", "ts-227b", "ts-214a1", "w-pi", "w-oc", "w-z", "w-war", "w-rfm", "w-rfm-3", "w-lw", "w-lw-2-ms-169", "w-pg-1-app-4"];
const WORDS = ["folge", "folgen", "farbe", "farben", "grundfarbe", "sprachspiel", "spiel", "schmerz", "zahnschmerz"];

const searches = (q) => Q.searches(Q.parse(q, PAGES), WORDS);
const texts = (q) => searches(q).map((s) => s.q);
const filters = (q) => searches(q).map((s) => s.filter.join(" AND "));
const target = (q) => Q.target(Q.parse(q, PAGES), PAGES);

test("words, phrases and exclusions go to the index as typed", () => {
  assert.deepEqual(texts("Übersicht Darstellung"), ["Übersicht Darstellung"]);
  assert.deepEqual(texts('"nach der Regel" -Spiel'), ['"nach der Regel" -Spiel']);
  assert.deepEqual(texts('"nach der Regel'), ['"nach der Regel"']);
  assert.deepEqual(texts("   "), []);
});

test("common words are left out, but not from phrases or while being typed", () => {
  assert.deepEqual(texts("die Grenzen der Sprache"), ["Grenzen Sprache"]);
  assert.deepEqual(texts('"die Grenzen der Sprache"'), ['"die Grenzen der Sprache"']);
  assert.deepEqual(texts("der"), ["der"]);
});

test("alternatives", () => {
  assert.deepEqual(texts("ab OR bc|cd"), ["ab", "bc", "cd"]);
  assert.deepEqual(texts('"a OR b"'), ['"a OR b"']);
  assert.deepEqual(texts("OR ab OR"), ["ab"]);
  assert.deepEqual(texts("ORt or"), ["ORt or"]);
});

test("a single letter is a word, not the beginning of one", () => {
  assert.deepEqual(texts("p"), ['"p"']);
  assert.deepEqual(texts("Regel ξ"), ['Regel "ξ"']);
  assert.deepEqual(texts("p | -q Regel"), ['"p"', "-q Regel"]);
  assert.deepEqual(texts("Tu"), ["Tu"]);
  assert.deepEqual(Q.searches(Q.parse("Turing p", PAGES), null, true), [{ q: "Turing p", filter: [] }]);
});

test("a word of which only the first letter is typed is unfinished", () => {
  for (const q of ["T", "ξ", "1", "Z", "Turing T", "Farbe | r", "Farbe -r", '"p', '"p und q', "PI R", "Ms 1", "PG I a"]) assert.ok(Q.isUnfinished(q, PAGES), q);
  for (const q of ["", "Tu", "T ", "Turing ", '"p"', "PG I", "in:Z", "Ms-1", "has:m", "p*", "(", "PI"]) assert.ok(!Q.isUnfinished(q, PAGES), q);
});

test("* stands for any letters", () => {
  assert.deepEqual(texts("farb*"), ['"farbe"', '"farben"']);
  assert.deepEqual(texts("*spiel"), ['"sprachspiel"', '"spiel"']);
  assert.deepEqual(texts("*FÄRB*"), ['"farbe"', '"farben"', '"grundfarbe"']);
  assert.deepEqual(texts('"einer Regel folg*"'), ['"einer Regel folge"', '"einer Regel folgen"']);
  assert.deepEqual(texts("rot -farb*"), ['rot -"farbe" -"farben"']);
  assert.deepEqual(texts("*schmerz farb*").length, 4);
  assert.deepEqual(texts("xyz*"), []);
  assert.throws(() => texts("a*"), Q.QueryError);
  assert.ok(Q.needsWords(Q.parse("a OR farb*", PAGES)));
  assert.ok(!Q.needsWords(Q.parse("a b", PAGES)));
});

test("too many words", () => {
  const many = Array.from({ length: 1500 }, (_, i) => "wort" + String.fromCharCode(97 + (i % 26)) + i);
  assert.throws(() => Q.searches(Q.parse("wort*", PAGES), many), /too many/);
});

test("has:", () => {
  assert.deepEqual(searches("Würfel has:drawing"), [{ q: "Würfel", filter: ['has = "drawing"'] }]);
  assert.deepEqual(filters("-has:math"), ['NOT has = "maths"']);
  assert.deepEqual(texts("has:maths OR Zahl"), ["", "Zahl"]);
  for (const q of ["has:cake", "has:", "Farbe has: OR in:"]) assert.throws(() => Q.parse(q, PAGES), Q.QueryError, q);
});

test("in: documents, pages and remarks", () => {
  const ms = '(doc = "Ms-114" OR doc STARTS WITH "Ms-114")';
  for (const q of ["in:Ms-114", "in:ms114", "Ms-114", "ms-114", "MS 114", "ms114"]) assert.deepEqual(filters(q), [`(${ms})`], q);
  const ref = (r) => `(page_refs = "${r}" OR page_refs STARTS WITH "${r}.")`;
  assert.deepEqual(filters("Ms-114,1[2]"), [`(${ms} AND ${ref("1[2]")})`]);
  assert.deepEqual(filters("Ms-114, 1[2]et2[1]"), [`(${ms} AND ${ref("1[2]")} AND ${ref("2[1]")})`]);
  assert.deepEqual(filters("Ms-114,7[7]et8[1].2"), [`(${ms} AND ${ref("7[7]")} AND ${ref("8[1].2")})`]);
  assert.deepEqual(filters("Ms-114,12r"), [`(${ms} AND (page_refs STARTS WITH "12r["))`]);
  assert.match(filters("Ms-114,12")[0], /"12\[" OR .*"12r\[" OR .*"12v\["/);
  assert.deepEqual(filters("Ms-114,"), [`(${ms})`]);
  assert.deepEqual(filters("in:Ts"), ['doctype = "Ts"']);
  assert.deepEqual(searches("Farbe -in:Ms-114"), [{ q: "Farbe", filter: [`NOT (${ms})`] }]);
  assert.deepEqual(texts("Farbe Ms-114"), ["Farbe"]);
});

test("in: works", () => {
  const work = (w) => `(works.page = "${w}" OR works.page STARTS WITH "${w}-")`;
  for (const q of ["in:PI", "in:pi", "PI", "pi"]) assert.deepEqual(filters(q), [work("w-pi")], q);
  for (const q of ["in:RFM-3", "in:RFM-III", 'in:"RFM III"', "RFM III"]) assert.deepEqual(filters(q), [work("w-rfm-3")], q);
  assert.deepEqual(filters("LW II"), [work("w-lw-2")]);
  assert.throws(() => Q.parse("in:nowhere", PAGES), Q.QueryError);
});

test("in: any work", () => {
  assert.deepEqual(filters("in:published"), ["works.page EXISTS"]);
  assert.deepEqual(searches("Regel -in:published"), [{ q: "Regel", filter: ["NOT works.page EXISTS"] }]);
  assert.deepEqual(texts("published"), ["published"]);
});

test("version: works and the other versions of their remarks", () => {
  const work = (w) => `(versions = "${w}" OR versions STARTS WITH "${w}-")`;
  assert.deepEqual(filters("version:PI"), [work("w-pi")]);
  assert.deepEqual(filters("version:rfm-iii"), [work("w-rfm-3")]);
  assert.deepEqual(filters("version:published"), ["versions EXISTS"]);
  assert.deepEqual(filters("version:PI -in:PI"), [`${work("w-pi")} AND NOT (works.page = "w-pi" OR works.page STARTS WITH "w-pi-")`]);
  assert.equal(target("version:PI"), null);
  for (const q of ["version:", "version:Ms-114", "version:Ts", "version:nowhere"]) assert.throws(() => Q.parse(q, PAGES), Q.QueryError, q);
});

test("mark:", () => {
  assert.deepEqual(searches("Regel mark:slash"), [{ q: "Regel", filter: ['marks = "slash"'] }]);
  assert.deepEqual(filters('mark:"Double Slash" -mark:v'), ['marks = "double-slash" AND NOT marks = "v"']);
  for (const q of ["mark:", "mark:double", "mark:heart"]) assert.throws(() => Q.parse(q, PAGES), Q.QueryError, q);
  // Every mark of the edition, and no other.
  const ids = require("node:fs").readFileSync(`${__dirname}/../marginal-marks/reference.tsv`, "utf8").trim().split("\n").slice(1).map((l) => l.split("\t")[0]);
  for (const id of ids) assert.deepEqual(filters("mark:" + id), [`marks = "${id}"`]);
  const source = require("node:fs").readFileSync(`${__dirname}/../site/static/js/search-query.js`, "utf8");
  assert.equal(source.match(/var MARKS = \(([^)]*)\)/)[1].match(/[a-z][a-z-]*/g).length, ids.length);
});

test("words that are also sigla", () => {
  for (const q of ["war", "War"]) assert.deepEqual(texts(q), [q]);
  assert.deepEqual(texts("z"), ['"z"']);
  assert.equal(target("WAR").slug, "w-war");
  assert.equal(target("Z").slug, "w-z");
  // Only when they stand alone.
  assert.deepEqual(texts("PI Regel"), ["PI Regel"]);
});

test("the page a query names", () => {
  assert.deepEqual(target("oc"), { label: "OC", slug: "w-oc", filter: null });
  assert.equal(target("rfm iii").label, "RFM III");
  assert.equal(target("PG I App 4").label, "PG I App. 4");
  assert.equal(target("ms 124").label, "Ms-124");
  assert.equal(target("Ms-124,1[2]").label, "Ms-124,1[2]");
  assert.match(target("Ms-124,1[2]").filter, /page_refs = "1\[2\]"/);
  // No page of their own, or more than one place.
  for (const q of ["Ts-227", "LW II", "Ms-999", "Farbe Ms-124", "-in:PI", "in:PI OR in:OC", "in:Ts"]) assert.equal(target(q), null, q);
});

test("queries without words show whole remarks", () => {
  for (const q of ["Ms-114", "has:drawing -Farbe", "in:PI OR has:music", "mark:slash version:PI"]) assert.ok(Q.isWordless(Q.parse(q, PAGES)), q);
  for (const q of ["Farbe", "in:PI Farbe", "in:PI OR Farbe"]) assert.ok(!Q.isWordless(Q.parse(q, PAGES)), q);
});

test("when words may be left out to find something", () => {
  assert.ok(Q.hasLooseWords(Q.parse("a b", PAGES)));
  for (const q of ["a", '"a b" c', "a farb*", "a in:PI"]) assert.ok(!Q.hasLooseWords(Q.parse(q, PAGES)), q);
});
