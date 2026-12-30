#!/usr/bin/env python3
"""Builds risorse/ipa.zip, the French, Spanish, German and Italian dictionaries, from the broad transcriptions of WikiPron.
ipa.py <folder with fra_latn_broad.tsv, spa_latn_ca_broad.tsv, deu_latn_broad.tsv, ita_latn_broad.tsv>"""
import collections, math, pathlib, re, sys, zipfile

SAME = {"de": {"b̥": "b", "d̥": "d", "χ": "x", "ʀ": "ʁ", "r": "ʁ", "ɑ": "a", "ãː": "ɑ̃ː", "õː": "ɔ̃ː", "ã": "ɑ̃", "õ": "ɔ̃", "ɛ̯": "ə"}, "fr": {"õ": "ɔ̃", "r": "ʁ", "ʀ": "ʁ", "ɪ": "i"}, "es": {"w̝": "w"}}
KEEP = {"de": {"ɑ̃ː", "ɔ̃ː", "ɛ̃ː", "ɑ̃", "ɔ̃", "ɛ̃"}, "fr": set(), "es": set()}
# Where the most typical of the variants is not the usual one.
FIXED = {"fr": {"monsieur": "məsjø", "second": "səɡɔ̃", "seconde": "səɡɔ̃d", "est": "ɛ", "plus": "plys"}, "es": {}, "de": {"Garage": "ɡaʁaːʒə"}}
FILES = {"fr": "fra_latn_broad.tsv", "es": "spa_latn_ca_broad.tsv", "de": "deu_latn_broad.tsv"}


def distance(a, b):
    d = list(range(len(b) + 1))
    for i, x in enumerate(a):
        p, d[0] = d[0], i + 1
        for j, y in enumerate(b):
            p, d[j + 1] = d[j + 1], min(d[j + 1] + 1, d[j] + 1, p + (x != y))
    return d[-1]


root = pathlib.Path(__file__).resolve().parents[1]
with zipfile.ZipFile(root / "risorse/ipa.zip", "w", zipfile.ZIP_DEFLATED, compresslevel=9) as out:
    def put(name, text):
        i = zipfile.ZipInfo(name, (2026, 1, 1, 0, 0, 0))
        i.compress_type = zipfile.ZIP_DEFLATED
        out.writestr(i, text, compresslevel=9)

    for lang, f in FILES.items():
        words, linked, seen = collections.defaultdict(list), {}, collections.Counter()
        for line in open(pathlib.Path(sys.argv[1]) / f, encoding="utf-8"):
            w, p = line.rstrip("\n").split("\t")
            joined, p = "‿" in p, tuple(SAME[lang].get(x, x) for x in p.split() if x not in "ʔ‿")
            if joined:
                # As it sounds before a vowel ("les‿amis"): only for want of anything else.
                linked.setdefault(w, p)
                continue
            if p and p not in words[w] and re.fullmatch(r"[^\W\d_]+(?:['’\-][^\W\d_]+)*", w):
                words[w].append(p)
                seen.update(p)
        for w, p in linked.items():
            if w not in words and re.fullmatch(r"[^\W\d_]+(?:['’\-][^\W\d_]+)*", w):
                words[w].append(p)
        total = sum(seen.values())
        fine = {p for p, c in seen.items() if c / total > 1e-4} | KEEP[lang]
        chosen = {}
        for w, all_ in words.items():
            good = [p for p in all_ if set(p) <= fine]
            if good:
                # The variant closest to all the others, and among equals the one with the most common sounds.
                chosen[w] = "".join(min(good, key=lambda p: (sum(distance(p, q) for q in all_), -sum(math.log(seen[x] / total) for x in p) / len(p))))
        chosen.update(FIXED[lang])
        put(lang + ".txt", "\n".join(f"{w} {p}" for w, p in sorted(chosen.items())))
        print(lang, len(chosen), " ".join(sorted(fine)), [(w, chosen.get(w)) for w in ("oignon", "gars", "eaux", "Restaurant", "Montage", "Ingenieur", "hobby", "whisky")])
    # Italian: only the words. Their sounds, with the stress, come from src/italian.rs when the dictionary is opened.
    italian = {line.split("\t")[0] for line in open(pathlib.Path(sys.argv[1]) / "ita_latn_broad.tsv", encoding="utf-8")}
    italian = sorted(w for w in italian if re.fullmatch(r"[a-zàèéìíòóùú]{2,}", w))
    put("it.txt", "\n".join(italian))
    print("it", len(italian))
    put("LICENSE", "From Wiktionary, through WikiPron (https://github.com/CUNY-CL/wikipron). CC BY-SA 4.0, https://creativecommons.org/licenses/by-sa/4.0/ .\nChanged: one pronunciation for each word, and fewer symbols.\n")
