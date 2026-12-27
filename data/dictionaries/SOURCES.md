# Dictionary data sources

Kibo note: `en.freq` and `en.ngram` were copied from the KBoard reference at
commit `5988781c8ad207cbcb4b1868e92897cb771ff18c` (`data/dictionaries/`).
`ar.freq` and `ar.ngram` were built for Kibo with `scripts/build-ar-data.py`
(in this repository) from the same open sources (FrequencyWords / OpenSubtitles
2018 and Tatoeba Arabic sentences) with the same licenses. Kibo ships these
generated files as data (licenses below); the KBoard build tools named in this
note (`tools/build_en.py`, `data/emoji/generate.py`) are not part of the Kibo
repository. Kibo loads both the English and Arabic files; the sections below
describe how the data was produced.

## Files

| File | Contents | Licence |
| --- | --- | --- |
| `en.freq` | Top ~94k English words with corpus counts, spelled/cased as accepted by Hunspell `en_US` | CC-BY-SA-4.0 |
| `en.ngram` | English bigram and trigram continuation counts (lowercase keys, `<s>` = sentence start) | CC-BY 2.0 FR |
| `ar.freq` | Top 40k Arabic words with corpus counts, folded with Kibo Arabic rules and shown in the most frequent spelling | CC-BY-SA-4.0 |
| `ar.ngram` | Arabic bigram and trigram continuation counts (folded Arabic keys, up to 8 continuations per context, `<s>` = sentence start), built from Tatoeba Arabic sentences with stock character names excluded | CC-BY 2.0 FR |

## Sources

### FrequencyWords (OpenSubtitles 2018)

- Repository: https://github.com/hermitdave/FrequencyWords (file `content/2018/en/en_full.txt`)
- Author: Hermit Dave, derived from the OpenSubtitles 2018 corpus (http://opus.nlpl.eu/OpenSubtitles2018.php)
- Licence: content CC-BY-SA-4.0 (https://creativecommons.org/licenses/by-sa/4.0/), generator code MIT
- Use: unigram counts for `en.freq`. `en.freq` is an adapted database and is redistributed under CC-BY-SA-4.0.

### FrequencyWords Arabic

- Repository: https://github.com/hermitdave/FrequencyWords (file `content/2018/ar/ar_full.txt`)
- Author: Hermit Dave, derived from the OpenSubtitles 2018 corpus (http://opus.nlpl.eu/OpenSubtitles2018.php)
- Licence: content CC-BY-SA-4.0 (https://creativecommons.org/licenses/by-sa/4.0/), generator code MIT
- Snapshot: downloaded 2026-12-27, SHA-256 `ebb36aeae78e609adc552b32ec91ff2490e1170f8b244d22eef9952d2096d610`
- Use: unigram counts for `ar.freq` (top 40k entries, 648,568 bytes; only Arabic-letter words of 2–40 letters, harakat removed, Kibo Arabic folding applied, most frequent spelling kept). `ar.freq` is an adapted database and is redistributed under CC-BY-SA-4.0.

### Tatoeba Arabic

- Export: https://downloads.tatoeba.org/exports/per_language/ara/ara_sentences.tsv.bz2
- Author: Tatoeba contributors (https://tatoeba.org)
- Licence: CC-BY 2.0 FR (https://creativecommons.org/licenses/by/2.0/fr/)
- Snapshot: downloaded 2026-12-27, SHA-256 `cf6c494f11ddac8fa6d2156cf5c8af8e6e211a1be445f55d66c5dff1b5660fb2`
- Use: bigram/trigram counts for `ar.ngram` (68,978 sentences; 28,397 contexts: 12,523 single-word and 15,874 two-word; Arabic-letter tokens, harakat removed, folded context keys, contexts with at least two occurrences, capped at 30,000 bigram and 20,000 trigram contexts, up to 8 continuations each; 1,535,163 bytes). N-grams containing the corpus' stock character names (Tom, Mary, Sami, Layla, Fadil, Dan, Linda, Yanni, Ziri and Arabic-attached clitic forms) are excluded. CC-BY 2.0 FR.

### Tatoeba

- Export: https://downloads.tatoeba.org/exports/per_language/eng/eng_sentences.tsv.bz2
- Author: Tatoeba contributors (https://tatoeba.org)
- Licence: CC-BY 2.0 FR (https://creativecommons.org/licenses/by/2.0/fr/)
- Use: bigram/trigram counts in `en.ngram`, preferred casing of words (for example `I`, `TV`, `English`), and counts for contractions (`don't`, `I'm`) which the OpenSubtitles tokenizer splits apart. Sentences using the corpus' stock character names (Tom, Mary, Sami, Layla, ...) are excluded from the n-grams.

### Authored word lists

- `CHAT_WORDS` and `TECH_WORDS` in `tools/build_en.py` (informal chat words such as `lol`, `idk`, `y'all` and tech terms such as `KDE`, `GitHub`, `wifi`) were written for KBoard and are given a minimum count so they are not autocorrected away. Same licence as the project.

### Hunspell en_US

- Package: Arch `hunspell-en_us` (SCOWL-derived, `/usr/share/hunspell/en_US.dic`)
- Use at build time only, to keep valid words and pick their spelling. Not redistributed.

## Rebuilding

```
python3 tools/build_en.py en_full.txt eng_sentences.tsv.bz2 .
```

The Arabic data is rebuilt from the snapshots named above with the generator in
this repository:

```
python3 scripts/build-ar-data.py ar_full.txt ar.freq ara_sentences.tsv.bz2 ar.ngram
```

It writes `word<TAB>count` for `ar.freq` and `context<TAB>word count...` for
`ar.ngram`, using Kibo's Arabic folding (hamza forms, alef maqsura, teh marbuta,
harakat and tatweel ignored) for keys, keeping the most frequent corpus spelling
for display and skipping n-grams that contain a stock character name.

## Formats

- `<lang>.freq`: first line `#kboard-freq 1 <lang>`, then `word<TAB>count`, sorted by count descending.
- `<lang>.ngram`: first line `#kboard-ngram 1 <lang>`, then `context<TAB>next count<TAB>next count...` where context is one word (bigram) or two words separated by a space (trigram).

KBoard reference note — adding a language: drop `<lang>.freq` (and optionally `<lang>.ngram`) here and install the matching Hunspell dictionary.
