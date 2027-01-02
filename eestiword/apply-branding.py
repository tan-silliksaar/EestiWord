#!/usr/bin/env python3
"""Reapply EestiWord license and branding rules after a WordCraft merge.

The script is idempotent. It removes ArtCraft trademark files, keeps required
license notices, restores EestiWord identity strings, and regenerates README.md.
"""

from __future__ import annotations

import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
GITHUB = "https://github.com/tan-silliksaar/EestiWord"
GITHUB_ISSUES = f"{GITHUB}/issues"
UPSTREAM = "https://github.com/storytold/wordcraft"

BRAND_FILES = [
    "docs/brand/LICENSE-brand.txt",
    "docs/brand/artcraft-logo-white.png",
    "docs/brand/artcraft-logo-white.svg",
    "docs/brand/artcraft-logo.png",
    "docs/brand/artcraft-logo.svg",
    "docs/brand/artcraft-mark-black.png",
    "docs/brand/artcraft-mark-black.svg",
    "docs/brand/artcraft-mark.png",
    "docs/brand/artcraft-mark.svg",
]

NOTICE_PREFIX = """EestiWord
A modified version of WordCraft by Tan Silliksaar.
Modifications Copyright (c) 2027 Tan Silliksaar.
Based on WordCraft by the ArtCraft team.

This distribution keeps WordCraft's MIT OR Apache-2.0 license and the notices
below. ArtCraft trademarks and brand files from docs/brand/ are not included,
as required for modified versions.

EestiWord language data
- Estonian word lists `eestiword/language-data/et/` (lemmad.txt, vormid.txt, silbitus.dic) —
  Eesti Keele Instituut, https://arhiiv.eki.ee/tarkvara/wordlist/, EKI licence / CC BY 4.0.
  See `eestiword/language-data/et/LICENSE.txt`.
- English word list and hyphenation patterns `eestiword/language-data/en/` — Aspell/SCOWL
  en_US list (Kevin Atkinson) and Keeleabi English hyphenation data.
  See `eestiword/language-data/en/LICENSE.txt`.

----- Original WordCraft NOTICE -----

"""

NOTICE_TRADEMARK_OLD = """The ArtCraft name, wordmark and logos in docs/brand/ are trademarks of the ArtCraft Team. They are
not open source and are not covered by the license above; their terms are in
docs/brand/LICENSE-brand.txt.
"""

NOTICE_TRADEMARK_NEW = """The ArtCraft name, wordmark and logos are trademarks of the ArtCraft Team. They are
not open source and are not covered by the license above. Those brand files are
not included in this modified distribution.
"""

ATTRIBUTION_POLICY_OLD = (
    "The one exception is the ArtCraft brand files in `docs/brand/`: "
    "ArtCraft trademarks, not open source, used under `docs/brand/LICENSE-brand.txt`."
)
ATTRIBUTION_POLICY_NEW = (
    "ArtCraft brand files from upstream `docs/brand/` are trademarks and are not "
    "included in this modified distribution."
)


def run(args: list[str], check: bool = True) -> subprocess.CompletedProcess[str]:
    return subprocess.run(args, cwd=ROOT, check=check, text=True, capture_output=True)


def git_show(spec: str) -> str | None:
    result = run(["git", "show", spec], check=False)
    if result.returncode != 0:
        return None
    return result.stdout


def write_if_changed(path: Path, text: str) -> None:
    old = path.read_text(encoding="utf-8") if path.exists() else None
    if old != text:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
        print(f"updated {path.relative_to(ROOT)}")


def replace_in_file(rel: str, replacements: list[tuple[str, str]]) -> None:
    path = ROOT / rel
    if not path.exists():
        print(f"skip missing {rel}")
        return
    text = path.read_text(encoding="utf-8")
    new = text
    for old, repl in replacements:
        new = new.replace(old, repl)
    if new != text:
        path.write_text(new, encoding="utf-8")
        print(f"updated {rel}")


