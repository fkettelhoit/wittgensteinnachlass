# Search Syntax

The search ignores capitalization and accents (e.g. “ubersicht” finds “Übersicht”) and tolerates small typos in longer words. Click an example to try it.

<dl class="syntax">
<dt><a href="/?q=%C3%BCbersicht#search">übersicht</a></dt><dd>Remarks with “Übersicht”, and also with longer words like “übersichtlich” or “Übersichtlichkeit”.</dd>
<dt><a href="/?q=%C3%BCbersichtliche%20Darstellung#search">übersichtliche Darstellung</a></dt><dd>Remarks with both “übersichtliche” and “Darstellung”, in any order and not necessarily together.</dd>
<dt><a href="/?q=%22%C3%BCbersichtliche%20Darstellung%22#search">"übersichtliche Darstellung"</a></dt><dd>Remarks with exactly “übersichtliche Darstellung”, but not with “übersichtlichen Darstellung”.</dd>
<dt><a href="/?q=%C3%9Cbersicht%20OR%20Darstellung#search">Übersicht OR Darstellung</a></dt><dd>Remarks with “Übersicht”, “Darstellung”, or both. “OR” must be in capitals, or use “|” instead.</dd>
<dt><a href="/?q=Darstellung%20-%C3%BCbersichtliche#search">Darstellung -übersichtliche</a></dt><dd>Remarks with “Darstellung”, but not with “übersichtliche”.</dd>
</dl>
