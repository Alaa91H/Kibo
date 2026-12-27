# Third-party notices

Kibo is licensed under GPL-3.0-or-later (see `LICENSE`).

## KBoard port (planned, license gate pending)

The KBoard port plan (see `docs/ROADMAP.md`, "KBoard port plan") references
[KBoard](https://github.com/DevL0rd/KBoard) at commit
`5988781c8ad207cbcb4b1868e92897cb771ff18c`. KBoard is licensed under
GPL-3.0-only, and KBoard code is not part of this repository.

**No KBoard code, data file or asset has been copied yet.** The user must
approve changing the combined project license to GPL-3.0-only before any
KBoard line, data file or asset is read or reused.

When that approval is given, this file will list every ported file with:

- an SPDX license identifier (`GPL-3.0-only`);
- the original copyright holders;
- the KBoard source path and commit;
- the data licenses of reused data (`en.freq` CC-BY-SA-4.0, `en.ngram`
  CC-BY 2.0 FR, Unicode data, and the notices named in KBoard's notice file).

## Current data files

| File | Contents | Source and license |
|---|---|---|
| `data/en_words.txt` | 305 English completion words | Original project data, GPL-3.0-or-later |
| `data/ar_words.txt` | 280 Arabic completion words | Original project data, GPL-3.0-or-later |

Runtime dependencies are listed in `Cargo.lock`; their licenses are reported
by `cargo metadata` and are not copied into this repository.