def remove_brand_files() -> None:
    brand_dir = ROOT / "docs" / "brand"
    for rel in BRAND_FILES:
        path = ROOT / rel
        if path.exists():
            path.unlink()
            print(f"removed {rel}")
    if brand_dir.exists():
        leftovers = [p for p in brand_dir.iterdir() if p.name != ".gitkeep"]
        for path in leftovers:
            if path.is_file() and "artcraft" in path.name.lower():
                path.unlink()
                print(f"removed {path.relative_to(ROOT)}")
        remaining = list(brand_dir.iterdir())
        if not remaining:
            brand_dir.rmdir()
            print("removed empty docs/brand")


def update_notice() -> None:
    upstream = git_show("upstream/main:NOTICE")
    current = (ROOT / "NOTICE").read_text(encoding="utf-8")
    body = upstream if upstream is not None else current
    marker = "----- Original WordCraft NOTICE -----\n\n"
    if marker in body:
        body = body.split(marker, 1)[1]
    if body.startswith("EestiWord\n"):
        # Already a modified NOTICE without a usable upstream copy.
        body = current.split(marker, 1)[1] if marker in current else current
    body = body.replace(NOTICE_TRADEMARK_OLD, NOTICE_TRADEMARK_NEW)
    write_if_changed(ROOT / "NOTICE", NOTICE_PREFIX + body)


