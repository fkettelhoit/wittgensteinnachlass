"""The themes among the searches that the Nachlass Map offers ready-made (tools/map/map.py, which
adds those for the published remarks, the works and the marginal marks): each is a query in the
search's own language (/search-syntax/), put into the search box to be read and changed.

Each is a family of words that Wittgenstein's remarks on a subject use; see README.md for how
the subjects and their words were chosen. "|" stands between alternatives and "*" for any
letters. Accents make no difference to the search: "Irrtum*" also finds "Irrtümer", but
"*zahlen" also "erzählen", hence the exclusion. English words are for the documents
Wittgenstein wrote or dictated in English. In order of size (the number of remarks found).
"""

# (key, label, query). Each used to be a page of its own, /map/themes/<key>/, which now leads to
# the search.
PRESETS = [
    ("math", "Mathematics",
     "has:maths | *zahl | *zahlen -*erzähl* | Ziffer* | Dezimal* | *rechn* | addi* | multipli*"
     " | Summe* | Produkt* | Gleichung* | Gleichheitszeichen* | Formel* | *beweis* | *bewies*"
     " | *induktion* | Axiom* | Kalkül* | Variabl* | Konstante* | Mengenlehre* | Mathemati*"
     " | Arithmeti* | Algebr* | Geometri* | number* | calcul* | proof*"),
    ("logic", "Logic",
     "has:logic | Tautolog* | Kontradikt* | Disjunkt* | Negation* | Wahrheitsfunktion*"
     " | Wahrheitswert* | Elementarsatz* | Sachlage* | Sachverhalt* | Satzzeichen* | Urzeichen*"
     " | Formenreihe* | Allgemeinheitsbez* | Logik* | logisch* | logic*"),
    ("colour", "Colour",
     '*farb* | "rot" | rote* | "grün" | grüne* | "blau" | blaue* | "gelb" | gelbe* | schwarz*'
     ' | "grau" | graue* | braun* | *durchsichtig* | glänz* | colour* | "red" | "green"'),
    ("psychology", "Psychology",
     "*schmerz* | empfind* | Sinnesdat* | kinästhet* | stöhn* | Gemütsbeweg* | Zorn* | Ärger*"
     ' | "Kummer" | Trauer* | traurig* | "Furcht" | fürchte* | Freude* | bedeutungsblind*'
     " | Bedeutungserlebnis* | Erlebnisinhalt* | verstell* | *heuchel* | Echtheit* | unecht*"
     ' | "pain" | sensation* | toothache*'),
    ("certainty", "Certainty",
     '*gewißheit* | *zweif* | Irrtum* | "irren" | "irre" | "irrt" | "geirrt" | Evidenz* | Moore*'
     ' | "certainty" | doubt* | mistak*'),
    ("cause", "Cause/Effect", "*ursach* | Wirkung* | kausal* | cause* | causal*"),
    ("aspect", "Aspect-seeing",
     '*aspekt* | aufleucht* | Hase* | "Ente" | Vexierbild* | Physiognom* | Würfelschema*'
     " | Drahtgestell* | doppeldeutig* | Köhler* | aspect*"),
    ("religion", "Religion/Ethics",
     'Gott* | religi* | christ* | Sünde* | Gnade* | erlös* | Bibel* | Evangel* | "beten"'
     ' | Gebet* | Ethik* | ethisch* | moral* | "mein Gewissen" | "God"'),
    ("rules", "Rule-following",
     '"Regel folg*" | "Regel zu folgen" | "nach einer Regel" | "nach der Regel"'
     ' | "nach dieser Regel" | abricht* | abgerichtet* | unerbittlich*'),
    ("solipsism", "Solipsism/Self", 'Solipsi* | *subjekt* | "des Ich" | "vom Ich" | Idealis* | Realis*'),
    ("ritual", "Ritual/Anthropology",
     'Frazer* | Ritu* | "Riten" | Zeremon* | "Magie" | magisch* | Zauber* | Mytholog*'
     " | Priesterkönig* | Beltane* | magic*"),
]
