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