def update_attribution() -> None:
    upstream = git_show("upstream/main:ATTRIBUTION.md")
    text = upstream if upstream is not None else (ROOT / "ATTRIBUTION.md").read_text(encoding="utf-8")
    text = text.replace(ATTRIBUTION_POLICY_OLD, ATTRIBUTION_POLICY_NEW)
    # Drop only the trademark asset rows. The policy paragraph may still mention docs/brand/.
    lines = [
        line
        for line in text.splitlines(keepends=True)
        if not line.startswith("| `docs/brand/")
    ]
    text = "".join(lines)
    marker = "| `crates/validate/src/model.rs`"
    extra = [
        "| `logo.svg` | Tan Silliksaar | original EestiWord logo artwork supplied for this fork | MIT OR Apache-2.0, like the code ([`LICENSE-MIT`](LICENSE-MIT), [`LICENSE-APACHE`](LICENSE-APACHE)) | Master EestiWord mark used for the website, app icon, and PWA icons |",
        "| `assets/app-icon/eestiword.svg` | Tan Silliksaar | copy of `logo.svg` | MIT OR Apache-2.0, like the code ([`LICENSE-MIT`](LICENSE-MIT), [`LICENSE-APACHE`](LICENSE-APACHE)) | EestiWord application icon source |",
        "| `assets/app-icon/eestiword.ico` | Tan Silliksaar | rendered from `logo.svg` | MIT OR Apache-2.0, like the code ([`LICENSE-MIT`](LICENSE-MIT), [`LICENSE-APACHE`](LICENSE-APACHE)) | Favicon for the Eesti Word web app |",
        "| `eestiword/web/icon.svg` | Tan Silliksaar | copy of `logo.svg` | MIT OR Apache-2.0, like the code ([`LICENSE-MIT`](LICENSE-MIT), [`LICENSE-APACHE`](LICENSE-APACHE)) | Favicon and installable-web icon |",
        "| `eestiword/web/icons/apple-touch-icon.png` | Tan Silliksaar | rendered from `logo.svg` | MIT OR Apache-2.0, like the code ([`LICENSE-MIT`](LICENSE-MIT), [`LICENSE-APACHE`](LICENSE-APACHE)) | Apple touch icon for the installable web app |",
        "| `eestiword/web/icons/icon-192.png` | Tan Silliksaar | rendered from `logo.svg` | MIT OR Apache-2.0, like the code ([`LICENSE-MIT`](LICENSE-MIT), [`LICENSE-APACHE`](LICENSE-APACHE)) | 192 px PWA icon |",
        "| `eestiword/web/icons/icon-512.png` | Tan Silliksaar | rendered from `logo.svg` | MIT OR Apache-2.0, like the code ([`LICENSE-MIT`](LICENSE-MIT), [`LICENSE-APACHE`](LICENSE-APACHE)) | 512 px PWA icon |",
        "| `eestiword/web/icons/icon-512-maskable.png` | Tan Silliksaar | rendered from `logo.svg` | MIT OR Apache-2.0, like the code ([`LICENSE-MIT`](LICENSE-MIT), [`LICENSE-APACHE`](LICENSE-APACHE)) | Maskable 512 px PWA icon |",
        "| `apps/wordcraft-web/icons/icon.svg` | Tan Silliksaar | copy of `eestiword/web/icon.svg` | MIT OR Apache-2.0, like the code ([`LICENSE-MIT`](LICENSE-MIT), [`LICENSE-APACHE`](LICENSE-APACHE)) | Installable web app icon |",
        "| `apps/wordcraft-web/icons/apple-touch-icon.png` | Tan Silliksaar | copy of `eestiword/web/icons/apple-touch-icon.png` | MIT OR Apache-2.0, like the code ([`LICENSE-MIT`](LICENSE-MIT), [`LICENSE-APACHE`](LICENSE-APACHE)) | Apple touch icon for the installable web app |",
        "| `apps/wordcraft-web/icons/icon-192.png` | Tan Silliksaar | copy of `eestiword/web/icons/icon-192.png` | MIT OR Apache-2.0, like the code ([`LICENSE-MIT`](LICENSE-MIT), [`LICENSE-APACHE`](LICENSE-APACHE)) | 192 px PWA icon |",
        "| `apps/wordcraft-web/icons/icon-512.png` | Tan Silliksaar | copy of `eestiword/web/icons/icon-512.png` | MIT OR Apache-2.0, like the code ([`LICENSE-MIT`](LICENSE-MIT), [`LICENSE-APACHE`](LICENSE-APACHE)) | 512 px PWA icon |",
        "| `apps/wordcraft-web/icons/icon-512-maskable.png` | Tan Silliksaar | copy of `eestiword/web/icons/icon-512-maskable.png` | MIT OR Apache-2.0, like the code ([`LICENSE-MIT`](LICENSE-MIT), [`LICENSE-APACHE`](LICENSE-APACHE)) | Maskable 512 px PWA icon |",
        "| `eestiword/www/logo.svg` | Tan Silliksaar | copy of `logo.svg` | MIT OR Apache-2.0, like the code ([`LICENSE-MIT`](LICENSE-MIT), [`LICENSE-APACHE`](LICENSE-APACHE)) | Marketing-site logo for www.eestiword.ee |",
    ]
    extra.extend(
        f"| `crates/ui-egui/icons/{name}` | Tan Silliksaar | original drawing for EestiWord proofing-tool choices | MIT OR Apache-2.0 | UI icon |"
        for name in (
            "proofAi.svg",
            "proofAnthropic.svg",
            "proofAzure.svg",
            "proofBuiltin.svg",
            "proofDeepseek.svg",
            "proofGemini.svg",
            "proofGroq.svg",
            "proofMistral.svg",
            "proofOff.svg",
            "proofOpenai.svg",
            "proofOpenrouter.svg",
            "proofTartu.svg",
            "proofTogether.svg",
            "proofVabamorf.svg",
            "proofXai.svg",
        )
    )
    missing = [row for row in extra if row.split("|")[1].strip() not in text]
    if missing:
        insert_at = text.find(marker)
        if insert_at == -1:
            text = text.rstrip() + "\n" + "\n".join(missing) + "\n"
        else:
            line_end = text.find("\n", insert_at)
            text = text[: line_end + 1] + "\n".join(missing) + "\n" + text[line_end + 1 :]
    write_if_changed(ROOT / "ATTRIBUTION.md", text)


