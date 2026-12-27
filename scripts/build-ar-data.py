#!/usr/bin/env python3
"""Build data/dictionaries/ar.freq and ar.ngram from the documented sources.

Sources (see data/dictionaries/SOURCES.md for licences and checksums):
  ar_full.txt              FrequencyWords 2018 Arabic (OpenSubtitles), CC-BY-SA-4.0
  ara_sentences.tsv.bz2    Tatoeba Arabic sentences, CC-BY 2.0 FR

Usage:
  python3 scripts/build-ar-data.py AR_FULL AR_FREQ ARA_SENTENCES_BZ2 AR_NGRAM
"""
import bz2
import sys
from collections import Counter, defaultdict

# Harakat, Quranic marks and tatweel are not letters for matching.
MARKS = set(range(0x0640, 0x0641)) | set(range(0x064B, 0x0660)) | {0x0670} | set(range(0x06D6, 0x06EE))
FOLDS = {"أ": "ا", "إ": "ا", "آ": "ا", "ٱ": "ا", "ؤ": "و", "ئ": "ي", "ى": "ي", "ة": "ه"}

# Tatoeba stock character names, folded with the same rules as the keys.
# The first seven mirror the English data: Tom, Mary, Sami, Layla, Fadil, Dan,
# Linda; Yanni and Ziri also recur in the Arabic corpus.
SKIP_NGRAM_TOKENS = {
    "توم", "ماري", "سامي", "ليلي", "فاضل", "دان", "ليندا", "ياني", "زيري",
}


def is_mark(ch):
    return ord(ch) in MARKS


def is_arabic_letter(ch):
    o = ord(ch)
    return ch.isalpha() and (
        0x0600 <= o <= 0x06FF or 0x0750 <= o <= 0x077F or 0x08A0 <= o <= 0x08FF
        or 0xFB50 <= o <= 0xFDFF or 0xFE70 <= o <= 0xFEFF
    )


def norm(text):
    return "".join(FOLDS.get(ch, ch) for ch in text if not is_mark(ch))


def clean_token(tok):
    tok = "".join(ch for ch in tok if not is_mark(ch))
    if not tok or len(tok) < 2 or len(tok) > 40:
        return None
    if not all(is_arabic_letter(ch) for ch in tok):
        return None
    return tok


def build_freq(src, dst):
    counts = Counter()
    surfaces = defaultdict(Counter)
    with open(src, encoding="utf-8") as f:
        for line in f:
            parts = line.rstrip("\n").split(" ")
            if len(parts) != 2:
                continue
            word, raw_count = parts
            tok = clean_token(word)
            if not tok:
                continue
            try:
                count = int(raw_count)
            except ValueError:
                continue
            if count <= 0:
                continue
            key = norm(tok)
            counts[key] += count
            surfaces[key][tok] += count
    rows = []
    for key, count in counts.items():
        shown = surfaces[key].most_common(1)[0][0]
        rows.append((shown, count))
    rows.sort(key=lambda r: (-r[1], r[0]))
    rows = rows[:40000]
    with open(dst, "w", encoding="utf-8") as out:
        out.write("#kboard-freq 1 ar\n")
        for word, count in rows:
            out.write(f"{word}\t{count}\n")
    print("freq rows", len(rows), "top", rows[:8])


def tokens(line):
    out = []
    cur = []
    for ch in line:
        if is_mark(ch):
            continue
        if is_arabic_letter(ch):
            cur.append(ch)
        else:
            if cur:
                out.append("".join(cur))
                cur = []
    if cur:
        out.append("".join(cur))
    return [t for t in out if 1 <= len(t) <= 40]


def is_stock_name(token):
    key = norm(token)
    # Arabic clitics (and, so, with, for, like) attach to names; try up to two.
    for _ in range(3):
        if key in SKIP_NGRAM_TOKENS:
            return True
        if len(key) > 1 and key[0] in "وفبلك":
            key = key[1:]
        else:
            break
    return key in SKIP_NGRAM_TOKENS


def build_ngrams(src, dst):
    bigrams = defaultdict(Counter)   # folded context -> folded candidate counts
    bi_surfaces = defaultdict(lambda: defaultdict(Counter))
    trigrams = defaultdict(Counter)
    tri_surfaces = defaultdict(lambda: defaultdict(Counter))
    sentences = 0
    skipped_sentences = 0
    with bz2.open(src, "rt", encoding="utf-8") as f:
        for line in f:
            cols = line.rstrip("\n").split("\t")
            if len(cols) < 3:
                continue
            toks = tokens(cols[2])
            if not toks:
                continue
            sentences += 1
            if any(is_stock_name(t) for t in toks):
                skipped_sentences += 1
            keys = [norm(t) for t in toks]
            # Sentence start; skip n-grams that contain a stock character name.
            if not is_stock_name(toks[0]):
                bigrams["<s>"][keys[0]] += 1
                bi_surfaces["<s>"][keys[0]][toks[0]] += 1
            for i in range(1, len(toks)):
                if is_stock_name(toks[i - 1]) or is_stock_name(toks[i]):
                    continue
                ctx = keys[i - 1]
                cand = keys[i]
                bigrams[ctx][cand] += 1
                bi_surfaces[ctx][cand][toks[i]] += 1
                if i >= 2 and not is_stock_name(toks[i - 2]):
                    tctx = keys[i - 2] + " " + keys[i - 1]
                    trigrams[tctx][cand] += 1
                    tri_surfaces[tctx][cand][toks[i]] += 1

    def finish(table, surfaces, min_total, limit):
        ranked = sorted(table.items(), key=lambda kv: (-sum(kv[1].values()), kv[0]))
        kept = []
        for ctx, cands in ranked:
            if sum(cands.values()) < min_total:
                continue
            row = []
            for cand, count in cands.most_common(8):
                shown = surfaces[ctx][cand].most_common(1)[0][0]
                row.append((shown, count))
            kept.append((ctx, row))
            if len(kept) >= limit:
                break
        return kept

    bi_rows = finish(bigrams, bi_surfaces, 2, 30000)
    tri_rows = finish(trigrams, tri_surfaces, 2, 20000)
    out_rows = {ctx: row for ctx, row in bi_rows}
    for ctx, row in tri_rows:
        if ctx not in out_rows:
            out_rows[ctx] = row
    ordered = sorted(out_rows.items(), key=lambda kv: (-sum(c for _, c in kv[1]), kv[0]))
    with open(dst, "w", encoding="utf-8") as out:
        out.write("#kboard-ngram 1 ar\n")
        for ctx, row in ordered:
            out.write(ctx + "\t" + "\t".join(f"{w} {c}" for w, c in row) + "\n")
    print(
        "ngram sentences", sentences,
        "sentences with stock names", skipped_sentences,
        "bigram contexts", len(bi_rows),
        "trigram contexts", len(tri_rows),
        "total contexts", len(ordered),
    )
    for key in ("<s>", "شكرا", "كيف", "السلام", "مرحبا", "كان", "قال", "في", "من"):
        row = out_rows.get(key)
        if row:
            print(" ", key, "->", row[:4])


if __name__ == "__main__":
    if len(sys.argv) != 5:
        print(__doc__, file=sys.stderr)
        raise SystemExit(2)
    build_freq(sys.argv[1], sys.argv[2])
    build_ngrams(sys.argv[3], sys.argv[4])
