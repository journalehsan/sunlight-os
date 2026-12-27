# Rendering target sources

The capture and selection date was 2026-12-27 on the operator's workstation.
The manifest pins each retained file, including the license notices. Generated
artifacts use the identical served bytes on both engines.

| Target IDs | Source and revision | License and changes |
| --- | --- | --- |
| `wikipedia-rust` | [Rust (programming language) revision 1393141492](https://en.wikipedia.org/w/index.php?title=Rust_(programming_language)&oldid=1393141492) by Wikipedia contributors, and [file history for the Rust logo](https://commons.wikimedia.org/wiki/File:Rust_programming_language_black_logo.svg) by the Rust Foundation | Article derivative under [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/). The unmodified standalone logo is [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The snapshot preserves the lead, history and opening syntax section through Hello World. It uses an authored heading, table of contents and stylesheet. MediaWiki UI, scripts, styles, remote image variants, video, later sections and many presentational attributes were removed. The logo replaces its remote thumbnail. External links remain informational. |
| `zen-paper`, `zen-night` | [CSS Zen Garden](https://www.csszengarden.com/) inspired this original common document and its two original designs | Repository-authored HTML and CSS. No upstream text, CSS, fonts, graphics or design assets are included. These exercise related CSS capabilities and have their own visual baselines. |
| `todomvc-vanillajs` | [TasteJS VanillaJS, release 1.3.1 commit d69828232d2ab3881d33d41d3a4df4ed7947c7d7](https://github.com/tastejs/todomvc/tree/d69828232d2ab3881d33d41d3a4df4ed7947c7d7/examples/vanillajs), originally by Oscar Godson, refactored by Christoph Burgmer | MIT. The seven application scripts are unchanged. The two stylesheets were relocated under `vendor/`. The auxiliary common script was omitted because it includes network-facing site functions. The upstream TodoMVC source license is included. |
| TodoMVC styles | [TasteJS common CSS 1.0.1](https://cdn.jsdelivr.net/npm/todomvc-common@1.0.1/base.css) and [Sindre Sorhus app CSS 2.0.1](https://cdn.jsdelivr.net/npm/todomvc-app-css@2.0.1/index.css) | Common stylesheet is MIT, with its notice under `vendor/`. App CSS is [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) and includes its original two data-SVG checkbox indicators. The stylesheets are unmodified. No optional web fonts were acquired. |
| `wpt-flex-gap-position`, `wpt-flex-gap-horizontal` | [Web Platform Tests commit 4ad746aa56904f76f7ae069c404c66de1e30564d](https://github.com/web-platform-tests/wpt/tree/4ad746aa56904f76f7ae069c404c66de1e30564d/css/css-flexbox). Ting-Yu Lin and Mozilla contributed `flexbox-gap-position-absolute`. Adam Argyle contributed `gap-001-ltr`. | WPT 3-clause BSD license retained. Both upstream documents and their references are byte-for-byte copies. HTTPS specification and author links are metadata. No test assets were required. |
| `wpt-mismatch-control` | [WPT infrastructure reftest at the same commit](https://github.com/web-platform-tests/wpt/tree/4ad746aa56904f76f7ae069c404c66de1e30564d/infrastructure/reftest) | WPT 3-clause BSD. The mismatch page and red reference are unchanged. This is a comparator self-test published upstream. |
| `todo-event-control`, `reftest-mismatch-control` | Repository-authored local controls | The former covers the production fixture event path using a small task list. The latter exercises mismatch evaluation with independent colored blocks. |

Example.com, Hacker News and an RTL Wikipedia article are deferred.

## Manjaro homepage derivative

The Manjaro project's [website source at 8dfb4ea](https://github.com/manjaro/website/tree/8dfb4ea496e3477d5dcf3eb50f0f69e9727782c0)
is distributed under [Apache License 2.0](site/manjaro/LICENSE.txt).
The static fixture adapts the navigation and the hero, rolling release
and enterprise text from the official homepage. It includes the upstream
`desktops.webp` and `branch.webp` unchanged. The HTML and CSS are adapted
for standalone, local rendering. The wide hero and rolling sections retain
two Grid tracks. The fixture uses local fragment links and omits the upstream
search, script bundles, logo, icon, company photo, full footer, web fonts
and secondary routes. The Manjaro name identifies the source.