def apply_source_branding() -> None:
    replace_in_file(
        "crates/ui-egui/src/os_window.rs",
        [
            ('LaunchIdentity::Stable => "WordCraft"', 'LaunchIdentity::Stable => "EestiWord"'),
            ('LaunchIdentity::NightlyV1 => "WordCraft Nightly"', 'LaunchIdentity::NightlyV1 => "EestiWord Nightly"'),
            ('assert_eq!(name_for(LaunchIdentity::Stable), "WordCraft");', 'assert_eq!(name_for(LaunchIdentity::Stable), "EestiWord");'),
            (
                'assert_eq!(name_for(LaunchIdentity::NightlyV1), "WordCraft Nightly");',
                'assert_eq!(name_for(LaunchIdentity::NightlyV1), "EestiWord Nightly");',
            ),
        ],
    )
    replace_in_file(
        "crates/ui-egui/src/lib.rs",
        [('name: "WordCraft"', 'name: "EestiWord"')],
    )
    replace_in_file(
        "crates/ui-egui/src/chrome/title_bar.rs",
        [
            ('Title::new("WordCraft")', 'Title::new("EestiWord")'),
            (
                'tl!("Join the ArtCraft community on Discord")',
                'tl!("EestiWord on GitHub")',
            ),
        ],
    )
    replace_in_file(
        "crates/ui-egui/src/credits.rs",
        [
            (
                '"A free, open-source word processor written from scratch in Rust.\\nPart of the Crafting Apps from the ArtCraft team."',
                '"EestiWord by Tan Silliksaar.\\nA modified version of WordCraft, a free open-source word processor.\\nBased on WordCraft by the ArtCraft team."',
            ),
            (
                'tl!("A free, open-source word processor written from scratch in Rust.\\nPart of the Crafting Apps from the ArtCraft team.")',
                'tl!("EestiWord by Tan Silliksaar.\\nA modified version of WordCraft, a free open-source word processor.\\nBased on WordCraft by the ArtCraft team.")',
            ),
            ('tl!("WordCraft")', 'tl!("EestiWord")'),
            (
                'AboutLink::new("getartcraft.com/apps/wordcraft".to_string(), "https://getartcraft.com/apps/wordcraft")',
                f'AboutLink::new("github.com/tan-silliksaar/EestiWord".to_string(), "{GITHUB}")',
            ),
            (
                'AboutLink::new("Join us on Discord: discord.gg/artcraft".to_string(), "https://discord.gg/artcraft")',
                f'AboutLink::new("Upstream WordCraft: github.com/storytold/wordcraft".to_string(), "{UPSTREAM}")',
            ),
            (
                'AboutLink::new("Source code: github.com/storytold/wordcraft".to_string(), "https://github.com/storytold/wordcraft")',
                f'AboutLink::new("Source code: github.com/tan-silliksaar/EestiWord".to_string(), "{GITHUB}")',
            ),
            (
                'AboutLink::new("Report a problem".to_string(), "https://github.com/storytold/wordcraft/issues")',
                f'AboutLink::new("Report a problem".to_string(), "{GITHUB_ISSUES}")',
            ),
            (
                'AboutLink::new(tl!("getartcraft.com/apps/wordcraft").to_string(), "https://getartcraft.com/apps/wordcraft")',
                f'AboutLink::new(tl!("github.com/tan-silliksaar/EestiWord").to_string(), "{GITHUB}")',
            ),
            (
                'AboutLink::new(tl!("Join us on Discord: discord.gg/artcraft").to_string(), "https://discord.gg/artcraft")',
                f'AboutLink::new(tl!("Upstream WordCraft: github.com/storytold/wordcraft").to_string(), "{UPSTREAM}")',
            ),
            (
                'AboutLink::new(tl!("Source code: github.com/storytold/wordcraft").to_string(), "https://github.com/storytold/wordcraft")',
                f'AboutLink::new(tl!("Source code: github.com/tan-silliksaar/EestiWord").to_string(), "{GITHUB}")',
            ),
            ('assert_eq!(name, "WordCraft Nightly");', 'assert_eq!(name, "EestiWord Nightly");'),
            ('assert_eq!(name, "WordCraft");', 'assert_eq!(name, "EestiWord");'),
            (
                'assert!(nightly.links.iter().any(|link| link.url == "https://github.com/storytold/wordcraft/issues"));',
                f'assert!(nightly.links.iter().any(|link| link.url == "{GITHUB_ISSUES}"));',
            ),
            (
                'assert!(!stable.links.iter().any(|link| link.url == "https://github.com/storytold/wordcraft/issues"));',
                f'assert!(!stable.links.iter().any(|link| link.url == "{GITHUB_ISSUES}"));',
            ),
        ],
    )
    replace_in_file(
        "crates/ui-egui/src/prefs.rs",
        [
            ("show_discord: true,", "show_discord: false,"),
            (
                "language: i18n::AUTO.into(),",
                'language: if cfg!(test) { i18n::AUTO.into() } else { i18n::DEFAULT.into() },',
            ),
        ],
    )
    replace_in_file(
        "crates/ui-egui/src/options.rs",
        [
            (
                '("language.interface", Choice(crate::i18n::AUTO.to_string()))',
                '("language.interface", Choice(if cfg!(test) { crate::i18n::AUTO.to_string() } else { crate::i18n::DEFAULT.to_string() }))',
            )
        ],
    )
    replace_in_file(
        "crates/ui-egui/src/app/commands.rs",
        [
            (
                'self.canvas.open_url = Some("https://discord.gg/artcraft".into());',
                f'self.canvas.open_url = Some("{GITHUB}".into());',
            )
        ],
    )
    replace_in_file(
        "crates/ui-egui/src/chrome/tests.rs",
        [
            (
                'Some("https://discord.gg/artcraft")',
                f'Some("{GITHUB}")',
            )
        ],
    )
    replace_in_file(
        "crates/ui-egui/src/tests/chrome.rs",
        [('assert_eq!(a.window_title(), "WordCraft"', 'assert_eq!(a.window_title(), "EestiWord"')],
    )
    replace_in_file(
        "apps/wordcraft/src/native_menu.rs",
        [
            ('const APP_NAME: &str = "WordCraft";', 'const APP_NAME: &str = "EestiWord";'),
            ('const ABOUT: &str = "About WordCraft";', 'const ABOUT: &str = "About EestiWord";'),
            ('const QUIT: &str = "Quit WordCraft";', 'const QUIT: &str = "Quit EestiWord";'),
            (
                'The catalogs translate "About WordCraft" and have no "About {app}" row.',
                'The catalogs translate "About EestiWord" and have no "About {app}" row.',
            ),
            (
                'if s == "About WordCraft" { "Über WordCraft".to_owned() }',
                'if s == "About EestiWord" { "Über EestiWord".to_owned() }',
            ),
            ('assert_eq!(about.label, "Über WordCraft");', 'assert_eq!(about.label, "Über EestiWord");'),
        ],
    )
    replace_in_file(
        "apps/wordcraft/build.rs",
        [
            (
                '.set("ProductName", if nightly { "WordCraft Nightly" } else { "WordCraft" })',
                '.set("ProductName", if nightly { "EestiWord Nightly" } else { "EestiWord" })',
            ),
            (
                '.set("FileDescription", if nightly { "WordCraft Nightly word processor" } else { "WordCraft word processor" })',
                '.set("FileDescription", if nightly { "EestiWord Nightly word processor" } else { "EestiWord word processor" })',
            ),
            ('.set("CompanyName", "Learning Machines LLC")', '.set("CompanyName", "Tan Silliksaar")'),
            (
                '.set("LegalCopyright", "Copyright (c) the WordCraft authors. MIT OR Apache-2.0.")',
                '.set("LegalCopyright", "Copyright (c) 2026 ArtCraft Team and the WordCraft contributors. EestiWord modifications Copyright (c) 2027 Tan Silliksaar. MIT OR Apache-2.0.")',
            ),
        ],
    )
    replace_in_file(
        "apps/wordcraft/src/build_flavor.rs",
        [
            (
                'BuildFlavor::NightlyV1 => format!("WordCraft {stable} (nightly-v1)")',
                'BuildFlavor::NightlyV1 => format!("EestiWord {stable} (nightly-v1)")',
            ),
            (
                'assert_eq!(version(BuildFlavor::NightlyV1, "0.18.1"), "WordCraft 0.18.1 (nightly-v1)");',
                'assert_eq!(version(BuildFlavor::NightlyV1, "0.18.1"), "EestiWord 0.18.1 (nightly-v1)");',
            ),
        ],
    )
    replace_in_file(
        "apps/wordcraft-web/index.html",
        [
            ("<title>WordCraft</title>", "<title>Eesti Word</title>"),
            ('href="../../assets/app-icon/wordcraft.ico"', 'href="../../assets/app-icon/eestiword.ico"'),
            ("Loading WordCraft&hellip;", "Loading Eesti Word&hellip;"),
            ('<html lang="en">', '<html lang="et">'),
        ],
    )
    replace_in_file(
        "crates/mcp/src/server.rs",
        [
            (
                'Community: https://discord.gg/artcraft · https://getartcraft.com/apps/wordcraft · https://github.com/storytold/wordcraft',
                f'Community: {GITHUB} · upstream {UPSTREAM}',
            ),
            (
                'website_url: Some("https://getartcraft.com/apps/wordcraft".into())',
                f'website_url: Some("{GITHUB}".into())',
            ),
            ('title: "WordCraft"', 'title: "EestiWord"'),
        ],
    )
    replace_in_file(
        "crates/mcp/src/tests/oracle.rs",
        [
            (
                '"serverInfo": {"name": "wordcraft", "title": "WordCraft", "version": env!("CARGO_PKG_VERSION"), "websiteUrl": "https://getartcraft.com/apps/wordcraft"}',
                f'"serverInfo": {{"name": "wordcraft", "title": "EestiWord", "version": env!("CARGO_PKG_VERSION"), "websiteUrl": "{GITHUB}"}}',
            ),
            (
                'Community: https://discord.gg/artcraft · https://getartcraft.com/apps/wordcraft · https://github.com/storytold/wordcraft',
                f'Community: {GITHUB} · upstream {UPSTREAM}',
            ),
        ],
    )
    replace_in_file(
        "packaging/linux/ai.storyteller.wordcraft.desktop",
        [("Name=WordCraft", "Name=EestiWord")],
    )
    replace_in_file(
        "packaging/linux/ai.storyteller.wordcraft.metainfo.xml.in",
        [
            ("<name>WordCraft</name>", "<name>EestiWord</name>"),
            ("<name>Learning Machines LLC</name>", "<name>Tan Silliksaar</name>"),
            (
                "WordCraft is a fast, open-source word processor",
                "EestiWord by Tan Silliksaar is a fast, open-source word processor based on WordCraft",
            ),
            (
                '<url type="homepage">https://getartcraft.com/apps/wordcraft</url>',
                f'<url type="homepage">{GITHUB}</url>',
            ),
            (
                '<url type="bugtracker">https://github.com/storytold/wordcraft/issues</url>',
                f'<url type="bugtracker">{GITHUB_ISSUES}</url>',
            ),
            (
                '<url type="help">https://github.com/storytold/wordcraft</url>',
                f'<url type="help">{GITHUB}</url>',
            ),
            (
                '<url type="contact">https://discord.gg/artcraft</url>',
                f'<url type="contact">{GITHUB}</url>',
            ),
        ],
    )
    replace_in_file(
        "packaging/linux/nfpm.yaml",
        [
            ("vendor: Learning Machines LLC", "vendor: Tan Silliksaar"),
            ("homepage: https://getartcraft.com/apps/wordcraft", f"homepage: {GITHUB}"),
        ],
    )
    replace_in_file(
        "packaging/windows/wordcraft.wxs",
        [
            ('<Package Name="WordCraft" Manufacturer="Learning Machines LLC"', '<Package Name="EestiWord" Manufacturer="Tan Silliksaar"'),
            (
                'SummaryInformation Description="WordCraft word processor" Manufacturer="Learning Machines LLC"',
                'SummaryInformation Description="EestiWord word processor" Manufacturer="Tan Silliksaar"',
            ),
            (
                'DowngradeErrorMessage="A newer version of WordCraft is already installed."',
                'DowngradeErrorMessage="A newer version of EestiWord is already installed."',
            ),
            (
                '<Property Id="ARPURLINFOABOUT" Value="https://getartcraft.com/apps/wordcraft" />',
                f'<Property Id="ARPURLINFOABOUT" Value="{GITHUB}" />',
            ),
            (
                '<Property Id="ARPURLUPDATEINFO" Value="https://getartcraft.com/apps/wordcraft" />',
                f'<Property Id="ARPURLUPDATEINFO" Value="{GITHUB}" />',
            ),
            (
                '<Property Id="ARPHELPLINK" Value="https://discord.gg/artcraft" />',
                f'<Property Id="ARPHELPLINK" Value="{GITHUB}" />',
            ),
            (
                '<Property Id="WIXUI_EXITDIALOGOPTIONALCHECKBOXTEXT" Value="Launch WordCraft" />',
                '<Property Id="WIXUI_EXITDIALOGOPTIONALCHECKBOXTEXT" Value="Launch EestiWord" />',
            ),
            ('<Directory Id="CraftSuiteFolder" Name="ArtCraft">', '<Directory Id="CraftSuiteFolder" Name="EestiWord">'),
            ('<Feature Id="Main" Title="WordCraft" Level="1">', '<Feature Id="Main" Title="EestiWord" Level="1">'),
            (
                '<Shortcut Id="StartMenuShortcut" Directory="ProgramMenuFolder" Name="WordCraft" Description="WordCraft word processor"',
                '<Shortcut Id="StartMenuShortcut" Directory="ProgramMenuFolder" Name="EestiWord" Description="EestiWord word processor"',
            ),
            (
                '<RegistryValue Root="HKMU" Key="Software\\WordCraft\\Capabilities" Name="ApplicationName" Value="WordCraft" Type="string" />',
                '<RegistryValue Root="HKMU" Key="Software\\WordCraft\\Capabilities" Name="ApplicationName" Value="EestiWord" Type="string" />',
            ),
            (
                '<RegistryValue Root="HKMU" Key="Software\\Classes\\Applications\\wordcraft.exe" Name="FriendlyAppName" Value="WordCraft" Type="string" />',
                '<RegistryValue Root="HKMU" Key="Software\\Classes\\Applications\\wordcraft.exe" Name="FriendlyAppName" Value="EestiWord" Type="string" />',
            ),
        ],
    )
    replace_in_file(
        "packaging/windows/install-policy.wxi",
        [
            ("\\ArtCraft\\WordCraft\\", "\\EestiWord\\WordCraft\\"),
            (
                "New copies use the ArtCraft folder under Programs.",
                "New copies use the EestiWord folder under Programs.",
            ),
        ],
    )
    replace_in_file(
        "packaging/windows/check-install-policy.ps1",
        [
            ("-ne 'ArtCraft'", "-ne 'EestiWord'"),
            ("per-user ArtCraft suite root", "per-user EestiWord suite root"),
            ("PASS ArtCraft Launcher:", "PASS EestiWord installer:"),
            ("under the ArtCraft suite folder", "under the EestiWord suite folder"),
            ('"ArtCraft\\$($policy.name)"', '"EestiWord\\$($policy.name)"'),
            ('"Programs\\ArtCraft\\$($policy.name)"', '"Programs\\EestiWord\\$($policy.name)"'),
        ],
    )
    replace_in_file(
        "packaging/windows/INSTALLATION.md",
        [("Programs\\ArtCraft\\<App>", "Programs\\EestiWord\\WordCraft")],
    )
    replace_in_file(
        "ACCESSIBILITY.md",
        [
            (
                "or let us know in the [ArtCraft Discord](https://discord.gg/artcraft) if GitHub's issue form gets in the way",
                f"or open an issue at [{GITHUB_ISSUES}]({GITHUB_ISSUES}) if GitHub's issue form gets in the way",
            )
        ],
    )
    apply_sample()
    replace_in_file(
        "crates/engine/src/sample.rs",
        [('link: Some("https://getartcraft.com/".into())', f'link: Some("{GITHUB}".into())')],
    )
    replace_in_file(
        "crates/engine/src/cmd/tools/tests.rs",
        [
            ('{"text": "Membership"}', '{"text": "Liikmesus"}'),
            ('ends_with("Membership")', 'ends_with("Liikmesus")'),
        ],
    )
    replace_in_file(
        "crates/engine/src/cmd/packs.rs",
        [("Session::new(crate::sample::sample_document())", "Session::new(wordcraft_doc::Document::new())")],
    )
    replace_in_file(
        "crates/ui-egui/src/i18n/audit.rs",
        [
            (
                'matches!(plain, "WordCraft" | "WordCraft User" | "Discord"',
                'matches!(plain, "EestiWord" | "WordCraft" | "WordCraft User" | "Discord"',
            )
        ],
    )

    postinst = ROOT / "packaging/linux/postinst.sh"
    if postinst.exists():
        text = postinst.read_text(encoding="utf-8")
        needle = "# deb runs this as postinst"
        guard = (
            "# EestiWord: a modified package must not add the ArtCraft apt/rpm repositories.\n"
            "artcraft_apt() { return 0; }\n"
            "artcraft_rpm() { return 0; }\n\n"
        )
        if "EestiWord: a modified package must not add the ArtCraft" not in text and needle in text:
            text = text.replace(needle, guard + needle, 1)
            postinst.write_text(text, encoding="utf-8")
            print("updated packaging/linux/postinst.sh")


