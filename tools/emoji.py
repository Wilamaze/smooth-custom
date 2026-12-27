"""Makes crates/core/src/emoji.txt from two lists under the MIT licence, both (c) Mu-An Chiou:
https://github.com/muan/unicode-emoji-json (names and groups) and https://github.com/muan/emojilib (words).

    npm pack unicode-emoji-json emojilib   (and unpack both)
    python3 emoji.py data-by-emoji.json emoji-en-US.json > ../crates/core/src/emoji.txt
"""
import json, sys

names, words = (json.load(open(p, encoding="utf-8")) for p in sys.argv[1:3])
GROUPS = ["Smileys & Emotion", "People & Body", "Animals & Nature", "Food & Drink", "Travel & Places", "Activities", "Objects", "Symbols"]
lists = {g: [] for g in GROUPS}
for e, d in names.items():
    # What came later is not in the font of every Windows 11.
    if float(d["emoji_version"]) > 15.0:
        continue
    g = d["group"]
    if g == "Flags":
        # Windows has no flags of countries.
        if any(0x1F1E6 <= ord(c) <= 0x1F1FF or 0xE0000 <= ord(c) for c in e):
            continue
        g = "Symbols"
    own = d["name"].lower().replace(":", "").replace(",", "").split()
    more = []
    for w in words.get(e, []):
        for p in w.lower().replace("_", " ").split():
            if p not in own and p not in more and p.isascii() and any(c.isalnum() for c in p):
                more.append(p)
    lists[g].append("\t".join([e, d["name"], " ".join(more)] + (["+"] if d["skin_tone_support"] else [])))
for g in GROUPS:
    print("#" + g)
    print("\n".join(lists[g]))
