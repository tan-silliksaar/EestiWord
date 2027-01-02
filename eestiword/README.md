EestiWord by Tan Silliksaar is a public modified version of [WordCraft](https://github.com/storytold/wordcraft). It is a word processor based on that upstream project, with EestiWord branding and its own README.

This file is the EestiWord README. The repository root `README.md` is generated from this file plus the WordCraft README. After every upstream update, run `eestiword/sync-upstream.sh` (or `eestiword/regen-readme.sh` if the merge is already done).

## License

WordCraft is dual-licensed under MIT or Apache-2.0, at your option. EestiWord keeps that license, the original copyright notice, `LICENSE-MIT`, `LICENSE-APACHE`, `NOTICE`, and `ATTRIBUTION.md`.

- Original work: Copyright (c) 2026 ArtCraft Team and the WordCraft contributors
- EestiWord modifications: Copyright (c) 2027 Tan Silliksaar
- Required notices stay in [NOTICE](NOTICE) and [ATTRIBUTION.md](ATTRIBUTION.md)

The ArtCraft name, wordmark, and logos are trademarks of the ArtCraft Team. They are not covered by the WordCraft license. WordCraft’s brand terms require a modified version to remove those marks and not present itself as an ArtCraft product. EestiWord may say, in plain text, that it is based on WordCraft by the ArtCraft team.

## How this fork stays easy to update

EestiWord keeps WordCraft’s crate names, binary names, and most internal identifiers (`wordcraft`, `wordcraft-cli`, and the rest). User-facing ArtCraft branding is removed, and the product name shown to people is EestiWord by Tan Silliksaar.

EestiWord-only files live in `eestiword/`:

| File | Role |
|---|---|
| `eestiword/README.md` | EestiWord README and the list of changes |
| `eestiword/README.wordcraft.md` | Snapshot of the WordCraft README used as the second section |
| `eestiword/regen-readme.sh` | Rebuilds root `README.md` with EestiWord first and WordCraft second |
| `eestiword/apply-branding.py` | Re-applies license and branding rules after an upstream merge |
| `eestiword/sync-upstream.sh` | Fetches WordCraft, merges `upstream/main`, reapplies branding, regenerates `README.md` |
| `eestiword/i18n/` | Vendored interface catalogs, including the complete Estonian overlay |
| `eestiword/i18n/apply-et.py` | Rebuilds the Estonian catalogs from the overlay translations |
| `eestiword/sample.rs` | Estonian showcase sample copied onto `crates/engine/src/sample.rs` |
| `eestiword/language-data/` | Estonian EKI word lists and English Keeleabi dictionaries used for proofing |
| `eestiword/www/` | Public website for www.eestiword.ee |
| `eestiword/prepare-web.py` | Renames the built web files to `eestiword-*` and writes `home.html` for the marketing site |
| `eestiword/publish-bunny.py` | Uploads the prepared site to Bunny storage without touching `vabamorf/` |

Git remotes:

- `origin` — `https://github.com/tan-silliksaar/EestiWord`
- `upstream` — `https://github.com/storytold/wordcraft`

To take WordCraft updates:

```sh
eestiword/sync-upstream.sh
```

If the merge stops on conflicts, resolve them, then run:

```sh
eestiword/apply-branding.py
```

`apply-branding.py` removes ArtCraft mark files if they return, restores required notices, reapplies EestiWord identity strings, and regenerates `README.md`.

## Changes from WordCraft

These are the EestiWord changes currently applied on top of WordCraft.

### Repository and licensing

- Created the public GitHub fork [tan-silliksaar/EestiWord](https://github.com/tan-silliksaar/EestiWord) from [storytold/wordcraft](https://github.com/storytold/wordcraft).
- Kept the MIT OR Apache-2.0 license, original copyright, `NOTICE`, and asset attribution.
- Added EestiWord modification notices without removing WordCraft’s required notices.
- Recorded that this distribution is a modified version of WordCraft.

### Branding

- Removed ArtCraft trademarks and brand files from `docs/brand/` (logos, marks, and `LICENSE-brand.txt`).
- Removed those files from `ATTRIBUTION.md` and updated the asset-policy note.
- Replaced ArtCraft product branding with **EestiWord by Tan Silliksaar**.
- Changed the user-facing application name from WordCraft to EestiWord in the window title, About dialog, native menus, desktop entry, and package metadata.
- Pointed About, MCP, installer, and package homepage/help links at the EestiWord GitHub repository.
- Removed ArtCraft Discord and getartcraft.com marketing links from About, the title-bar community button, MCP instructions, and package metadata.
- Turned the title-bar community button off by default, because it advertised the ArtCraft Discord.
- Stopped Linux packages from adding the ArtCraft apt/rpm repositories.
- Changed the Windows installer suite folder from ArtCraft to EestiWord, and pointed installer help links at the EestiWord GitHub repository.
- Left crate names, binary names, and most internal WordCraft identifiers unchanged so later WordCraft updates merge cleanly.
- Allowed the EestiWord product name in the interface-string audit, which previously special-cased WordCraft.
- Left the WordCraft application icon in place for now; it is WordCraft artwork under the project license, not an ArtCraft trademark.

### Language

- Made Estonian the default interface language.
- Kept Automatic and every other language WordCraft currently supports.
- Vendored the craft-i18n catalogs in `eestiword/i18n` so those languages work without a separate checkout.
- Completed the Estonian catalogs for the strings the app uses, including command labels, dialogs, status text, plural counts such as “1 font not installed”, and the shared Craft interface strings.
- Used Microsoft Estonian Word terminology for standard commands where a public term exists, such as Fail, Avaleht, Salvesta nimega, Paks, Kursiiv, Allakriipsutus, Spikker, Suvandid, and Laadid.
- Replaced the built-in sample handbook with an Estonian document, *Avatud stuudio käsiraamat*.
- When the system prefers a dark appearance and the interface theme is not Light, the sample and a default new document are drawn as light text on a dark page. Opened files and the other templates keep their own page.
- Proofs Estonian with the EKI word lists (`silbitus.dic`, `vormid.txt`, `lemmad.txt`) for spelling and hyphenation, in the same WASM as the rest of the app.
- Uses Keeleabi English hyphenation and dictionaries, with WordCraft’s English tools kept as a fallback.
- Detects Estonian and English paragraph by paragraph from those dictionaries, and treats an uncertain paragraph as Estonian.
- Makes Estonian the default proofing language for new documents when the interface is Estonian.
- Adds an optional TartuNLP switch for Estonian grammar correction. The setting is saved with the other preferences, including in the browser’s `localStorage`.
- The status-bar language control opens a proofing-tools window with three choices: built-in language tools, a pasted AI API key, or no spelling or grammar check.
- Built-in tools can use the built-in dictionaries, TartuNLP, or Filosoft Vabamorf. Hyphenation always uses the built-in lists and is turned on or off in Layout › Hyphenation.
- Vabamorf is loaded at runtime from the published WASM module; it is not bundled in this repository.
- Bring-your-own-key proofreading sends one JSON prompt that asks for issues and the paragraph language. The detected language is shown under the AI options and on the status bar.
- The web app page title is Eesti Word. Published favicon, JavaScript and WebAssembly files use the `eestiword-` prefix.
- Other GitHub Actions are disabled. A push to `main` builds the web app and marketing site and uploads them to Bunny storage at `eestiword`. The marketing `index.html` is stored as `home.html`. The `vabamorf/` folder in that storage is left unchanged.
- Proofing and hyphenation results are cached by paragraph checksum and engine, and saved in a DOCX custom XML part in the `urn:eestiword:proof` namespace. Reopening the document reuses unchanged paragraphs. Saving drops checksums that are gone and keeps results from other engines.
- The installed web app manifest registers every file extension the app opens.
- Browser AutoSave is on by default and writes the open document to IndexedDB. Turning it off lasts for the session only. Closing asks to save; declining clears the draft. After a crash, the app asks to restore unless an installed app opens a different file. Saving a file clears the draft.

### README

- Added this EestiWord README, including the change list.
- Root `README.md` is generated with two sections: **EestiWord**, then **WordCraft**.
- The WordCraft section is the upstream README, including WordCraft’s own ArtCraft notices, so the original project text stays available.

## Build

Internal commands still use the WordCraft crate and binary names:

```sh
git clone https://github.com/tan-silliksaar/EestiWord
cd EestiWord
cargo run --release -p wordcraft -- --sample
```

The running window title is EestiWord.

## Upstream

EestiWord is based on WordCraft by the ArtCraft team: [https://github.com/storytold/wordcraft](https://github.com/storytold/wordcraft).