def verify() -> None:
    problems: list[str] = []
    for rel in BRAND_FILES:
        if (ROOT / rel).exists():
            problems.append(f"ArtCraft brand file still present: {rel}")
    readme = (ROOT / "README.md").read_text(encoding="utf-8")
    if not readme.startswith("# EestiWord\n"):
        problems.append("README.md does not start with the EestiWord section")
    if "\n# WordCraft\n" not in readme:
        problems.append("README.md is missing the WordCraft section")
    notice = (ROOT / "NOTICE").read_text(encoding="utf-8")
    if "Copyright (c) 2026 ArtCraft Team and the WordCraft contributors." not in notice:
        problems.append("NOTICE lost the original WordCraft copyright")
    if "Tan Silliksaar" not in notice:
        problems.append("NOTICE is missing the EestiWord modification notice")
    attribution = (ROOT / "ATTRIBUTION.md").read_text(encoding="utf-8")
    if "Policy (mandatory)" not in attribution:
        problems.append("ATTRIBUTION.md lost the asset policy paragraph")
    if "| `docs/brand/" in attribution:
        problems.append("ATTRIBUTION.md still lists ArtCraft brand files")
    sample = (ROOT / "crates/engine/src/sample.rs").read_text(encoding="utf-8")
    if "Avatud stuudio käsiraamat" not in sample:
        problems.append("sample.rs is missing the Estonian sample document")
    if problems:
        print("branding verification failed:", file=sys.stderr)
        for problem in problems:
            print(f"  {problem}", file=sys.stderr)
        sys.exit(1)
    print("branding verification passed")


def apply_sample() -> None:
    src = ROOT / "eestiword" / "sample.rs"
    dst = ROOT / "crates/engine/src/sample.rs"
    if src.exists():
        write_if_changed(dst, src.read_text(encoding="utf-8"))


def apply_i18n() -> None:
    overlay = ROOT / "eestiword" / "i18n" / "apply-et.py"
    if overlay.exists():
        subprocess.run([sys.executable, str(overlay)], cwd=ROOT, check=True)
    path = ROOT / "crates/ui-egui/src/i18n.rs"
    text = path.read_text(encoding="utf-8")
    new = text
    if 'pub const DEFAULT: &str = "et";' not in new:
        new = new.replace(
            'pub const AUTO: &str = "auto";\n',
            'pub const AUTO: &str = "auto";\n\n/// EestiWord\'s default interface language.\npub const DEFAULT: &str = "et";\n',
            1,
        )
    new = new.replace(
        "first_starting(tags.iter().map(String::as_str), starts_by_itself).unwrap_or(Lang::EN)",
        "first_starting(tags.iter().map(String::as_str), starts_by_itself).unwrap_or_else(fallback_lang)",
    )
    if "fn fallback_lang()" not in new:
        new = new.replace(
            "/// The system language (looked up once).",
            "/// The language used when the system language is missing or unsupported.\n"
            "fn fallback_lang() -> Lang {\n"
            "    Lang::from_code(DEFAULT).unwrap_or(Lang::EN)\n"
            "}\n\n"
            "/// The system language (looked up once).",
            1,
        )
    if new != text:
        path.write_text(new, encoding="utf-8")
        print("updated crates/ui-egui/src/i18n.rs")


def main() -> None:
    remove_brand_files()
    update_notice()
    update_attribution()
    apply_source_branding()
    apply_i18n()
    regen = ROOT / "eestiword" / "regen-readme.sh"
    subprocess.run(["sh", str(regen)], cwd=ROOT, check=True)
    verify()


if __name__ == "__main__":
    main()
