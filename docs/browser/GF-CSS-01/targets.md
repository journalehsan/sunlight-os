# Golden Fish rendering targets

Run `final-fixed`

Reference `Mozilla Firefox 162.0.2` · fixture revision `2026-12-27.2`

| Target / viewport | Rendering evidence | Golden Fish structure | Golden Fish interaction | Reftest | Initial differing pixels |
| --- | --- | --- | --- | --- | ---: |
| wikipedia-rust/1280x720 | PASS | FAIL | PASS | NOT_RUN | 21.818% |
| wikipedia-rust/500x844 | PASS | FAIL | PASS | NOT_RUN | 18.622% |
| zen-paper/1440x900 | PASS | PASS | NOT_RUN | NOT_RUN | 4.908% |
| zen-paper/500x844 | PASS | PASS | NOT_RUN | NOT_RUN | 21.508% |
| zen-night/1440x900 | PASS | PASS | NOT_RUN | NOT_RUN | 4.899% |
| zen-night/500x844 | PASS | PASS | NOT_RUN | NOT_RUN | 21.478% |
| todomvc-vanillajs/800x600 | PASS | PASS | FAIL | NOT_RUN | 29.041% |
| todo-event-control/800x600 | PASS | PASS | PASS | NOT_RUN | 2.872% |
| wpt-flex-gap-position/800x600 | PASS | PASS | NOT_RUN | PASS | 0.095% |
| wpt-flex-gap-horizontal/800x600 | PASS | PASS | NOT_RUN | PASS | 2.701% |
| wpt-mismatch-control/800x600 | PASS | NOT_RUN | NOT_RUN | PASS | 0.000% |
| reftest-mismatch-control/800x600 | PASS | NOT_RUN | NOT_RUN | PASS | 0.000% |
| manjaro-homepage/1440x900 | PASS | FAIL | NOT_RUN | NOT_RUN | 73.357% |
| manjaro-homepage/500x844 | PASS | FAIL | NOT_RUN | NOT_RUN | 62.778% |

## wikipedia-rust/1280x720

### initial

[Golden Fish PNG](<wikipedia-rust/1280x720/initial/actual.png>) · [Firefox PNG](<../GF-RENDERING-TARGETS-01/wikipedia-rust/1280x720/initial/firefox.png>) · [Side by side (Golden Fish left)](<wikipedia-rust/1280x720/initial/side-by-side.png>) · [Raw RGB difference](<wikipedia-rust/1280x720/initial/diff.png>) · [Golden Fish diagnostics](<wikipedia-rust/1280x720/initial/golden-fish.json.gz>) · [Firefox diagnostics](<wikipedia-rust/1280x720/initial/firefox.json>) · [Element differences](<wikipedia-rust/1280x720/initial/geometry-differences.json>) · [Harness fixture](<wikipedia-rust/1280x720/initial/fixture.json>)

201,075 differing pixels · mean RGB absolute delta 17.066 · max 255

Golden Fish checks `{'PASS': 13, 'FAIL': 1}` · Firefox checks `{'PASS': 14}`
- Golden Fish **FAIL** `{"expected": "loaded", "type": "resource", "url": "rust-logo.svg"}` observed `['invalid']`
- image resource "rust-logo.svg": Invalid: SVG InvalidSvg

### scroll

[Golden Fish PNG](<wikipedia-rust/1280x720/scroll/actual.png>) · [Firefox PNG](<../GF-RENDERING-TARGETS-01/wikipedia-rust/1280x720/scroll/firefox.png>) · [Side by side (Golden Fish left)](<wikipedia-rust/1280x720/scroll/side-by-side.png>) · [Raw RGB difference](<wikipedia-rust/1280x720/scroll/diff.png>) · [Golden Fish diagnostics](<wikipedia-rust/1280x720/scroll/golden-fish.json.gz>) · [Firefox diagnostics](<wikipedia-rust/1280x720/scroll/firefox.json>) · [Element differences](<wikipedia-rust/1280x720/scroll/geometry-differences.json>) · [Harness fixture](<wikipedia-rust/1280x720/scroll/fixture.json>)

152,327 differing pixels · mean RGB absolute delta 17.378 · max 223

Golden Fish checks `{'PASS': 2}` · Firefox checks `{'PASS': 1}`
- image resource "rust-logo.svg": Invalid: SVG InvalidSvg

- Ordinary anchor navigation is outside the harness. The scroll checkpoint uses the production paint offset and a Firefox document scroll.
- Rabbit render diagnostic: box-shadow
- Rabbit render diagnostic: text-shadow
- one or more layout boxes use Rabbit's fallback display mode

Median timings and sample counts

| Engine | Measurement | Median | Samples |
| --- | --- | ---: | ---: |
| golden_fish_us | actual_png_encode_and_write | 1187 | 3 |
| golden_fish_us | cpu_paint | 2843 | 3 |
| golden_fish_us | document_load | 624 | 3 |
| golden_fish_us | engine_fixture_total | 37587 | 3 |
| golden_fish_us | fixture_eval_dom_and_controls_flush | 0 | 3 |
| golden_fish_us | html_parse_and_dom_build | 901 | 3 |
| golden_fish_us | image_decode | 35 | 3 |
| golden_fish_us | initial_layout | 11865 | 3 |
| golden_fish_us | initial_retained_scene_build | 4220 | 3 |
| golden_fish_us | initial_style_resolution | 11199 | 3 |
| golden_fish_us | loopback_http | 1663 | 3 |
| golden_fish_us | pixel_conversion | 1565 | 3 |
| golden_fish_us | resource_read | 0 | 3 |
| golden_fish_us | stylesheet_parsing | 82 | 3 |
| golden_fish_us | sunjs_evaluate | 0 | 3 |
| golden_fish_us | viewport_update | 0 | 3 |
| golden_fish_us | worker_wall | 38931 | 3 |
| golden_fish_usage_bytes_or_counts | connected_dom_nodes | 1854 | 3 |
| golden_fish_usage_bytes_or_counts | document_bytes | 53992 | 3 |
| golden_fish_usage_bytes_or_counts | layout_boxes | 1849 | 3 |
| golden_fish_usage_bytes_or_counts | peak_process_rss_bytes | 1.79036e+07 | 3 |
| golden_fish_usage_bytes_or_counts | resource_bytes | 3980 | 3 |
| golden_fish_usage_bytes_or_counts | retained_scene_objects | 3176 | 3 |
| firefox_navigation_ms | domContentLoadedEventEnd | 8 | 3 |
| firefox_navigation_ms | domInteractive | 7 | 3 |
| firefox_navigation_ms | loadEventEnd | 22 | 3 |
| firefox_navigation_ms | responseEnd | 1 | 3 |

## wikipedia-rust/500x844

### initial

[Golden Fish PNG](<wikipedia-rust/500x844/initial/actual.png>) · [Firefox PNG](<../GF-RENDERING-TARGETS-01/wikipedia-rust/500x844/initial/firefox.png>) · [Side by side (Golden Fish left)](<wikipedia-rust/500x844/initial/side-by-side.png>) · [Raw RGB difference](<wikipedia-rust/500x844/initial/diff.png>) · [Golden Fish diagnostics](<wikipedia-rust/500x844/initial/golden-fish.json.gz>) · [Firefox diagnostics](<wikipedia-rust/500x844/initial/firefox.json>) · [Element differences](<wikipedia-rust/500x844/initial/geometry-differences.json>) · [Harness fixture](<wikipedia-rust/500x844/initial/fixture.json>)

78,585 differing pixels · mean RGB absolute delta 15.248 · max 250

Golden Fish checks `{'PASS': 13, 'FAIL': 1}` · Firefox checks `{'PASS': 14}`
- Golden Fish **FAIL** `{"expected": "loaded", "type": "resource", "url": "rust-logo.svg"}` observed `['invalid']`
- image resource "rust-logo.svg": Invalid: SVG InvalidSvg

### scroll

[Golden Fish PNG](<wikipedia-rust/500x844/scroll/actual.png>) · [Firefox PNG](<../GF-RENDERING-TARGETS-01/wikipedia-rust/500x844/scroll/firefox.png>) · [Side by side (Golden Fish left)](<wikipedia-rust/500x844/scroll/side-by-side.png>) · [Raw RGB difference](<wikipedia-rust/500x844/scroll/diff.png>) · [Golden Fish diagnostics](<wikipedia-rust/500x844/scroll/golden-fish.json.gz>) · [Firefox diagnostics](<wikipedia-rust/500x844/scroll/firefox.json>) · [Element differences](<wikipedia-rust/500x844/scroll/geometry-differences.json>) · [Harness fixture](<wikipedia-rust/500x844/scroll/fixture.json>)

40,373 differing pixels · mean RGB absolute delta 8.649 · max 216

Golden Fish checks `{'PASS': 2}` · Firefox checks `{'PASS': 1}`
- image resource "rust-logo.svg": Invalid: SVG InvalidSvg

- Ordinary anchor navigation is outside the harness. The scroll checkpoint uses the production paint offset and a Firefox document scroll.
- Rabbit render diagnostic: box-shadow
- Rabbit render diagnostic: text-shadow
- one or more layout boxes use Rabbit's fallback display mode

Median timings and sample counts

| Engine | Measurement | Median | Samples |
| --- | --- | ---: | ---: |
| golden_fish_us | actual_png_encode_and_write | 548 | 3 |
| golden_fish_us | cpu_paint | 2296 | 3 |
| golden_fish_us | document_load | 715 | 3 |
| golden_fish_us | engine_fixture_total | 35088 | 3 |
| golden_fish_us | fixture_eval_dom_and_controls_flush | 0 | 3 |
| golden_fish_us | html_parse_and_dom_build | 987 | 3 |
| golden_fish_us | image_decode | 32 | 3 |
| golden_fish_us | initial_layout | 11352 | 3 |
| golden_fish_us | initial_retained_scene_build | 4101 | 3 |
| golden_fish_us | initial_style_resolution | 10719 | 3 |
| golden_fish_us | loopback_http | 1995 | 3 |
| golden_fish_us | pixel_conversion | 891 | 3 |
| golden_fish_us | resource_read | 0 | 3 |
| golden_fish_us | stylesheet_parsing | 83 | 3 |
| golden_fish_us | sunjs_evaluate | 0 | 3 |
| golden_fish_us | viewport_update | 0 | 3 |
| golden_fish_us | worker_wall | 36969 | 3 |
| golden_fish_usage_bytes_or_counts | connected_dom_nodes | 1854 | 3 |
| golden_fish_usage_bytes_or_counts | document_bytes | 53992 | 3 |
| golden_fish_usage_bytes_or_counts | layout_boxes | 1849 | 3 |
| golden_fish_usage_bytes_or_counts | peak_process_rss_bytes | 1.37994e+07 | 3 |
| golden_fish_usage_bytes_or_counts | resource_bytes | 3980 | 3 |
| golden_fish_usage_bytes_or_counts | retained_scene_objects | 3177 | 3 |
| firefox_navigation_ms | domContentLoadedEventEnd | 6 | 3 |
| firefox_navigation_ms | domInteractive | 6 | 3 |
| firefox_navigation_ms | loadEventEnd | 14 | 3 |
| firefox_navigation_ms | responseEnd | 1 | 3 |

## zen-paper/1440x900

### initial

[Golden Fish PNG](<zen-paper/1440x900/initial/actual.png>) · [Firefox PNG](<../GF-RENDERING-TARGETS-01/zen-paper/1440x900/initial/firefox.png>) · [Side by side (Golden Fish left)](<zen-paper/1440x900/initial/side-by-side.png>) · [Raw RGB difference](<zen-paper/1440x900/initial/diff.png>) · [Golden Fish diagnostics](<zen-paper/1440x900/initial/golden-fish.json.gz>) · [Firefox diagnostics](<zen-paper/1440x900/initial/firefox.json>) · [Element differences](<zen-paper/1440x900/initial/geometry-differences.json>) · [Harness fixture](<zen-paper/1440x900/initial/fixture.json>)

63,602 differing pixels · mean RGB absolute delta 4.824 · max 215

Golden Fish checks `{'PASS': 6}` · Firefox checks `{'PASS': 6}`

- Rabbit render diagnostic: box-shadow
- Rabbit render diagnostic: text-shadow
- one or more layout boxes use Rabbit's fallback display mode

Median timings and sample counts

| Engine | Measurement | Median | Samples |
| --- | --- | ---: | ---: |
| golden_fish_us | actual_png_encode_and_write | 972 | 3 |
| golden_fish_us | cpu_paint | 4760 | 3 |
| golden_fish_us | document_load | 722 | 3 |
| golden_fish_us | engine_fixture_total | 12513 | 3 |
| golden_fish_us | fixture_eval_dom_and_controls_flush | 0 | 3 |
| golden_fish_us | html_parse_and_dom_build | 54 | 3 |
| golden_fish_us | image_decode | 0 | 3 |
| golden_fish_us | initial_layout | 485 | 3 |
| golden_fish_us | initial_retained_scene_build | 126 | 3 |
| golden_fish_us | initial_style_resolution | 859 | 3 |
| golden_fish_us | loopback_http | 1478 | 3 |
| golden_fish_us | pixel_conversion | 2301 | 3 |
| golden_fish_us | resource_read | 0 | 3 |
| golden_fish_us | stylesheet_parsing | 94 | 3 |
| golden_fish_us | sunjs_evaluate | 0 | 3 |
| golden_fish_us | viewport_update | 0 | 3 |
| golden_fish_us | worker_wall | 14407 | 3 |
| golden_fish_usage_bytes_or_counts | connected_dom_nodes | 63 | 3 |
| golden_fish_usage_bytes_or_counts | document_bytes | 1026 | 3 |
| golden_fish_usage_bytes_or_counts | layout_boxes | 51 | 3 |
| golden_fish_usage_bytes_or_counts | peak_process_rss_bytes | 1.71663e+07 | 3 |
| golden_fish_usage_bytes_or_counts | resource_bytes | 771 | 3 |
| golden_fish_usage_bytes_or_counts | retained_scene_objects | 120 | 3 |
| firefox_navigation_ms | domContentLoadedEventEnd | 5 | 3 |
| firefox_navigation_ms | domInteractive | 5 | 3 |
| firefox_navigation_ms | loadEventEnd | 14 | 3 |
| firefox_navigation_ms | responseEnd | 2 | 3 |

## zen-paper/500x844

### initial

[Golden Fish PNG](<zen-paper/500x844/initial/actual.png>) · [Firefox PNG](<../GF-RENDERING-TARGETS-01/zen-paper/500x844/initial/firefox.png>) · [Side by side (Golden Fish left)](<zen-paper/500x844/initial/side-by-side.png>) · [Raw RGB difference](<zen-paper/500x844/initial/diff.png>) · [Golden Fish diagnostics](<zen-paper/500x844/initial/golden-fish.json.gz>) · [Firefox diagnostics](<zen-paper/500x844/initial/firefox.json>) · [Element differences](<zen-paper/500x844/initial/geometry-differences.json>) · [Harness fixture](<zen-paper/500x844/initial/fixture.json>)

90,764 differing pixels · mean RGB absolute delta 15.279 · max 215

Golden Fish checks `{'PASS': 6}` · Firefox checks `{'PASS': 6}`

- Rabbit render diagnostic: box-shadow
- Rabbit render diagnostic: text-shadow
- one or more layout boxes use Rabbit's fallback display mode

Median timings and sample counts

| Engine | Measurement | Median | Samples |
| --- | --- | ---: | ---: |
| golden_fish_us | actual_png_encode_and_write | 498 | 3 |
| golden_fish_us | cpu_paint | 2144 | 3 |
| golden_fish_us | document_load | 691 | 3 |
| golden_fish_us | engine_fixture_total | 7781 | 3 |
| golden_fish_us | fixture_eval_dom_and_controls_flush | 0 | 3 |
| golden_fish_us | html_parse_and_dom_build | 54 | 3 |
| golden_fish_us | image_decode | 0 | 3 |
| golden_fish_us | initial_layout | 519 | 3 |
| golden_fish_us | initial_retained_scene_build | 131 | 3 |
| golden_fish_us | initial_style_resolution | 1126 | 3 |
| golden_fish_us | loopback_http | 1508 | 3 |
| golden_fish_us | pixel_conversion | 906 | 3 |
| golden_fish_us | resource_read | 0 | 3 |
| golden_fish_us | stylesheet_parsing | 101 | 3 |
| golden_fish_us | sunjs_evaluate | 0 | 3 |
| golden_fish_us | viewport_update | 0 | 3 |
| golden_fish_us | worker_wall | 9931 | 3 |
| golden_fish_usage_bytes_or_counts | connected_dom_nodes | 63 | 3 |
| golden_fish_usage_bytes_or_counts | document_bytes | 1026 | 3 |
| golden_fish_usage_bytes_or_counts | layout_boxes | 54 | 3 |
| golden_fish_usage_bytes_or_counts | peak_process_rss_bytes | 1.0113e+07 | 3 |
| golden_fish_usage_bytes_or_counts | resource_bytes | 771 | 3 |
| golden_fish_usage_bytes_or_counts | retained_scene_objects | 120 | 3 |
| firefox_navigation_ms | domContentLoadedEventEnd | 5 | 3 |
| firefox_navigation_ms | domInteractive | 4 | 3 |
| firefox_navigation_ms | loadEventEnd | 12 | 3 |
| firefox_navigation_ms | responseEnd | 1 | 3 |

## zen-night/1440x900

### initial

[Golden Fish PNG](<zen-night/1440x900/initial/actual.png>) · [Firefox PNG](<../GF-RENDERING-TARGETS-01/zen-night/1440x900/initial/firefox.png>) · [Side by side (Golden Fish left)](<zen-night/1440x900/initial/side-by-side.png>) · [Raw RGB difference](<zen-night/1440x900/initial/diff.png>) · [Golden Fish diagnostics](<zen-night/1440x900/initial/golden-fish.json.gz>) · [Firefox diagnostics](<zen-night/1440x900/initial/firefox.json>) · [Element differences](<zen-night/1440x900/initial/geometry-differences.json>) · [Harness fixture](<zen-night/1440x900/initial/fixture.json>)

63,488 differing pixels · mean RGB absolute delta 4.677 · max 217

Golden Fish checks `{'PASS': 6}` · Firefox checks `{'PASS': 6}`

- Rabbit render diagnostic: box-shadow
- Rabbit render diagnostic: text-shadow
- one or more layout boxes use Rabbit's fallback display mode

Median timings and sample counts

| Engine | Measurement | Median | Samples |
| --- | --- | ---: | ---: |
| golden_fish_us | actual_png_encode_and_write | 1046 | 3 |
| golden_fish_us | cpu_paint | 5379 | 3 |
| golden_fish_us | document_load | 818 | 3 |
| golden_fish_us | engine_fixture_total | 13802 | 3 |
| golden_fish_us | fixture_eval_dom_and_controls_flush | 0 | 3 |
| golden_fish_us | html_parse_and_dom_build | 59 | 3 |
| golden_fish_us | image_decode | 0 | 3 |
| golden_fish_us | initial_layout | 530 | 3 |
| golden_fish_us | initial_retained_scene_build | 142 | 3 |
| golden_fish_us | initial_style_resolution | 895 | 3 |
| golden_fish_us | loopback_http | 1788 | 3 |
| golden_fish_us | pixel_conversion | 2453 | 3 |
| golden_fish_us | resource_read | 0 | 3 |
| golden_fish_us | stylesheet_parsing | 96 | 3 |
| golden_fish_us | sunjs_evaluate | 0 | 3 |
| golden_fish_us | viewport_update | 0 | 3 |
| golden_fish_us | worker_wall | 15750 | 3 |
| golden_fish_usage_bytes_or_counts | connected_dom_nodes | 63 | 3 |
| golden_fish_usage_bytes_or_counts | document_bytes | 1026 | 3 |
| golden_fish_usage_bytes_or_counts | layout_boxes | 51 | 3 |
| golden_fish_usage_bytes_or_counts | peak_process_rss_bytes | 1.71131e+07 | 3 |
| golden_fish_usage_bytes_or_counts | resource_bytes | 817 | 3 |
| golden_fish_usage_bytes_or_counts | retained_scene_objects | 120 | 3 |
| firefox_navigation_ms | domContentLoadedEventEnd | 6 | 3 |
| firefox_navigation_ms | domInteractive | 6 | 3 |
| firefox_navigation_ms | loadEventEnd | 15 | 3 |
| firefox_navigation_ms | responseEnd | 1 | 3 |

## zen-night/500x844

### initial

[Golden Fish PNG](<zen-night/500x844/initial/actual.png>) · [Firefox PNG](<../GF-RENDERING-TARGETS-01/zen-night/500x844/initial/firefox.png>) · [Side by side (Golden Fish left)](<zen-night/500x844/initial/side-by-side.png>) · [Raw RGB difference](<zen-night/500x844/initial/diff.png>) · [Golden Fish diagnostics](<zen-night/500x844/initial/golden-fish.json.gz>) · [Firefox diagnostics](<zen-night/500x844/initial/firefox.json>) · [Element differences](<zen-night/500x844/initial/geometry-differences.json>) · [Harness fixture](<zen-night/500x844/initial/fixture.json>)

90,638 differing pixels · mean RGB absolute delta 14.510 · max 217

Golden Fish checks `{'PASS': 6}` · Firefox checks `{'PASS': 6}`

- Rabbit render diagnostic: box-shadow
- Rabbit render diagnostic: text-shadow
- one or more layout boxes use Rabbit's fallback display mode

Median timings and sample counts

| Engine | Measurement | Median | Samples |
| --- | --- | ---: | ---: |
| golden_fish_us | actual_png_encode_and_write | 876 | 3 |
| golden_fish_us | cpu_paint | 3477 | 3 |
| golden_fish_us | document_load | 947 | 3 |
| golden_fish_us | engine_fixture_total | 11613 | 3 |
| golden_fish_us | fixture_eval_dom_and_controls_flush | 0 | 3 |
| golden_fish_us | html_parse_and_dom_build | 77 | 3 |
| golden_fish_us | image_decode | 0 | 3 |
| golden_fish_us | initial_layout | 728 | 3 |
| golden_fish_us | initial_retained_scene_build | 195 | 3 |
| golden_fish_us | initial_style_resolution | 1282 | 3 |
| golden_fish_us | loopback_http | 2051 | 3 |
| golden_fish_us | pixel_conversion | 1361 | 3 |
| golden_fish_us | resource_read | 0 | 3 |
| golden_fish_us | stylesheet_parsing | 136 | 3 |
| golden_fish_us | sunjs_evaluate | 0 | 3 |
| golden_fish_us | viewport_update | 0 | 3 |
| golden_fish_us | worker_wall | 13568 | 3 |
| golden_fish_usage_bytes_or_counts | connected_dom_nodes | 63 | 3 |
| golden_fish_usage_bytes_or_counts | document_bytes | 1026 | 3 |
| golden_fish_usage_bytes_or_counts | layout_boxes | 54 | 3 |
| golden_fish_usage_bytes_or_counts | peak_process_rss_bytes | 1.00884e+07 | 3 |
| golden_fish_usage_bytes_or_counts | resource_bytes | 817 | 3 |
| golden_fish_usage_bytes_or_counts | retained_scene_objects | 120 | 3 |
| firefox_navigation_ms | domContentLoadedEventEnd | 9 | 3 |
| firefox_navigation_ms | domInteractive | 8 | 3 |
| firefox_navigation_ms | loadEventEnd | 25 | 3 |
| firefox_navigation_ms | responseEnd | 1 | 3 |

## todomvc-vanillajs/800x600

### initial

[Golden Fish PNG](<todomvc-vanillajs/800x600/initial/actual.png>) · [Firefox PNG](<../GF-RENDERING-TARGETS-01/todomvc-vanillajs/800x600/initial/firefox.png>) · [Side by side (Golden Fish left)](<todomvc-vanillajs/800x600/initial/side-by-side.png>) · [Raw RGB difference](<todomvc-vanillajs/800x600/initial/diff.png>) · [Golden Fish diagnostics](<todomvc-vanillajs/800x600/initial/golden-fish.json.gz>) · [Firefox diagnostics](<todomvc-vanillajs/800x600/initial/firefox.json>) · [Element differences](<todomvc-vanillajs/800x600/initial/geometry-differences.json>) · [Harness fixture](<todomvc-vanillajs/800x600/initial/fixture.json>)

139,397 differing pixels · mean RGB absolute delta 2.945 · max 254

Golden Fish checks `{'PASS': 3}` · Firefox checks `{'PASS': 3}`

### ready

[Golden Fish PNG](<todomvc-vanillajs/800x600/ready/actual.png>) · [Firefox PNG](<../GF-RENDERING-TARGETS-01/todomvc-vanillajs/800x600/ready/firefox.png>) · [Side by side (Golden Fish left)](<todomvc-vanillajs/800x600/ready/side-by-side.png>) · [Raw RGB difference](<todomvc-vanillajs/800x600/ready/diff.png>) · [Golden Fish diagnostics](<todomvc-vanillajs/800x600/ready/golden-fish.json.gz>) · [Firefox diagnostics](<todomvc-vanillajs/800x600/ready/firefox.json>) · [Element differences](<todomvc-vanillajs/800x600/ready/geometry-differences.json>) · [Harness fixture](<todomvc-vanillajs/800x600/ready/fixture.json>)

131,475 differing pixels · mean RGB absolute delta 3.090 · max 254

Golden Fish checks `{'FAIL': 1, 'NOT_RUN': 1}` · Firefox checks `{'PASS': 1}`
- Golden Fish **FAIL** `{"op": "run_scripts"}` observed `None`
- Golden Fish **NOT_RUN** `{"expected": 0, "selector": ".todo-list li", "type": "count"}` observed `None`

### add

[Golden Fish PNG](<todomvc-vanillajs/800x600/add/actual.png>) · [Firefox PNG](<../GF-RENDERING-TARGETS-01/todomvc-vanillajs/800x600/add/firefox.png>) · [Side by side (Golden Fish left)](<todomvc-vanillajs/800x600/add/side-by-side.png>) · [Raw RGB difference](<todomvc-vanillajs/800x600/add/diff.png>) · [Golden Fish diagnostics](<todomvc-vanillajs/800x600/add/golden-fish.json.gz>) · [Firefox diagnostics](<todomvc-vanillajs/800x600/add/firefox.json>) · [Element differences](<todomvc-vanillajs/800x600/add/geometry-differences.json>) · [Harness fixture](<todomvc-vanillajs/800x600/add/fixture.json>)

175,505 differing pixels · mean RGB absolute delta 3.912 · max 254

Golden Fish checks `{'FAIL': 1, 'NOT_RUN': 4}` · Firefox checks `{'PASS': 1}`
- Golden Fish **FAIL** `{"op": "run_scripts"}` observed `None`
- Golden Fish **NOT_RUN** `{"op": "click", "selector": ".new-todo"}` observed `None`
- Golden Fish **NOT_RUN** `{"op": "text", "text": "Measure rendering"}` observed `None`
- Golden Fish **NOT_RUN** `{"key": "enter", "op": "key"}` observed `None`
- Golden Fish **NOT_RUN** `{"expected": "Measure rendering", "selector": ".todo-list li label", "type": "text"}` observed `None`

### toggle

[Golden Fish PNG](<todomvc-vanillajs/800x600/toggle/actual.png>) · [Firefox PNG](<../GF-RENDERING-TARGETS-01/todomvc-vanillajs/800x600/toggle/firefox.png>) · [Side by side (Golden Fish left)](<todomvc-vanillajs/800x600/toggle/side-by-side.png>) · [Raw RGB difference](<todomvc-vanillajs/800x600/toggle/diff.png>) · [Golden Fish diagnostics](<todomvc-vanillajs/800x600/toggle/golden-fish.json.gz>) · [Firefox diagnostics](<todomvc-vanillajs/800x600/toggle/firefox.json>) · [Element differences](<todomvc-vanillajs/800x600/toggle/geometry-differences.json>) · [Harness fixture](<todomvc-vanillajs/800x600/toggle/fixture.json>)

175,621 differing pixels · mean RGB absolute delta 3.719 · max 254

Golden Fish checks `{'FAIL': 1, 'NOT_RUN': 5}` · Firefox checks `{'PASS': 1}`
- Golden Fish **FAIL** `{"op": "run_scripts"}` observed `None`
- Golden Fish **NOT_RUN** `{"op": "click", "selector": ".new-todo"}` observed `None`
- Golden Fish **NOT_RUN** `{"op": "text", "text": "Measure rendering"}` observed `None`
- Golden Fish **NOT_RUN** `{"key": "enter", "op": "key"}` observed `None`
- Golden Fish **NOT_RUN** `{"op": "click", "selector": ".todo-list .toggle"}` observed `None`
- Golden Fish **NOT_RUN** `{"expected": 1, "selector": ".todo-list li.completed", "type": "count"}` observed `None`

### filter-active

[Golden Fish PNG](<todomvc-vanillajs/800x600/filter-active/actual.png>) · [Firefox PNG](<../GF-RENDERING-TARGETS-01/todomvc-vanillajs/800x600/filter-active/firefox.png>) · [Side by side (Golden Fish left)](<todomvc-vanillajs/800x600/filter-active/side-by-side.png>) · [Raw RGB difference](<todomvc-vanillajs/800x600/filter-active/diff.png>) · [Golden Fish diagnostics](<todomvc-vanillajs/800x600/filter-active/golden-fish.json.gz>) · [Firefox diagnostics](<todomvc-vanillajs/800x600/filter-active/firefox.json>) · [Element differences](<todomvc-vanillajs/800x600/filter-active/geometry-differences.json>) · [Harness fixture](<todomvc-vanillajs/800x600/filter-active/fixture.json>)

139,823 differing pixels · mean RGB absolute delta 3.031 · max 254

Golden Fish checks `{'FAIL': 1, 'NOT_RUN': 6}` · Firefox checks `{'PASS': 1}`
- Golden Fish **FAIL** `{"op": "run_scripts"}` observed `None`
- Golden Fish **NOT_RUN** `{"op": "click", "selector": ".new-todo"}` observed `None`
- Golden Fish **NOT_RUN** `{"op": "text", "text": "Measure rendering"}` observed `None`
- Golden Fish **NOT_RUN** `{"key": "enter", "op": "key"}` observed `None`
- Golden Fish **NOT_RUN** `{"op": "click", "selector": ".todo-list .toggle"}` observed `None`
- Golden Fish **NOT_RUN** `{"op": "click", "selector": ".filters a[href='#/active']"}` observed `None`
- Golden Fish **NOT_RUN** `{"expected": 0, "selector": ".todo-list li", "type": "count"}` observed `None`

### filter-completed

[Golden Fish PNG](<todomvc-vanillajs/800x600/filter-completed/actual.png>) · [Firefox PNG](<../GF-RENDERING-TARGETS-01/todomvc-vanillajs/800x600/filter-completed/firefox.png>) · [Side by side (Golden Fish left)](<todomvc-vanillajs/800x600/filter-completed/side-by-side.png>) · [Raw RGB difference](<todomvc-vanillajs/800x600/filter-completed/diff.png>) · [Golden Fish diagnostics](<todomvc-vanillajs/800x600/filter-completed/golden-fish.json.gz>) · [Firefox diagnostics](<todomvc-vanillajs/800x600/filter-completed/firefox.json>) · [Element differences](<todomvc-vanillajs/800x600/filter-completed/geometry-differences.json>) · [Harness fixture](<todomvc-vanillajs/800x600/filter-completed/fixture.json>)

175,621 differing pixels · mean RGB absolute delta 3.722 · max 254

Golden Fish checks `{'FAIL': 1, 'NOT_RUN': 7}` · Firefox checks `{'PASS': 1}`
- Golden Fish **FAIL** `{"op": "run_scripts"}` observed `None`
- Golden Fish **NOT_RUN** `{"op": "click", "selector": ".new-todo"}` observed `None`
- Golden Fish **NOT_RUN** `{"op": "text", "text": "Measure rendering"}` observed `None`
- Golden Fish **NOT_RUN** `{"key": "enter", "op": "key"}` observed `None`
- Golden Fish **NOT_RUN** `{"op": "click", "selector": ".todo-list .toggle"}` observed `None`
- Golden Fish **NOT_RUN** `{"op": "click", "selector": ".filters a[href='#/active']"}` observed `None`
- Golden Fish **NOT_RUN** `{"op": "click", "selector": ".filters a[href='#/completed']"}` observed `None`
- Golden Fish **NOT_RUN** `{"expected": 1, "selector": ".todo-list li.completed", "type": "count"}` observed `None`

### reload

[Golden Fish PNG](<todomvc-vanillajs/800x600/reload/actual.png>) · [Firefox PNG](<../GF-RENDERING-TARGETS-01/todomvc-vanillajs/800x600/filter-completed/firefox.png>) · [Side by side (Golden Fish left)](<todomvc-vanillajs/800x600/reload/side-by-side.png>) · [Raw RGB difference](<todomvc-vanillajs/800x600/reload/diff.png>) · [Golden Fish diagnostics](<todomvc-vanillajs/800x600/reload/golden-fish.json.gz>) · [Firefox diagnostics](<todomvc-vanillajs/800x600/reload/firefox.json>) · [Element differences](<todomvc-vanillajs/800x600/reload/geometry-differences.json>) · [Harness fixture](<todomvc-vanillajs/800x600/reload/fixture.json>)

175,621 differing pixels · mean RGB absolute delta 3.722 · max 254

Golden Fish checks `{'FAIL': 1, 'NOT_RUN': 9}` · Firefox checks `{'PASS': 2}`
- Golden Fish **FAIL** `{"op": "run_scripts"}` observed `None`
- Golden Fish **NOT_RUN** `{"op": "click", "selector": ".new-todo"}` observed `None`
- Golden Fish **NOT_RUN** `{"op": "text", "text": "Measure rendering"}` observed `None`
- Golden Fish **NOT_RUN** `{"key": "enter", "op": "key"}` observed `None`
- Golden Fish **NOT_RUN** `{"op": "click", "selector": ".todo-list .toggle"}` observed `None`
- Golden Fish **NOT_RUN** `{"op": "click", "selector": ".filters a[href='#/active']"}` observed `None`
- Golden Fish **NOT_RUN** `{"op": "click", "selector": ".filters a[href='#/completed']"}` observed `None`
- Golden Fish **NOT_RUN** `{"op": "navigate", "url": "reload requires a browser navigation lifecycle"}` observed `None`
- Golden Fish **NOT_RUN** `{"expected": "Measure rendering", "selector": ".todo-list li label", "type": "text"}` observed `None`
- Golden Fish **NOT_RUN** `{"expected": 1, "selector": ".todo-list li.completed", "type": "count"}` observed `None`

### remove

[Golden Fish PNG](<todomvc-vanillajs/800x600/remove/actual.png>) · [Firefox PNG](<../GF-RENDERING-TARGETS-01/todomvc-vanillajs/800x600/ready/firefox.png>) · [Side by side (Golden Fish left)](<todomvc-vanillajs/800x600/remove/side-by-side.png>) · [Raw RGB difference](<todomvc-vanillajs/800x600/remove/diff.png>) · [Golden Fish diagnostics](<todomvc-vanillajs/800x600/remove/golden-fish.json.gz>) · [Firefox diagnostics](<todomvc-vanillajs/800x600/remove/firefox.json>) · [Element differences](<todomvc-vanillajs/800x600/remove/geometry-differences.json>) · [Harness fixture](<todomvc-vanillajs/800x600/remove/fixture.json>)

131,475 differing pixels · mean RGB absolute delta 3.090 · max 254

Golden Fish checks `{'FAIL': 1, 'NOT_RUN': 9}` · Firefox checks `{'PASS': 1}`
- Golden Fish **FAIL** `{"op": "run_scripts"}` observed `None`
- Golden Fish **NOT_RUN** `{"op": "click", "selector": ".new-todo"}` observed `None`
- Golden Fish **NOT_RUN** `{"op": "text", "text": "Measure rendering"}` observed `None`
- Golden Fish **NOT_RUN** `{"key": "enter", "op": "key"}` observed `None`
- Golden Fish **NOT_RUN** `{"op": "click", "selector": ".todo-list .toggle"}` observed `None`
- Golden Fish **NOT_RUN** `{"op": "click", "selector": ".filters a[href='#/active']"}` observed `None`
- Golden Fish **NOT_RUN** `{"op": "click", "selector": ".filters a[href='#/completed']"}` observed `None`
- Golden Fish **NOT_RUN** `{"op": "navigate", "url": "reload requires a browser navigation lifecycle"}` observed `None`
- Golden Fish **NOT_RUN** `{"op": "click", "selector": ".clear-completed"}` observed `None`
- Golden Fish **NOT_RUN** `{"expected": 0, "selector": ".todo-list li", "type": "count"}` observed `None`

- Golden Fish fixture Web Storage and browser navigation/reload are outside the current host capability table. Inline application HTML insertion, lifecycle events, and hash routing require independent qualification.
- Rabbit render diagnostic: box-shadow
- Rabbit render diagnostic: form-control
- Rabbit render diagnostic: text-shadow
- one or more layout boxes use Rabbit's fallback display mode

Median timings and sample counts

| Engine | Measurement | Median | Samples |
| --- | --- | ---: | ---: |
| golden_fish_us | actual_png_encode_and_write | 872 | 3 |
| golden_fish_us | cpu_paint | 576 | 3 |
| golden_fish_us | document_load | 1000 | 3 |
| golden_fish_us | engine_fixture_total | 12744 | 3 |
| golden_fish_us | fixture_eval_dom_and_controls_flush | 0 | 3 |
| golden_fish_us | html_parse_and_dom_build | 142 | 3 |
| golden_fish_us | image_decode | 0 | 3 |
| golden_fish_us | initial_layout | 834 | 3 |
| golden_fish_us | initial_retained_scene_build | 147 | 3 |
| golden_fish_us | initial_style_resolution | 3094 | 3 |
| golden_fish_us | loopback_http | 2309 | 3 |
| golden_fish_us | pixel_conversion | 2104 | 3 |
| golden_fish_us | resource_read | 0 | 3 |
| golden_fish_us | stylesheet_parsing | 925 | 3 |
| golden_fish_us | sunjs_evaluate | 0 | 3 |
| golden_fish_us | viewport_update | 0 | 3 |
| golden_fish_us | worker_wall | 14817 | 3 |
| golden_fish_usage_bytes_or_counts | connected_dom_nodes | 105 | 3 |
| golden_fish_usage_bytes_or_counts | document_bytes | 1561 | 3 |
| golden_fish_usage_bytes_or_counts | layout_boxes | 84 | 3 |
| golden_fish_usage_bytes_or_counts | peak_process_rss_bytes | 1.11329e+07 | 3 |
| golden_fish_usage_bytes_or_counts | resource_bytes | 8352 | 3 |
| golden_fish_usage_bytes_or_counts | retained_scene_objects | 59 | 3 |
| firefox_navigation_ms | domContentLoadedEventEnd | 11 | 3 |
| firefox_navigation_ms | domInteractive | 10 | 3 |
| firefox_navigation_ms | loadEventEnd | 23 | 3 |
| firefox_navigation_ms | responseEnd | 1 | 3 |

## todo-event-control/800x600

### initial

[Golden Fish PNG](<todo-event-control/800x600/initial/actual.png>) · [Firefox PNG](<../GF-RENDERING-TARGETS-01/todo-event-control/800x600/initial/firefox.png>) · [Side by side (Golden Fish left)](<todo-event-control/800x600/initial/side-by-side.png>) · [Raw RGB difference](<todo-event-control/800x600/initial/diff.png>) · [Golden Fish diagnostics](<todo-event-control/800x600/initial/golden-fish.json.gz>) · [Firefox diagnostics](<todo-event-control/800x600/initial/firefox.json>) · [Element differences](<todo-event-control/800x600/initial/geometry-differences.json>) · [Harness fixture](<todo-event-control/800x600/initial/fixture.json>)

13,786 differing pixels · mean RGB absolute delta 2.085 · max 255

Golden Fish checks `{'PASS': 2}` · Firefox checks `{'PASS': 2}`

### add

[Golden Fish PNG](<todo-event-control/800x600/add/actual.png>) · [Firefox PNG](<../GF-RENDERING-TARGETS-01/todo-event-control/800x600/add/firefox.png>) · [Side by side (Golden Fish left)](<todo-event-control/800x600/add/side-by-side.png>) · [Raw RGB difference](<todo-event-control/800x600/add/diff.png>) · [Golden Fish diagnostics](<todo-event-control/800x600/add/golden-fish.json.gz>) · [Firefox diagnostics](<todo-event-control/800x600/add/firefox.json>) · [Element differences](<todo-event-control/800x600/add/geometry-differences.json>) · [Harness fixture](<todo-event-control/800x600/add/fixture.json>)

16,232 differing pixels · mean RGB absolute delta 2.736 · max 255

Golden Fish checks `{'PASS': 6}` · Firefox checks `{'PASS': 2}`

### toggle

[Golden Fish PNG](<todo-event-control/800x600/toggle/actual.png>) · [Firefox PNG](<../GF-RENDERING-TARGETS-01/todo-event-control/800x600/toggle/firefox.png>) · [Side by side (Golden Fish left)](<todo-event-control/800x600/toggle/side-by-side.png>) · [Raw RGB difference](<todo-event-control/800x600/toggle/diff.png>) · [Golden Fish diagnostics](<todo-event-control/800x600/toggle/golden-fish.json.gz>) · [Firefox diagnostics](<todo-event-control/800x600/toggle/firefox.json>) · [Element differences](<todo-event-control/800x600/toggle/geometry-differences.json>) · [Harness fixture](<todo-event-control/800x600/toggle/fixture.json>)

16,316 differing pixels · mean RGB absolute delta 2.742 · max 255

Golden Fish checks `{'PASS': 7}` · Firefox checks `{'PASS': 2}`

### remove

[Golden Fish PNG](<todo-event-control/800x600/remove/actual.png>) · [Firefox PNG](<../GF-RENDERING-TARGETS-01/todo-event-control/800x600/remove/firefox.png>) · [Side by side (Golden Fish left)](<todo-event-control/800x600/remove/side-by-side.png>) · [Raw RGB difference](<todo-event-control/800x600/remove/diff.png>) · [Golden Fish diagnostics](<todo-event-control/800x600/remove/golden-fish.json.gz>) · [Firefox diagnostics](<todo-event-control/800x600/remove/firefox.json>) · [Element differences](<todo-event-control/800x600/remove/geometry-differences.json>) · [Harness fixture](<todo-event-control/800x600/remove/fixture.json>)

14,787 differing pixels · mean RGB absolute delta 2.368 · max 255

Golden Fish checks `{'PASS': 7}` · Firefox checks `{'PASS': 1}`

- Rabbit render diagnostic: box-shadow
- Rabbit render diagnostic: text-shadow
- one or more layout boxes use Rabbit's fallback display mode

Median timings and sample counts

| Engine | Measurement | Median | Samples |
| --- | --- | ---: | ---: |
| golden_fish_us | actual_png_encode_and_write | 459 | 3 |
| golden_fish_us | cpu_paint | 917 | 3 |
| golden_fish_us | document_load | 865 | 3 |
| golden_fish_us | engine_fixture_total | 6052 | 3 |
| golden_fish_us | fixture_eval_dom_and_controls_flush | 0 | 3 |
| golden_fish_us | html_parse_and_dom_build | 62 | 3 |
| golden_fish_us | image_decode | 0 | 3 |
| golden_fish_us | initial_layout | 166 | 3 |
| golden_fish_us | initial_retained_scene_build | 21 | 3 |
| golden_fish_us | initial_style_resolution | 719 | 3 |
| golden_fish_us | loopback_http | 1273 | 3 |
| golden_fish_us | pixel_conversion | 1278 | 3 |
| golden_fish_us | resource_read | 0 | 3 |
| golden_fish_us | stylesheet_parsing | 47 | 3 |
| golden_fish_us | sunjs_evaluate | 0 | 3 |
| golden_fish_us | viewport_update | 0 | 3 |
| golden_fish_us | worker_wall | 7996 | 3 |
| golden_fish_usage_bytes_or_counts | connected_dom_nodes | 42 | 3 |
| golden_fish_usage_bytes_or_counts | document_bytes | 528 | 3 |
| golden_fish_usage_bytes_or_counts | layout_boxes | 30 | 3 |
| golden_fish_usage_bytes_or_counts | peak_process_rss_bytes | 1.00352e+07 | 3 |
| golden_fish_usage_bytes_or_counts | resource_bytes | 179 | 3 |
| golden_fish_usage_bytes_or_counts | retained_scene_objects | 18 | 3 |
| firefox_navigation_ms | domContentLoadedEventEnd | 8 | 3 |
| firefox_navigation_ms | domInteractive | 8 | 3 |
| firefox_navigation_ms | loadEventEnd | 16 | 3 |
| firefox_navigation_ms | responseEnd | 1 | 3 |

## wpt-flex-gap-position/800x600

### initial

[Golden Fish PNG](<wpt-flex-gap-position/800x600/initial/actual.png>) · [Firefox PNG](<../GF-RENDERING-TARGETS-01/wpt-flex-gap-position/800x600/initial/firefox.png>) · [Side by side (Golden Fish left)](<wpt-flex-gap-position/800x600/initial/side-by-side.png>) · [Raw RGB difference](<wpt-flex-gap-position/800x600/initial/diff.png>) · [Golden Fish diagnostics](<wpt-flex-gap-position/800x600/initial/golden-fish.json.gz>) · [Firefox diagnostics](<wpt-flex-gap-position/800x600/initial/firefox.json>) · [Element differences](<wpt-flex-gap-position/800x600/initial/geometry-differences.json>) · [Harness fixture](<wpt-flex-gap-position/800x600/initial/fixture.json>)

454 differing pixels · mean RGB absolute delta 0.083 · max 255

Golden Fish checks `{'PASS': 1}` · Firefox checks `{'PASS': 1}`

### reftest-reference

[Golden Fish PNG](<wpt-flex-gap-position/800x600/reftest-reference/actual.png>) · [Firefox PNG](<../GF-RENDERING-TARGETS-01/wpt-flex-gap-position/800x600/initial/firefox.png>) · [Side by side (Golden Fish left)](<wpt-flex-gap-position/800x600/reftest-reference/side-by-side.png>) · [Raw RGB difference](<wpt-flex-gap-position/800x600/reftest-reference/diff.png>) · [Golden Fish diagnostics](<wpt-flex-gap-position/800x600/reftest-reference/golden-fish.json.gz>) · [Firefox diagnostics](<wpt-flex-gap-position/800x600/reftest-reference/firefox.json>) · [Element differences](<wpt-flex-gap-position/800x600/reftest-reference/geometry-differences.json>) · [Harness fixture](<wpt-flex-gap-position/800x600/reftest-reference/fixture.json>) · [golden-fish reftest diff.png](<wpt-flex-gap-position/800x600/reftest-golden-fish/diff.png>) · [golden-fish reftest side-by-side.png](<wpt-flex-gap-position/800x600/reftest-golden-fish/side-by-side.png>) · [firefox reftest diff.png](<wpt-flex-gap-position/800x600/reftest-firefox/diff.png>) · [firefox reftest side-by-side.png](<wpt-flex-gap-position/800x600/reftest-firefox/side-by-side.png>)

454 differing pixels · mean RGB absolute delta 0.083 · max 255

Golden Fish checks `{}` · Firefox checks `{}`
- golden-fish match **PASS**
- firefox match **PASS**

- Rabbit render diagnostic: box-shadow
- Rabbit render diagnostic: text-shadow

Median timings and sample counts

| Engine | Measurement | Median | Samples |
| --- | --- | ---: | ---: |
| golden_fish_us | actual_png_encode_and_write | 380 | 3 |
| golden_fish_us | cpu_paint | 102 | 3 |
| golden_fish_us | document_load | 870 | 3 |
| golden_fish_us | engine_fixture_total | 4693 | 3 |
| golden_fish_us | fixture_eval_dom_and_controls_flush | 0 | 3 |
| golden_fish_us | html_parse_and_dom_build | 80 | 3 |
| golden_fish_us | image_decode | 0 | 3 |
| golden_fish_us | initial_layout | 100 | 3 |
| golden_fish_us | initial_retained_scene_build | 16 | 3 |
| golden_fish_us | initial_style_resolution | 839 | 3 |
| golden_fish_us | loopback_http | 843 | 3 |
| golden_fish_us | pixel_conversion | 1273 | 3 |
| golden_fish_us | resource_read | 0 | 3 |
| golden_fish_us | stylesheet_parsing | 33 | 3 |
| golden_fish_us | sunjs_evaluate | 0 | 3 |
| golden_fish_us | viewport_update | 0 | 3 |
| golden_fish_us | worker_wall | 6802 | 3 |
| golden_fish_usage_bytes_or_counts | connected_dom_nodes | 40 | 3 |
| golden_fish_usage_bytes_or_counts | document_bytes | 941 | 3 |
| golden_fish_usage_bytes_or_counts | layout_boxes | 12 | 3 |
| golden_fish_usage_bytes_or_counts | peak_process_rss_bytes | 1.00434e+07 | 3 |
| golden_fish_usage_bytes_or_counts | resource_bytes | 0 | 3 |
| golden_fish_usage_bytes_or_counts | retained_scene_objects | 12 | 3 |
| firefox_navigation_ms | domContentLoadedEventEnd | 7 | 3 |
| firefox_navigation_ms | domInteractive | 7 | 3 |
| firefox_navigation_ms | loadEventEnd | 8 | 3 |
| firefox_navigation_ms | responseEnd | 1 | 3 |

## wpt-flex-gap-horizontal/800x600

### initial

[Golden Fish PNG](<wpt-flex-gap-horizontal/800x600/initial/actual.png>) · [Firefox PNG](<../GF-RENDERING-TARGETS-01/wpt-flex-gap-horizontal/800x600/initial/firefox.png>) · [Side by side (Golden Fish left)](<wpt-flex-gap-horizontal/800x600/initial/side-by-side.png>) · [Raw RGB difference](<wpt-flex-gap-horizontal/800x600/initial/diff.png>) · [Golden Fish diagnostics](<wpt-flex-gap-horizontal/800x600/initial/golden-fish.json.gz>) · [Firefox diagnostics](<wpt-flex-gap-horizontal/800x600/initial/firefox.json>) · [Element differences](<wpt-flex-gap-horizontal/800x600/initial/geometry-differences.json>) · [Harness fixture](<wpt-flex-gap-horizontal/800x600/initial/fixture.json>)

12,965 differing pixels · mean RGB absolute delta 3.615 · max 255

Golden Fish checks `{'PASS': 2}` · Firefox checks `{'PASS': 2}`

### reftest-reference

[Golden Fish PNG](<wpt-flex-gap-horizontal/800x600/reftest-reference/actual.png>) · [Firefox PNG](<../GF-RENDERING-TARGETS-01/wpt-flex-gap-horizontal/800x600/initial/firefox.png>) · [Side by side (Golden Fish left)](<wpt-flex-gap-horizontal/800x600/reftest-reference/side-by-side.png>) · [Raw RGB difference](<wpt-flex-gap-horizontal/800x600/reftest-reference/diff.png>) · [Golden Fish diagnostics](<wpt-flex-gap-horizontal/800x600/reftest-reference/golden-fish.json.gz>) · [Firefox diagnostics](<wpt-flex-gap-horizontal/800x600/reftest-reference/firefox.json>) · [Element differences](<wpt-flex-gap-horizontal/800x600/reftest-reference/geometry-differences.json>) · [Harness fixture](<wpt-flex-gap-horizontal/800x600/reftest-reference/fixture.json>) · [golden-fish reftest diff.png](<wpt-flex-gap-horizontal/800x600/reftest-golden-fish/diff.png>) · [golden-fish reftest side-by-side.png](<wpt-flex-gap-horizontal/800x600/reftest-golden-fish/side-by-side.png>) · [firefox reftest diff.png](<wpt-flex-gap-horizontal/800x600/reftest-firefox/diff.png>) · [firefox reftest side-by-side.png](<wpt-flex-gap-horizontal/800x600/reftest-firefox/side-by-side.png>)

12,965 differing pixels · mean RGB absolute delta 3.615 · max 255

Golden Fish checks `{}` · Firefox checks `{}`
- golden-fish match **PASS**
- firefox match **PASS**

- Rabbit render diagnostic: box-shadow
- Rabbit render diagnostic: text-shadow

Median timings and sample counts

| Engine | Measurement | Median | Samples |
| --- | --- | ---: | ---: |
| golden_fish_us | actual_png_encode_and_write | 511 | 3 |
| golden_fish_us | cpu_paint | 194 | 3 |
| golden_fish_us | document_load | 923 | 3 |
| golden_fish_us | engine_fixture_total | 5182 | 3 |
| golden_fish_us | fixture_eval_dom_and_controls_flush | 0 | 3 |
| golden_fish_us | html_parse_and_dom_build | 66 | 3 |
| golden_fish_us | image_decode | 0 | 3 |
| golden_fish_us | initial_layout | 159 | 3 |
| golden_fish_us | initial_retained_scene_build | 31 | 3 |
| golden_fish_us | initial_style_resolution | 674 | 3 |
| golden_fish_us | loopback_http | 897 | 3 |
| golden_fish_us | pixel_conversion | 1425 | 3 |
| golden_fish_us | resource_read | 0 | 3 |
| golden_fish_us | stylesheet_parsing | 35 | 3 |
| golden_fish_us | sunjs_evaluate | 0 | 3 |
| golden_fish_us | viewport_update | 0 | 3 |
| golden_fish_us | worker_wall | 7096 | 3 |
| golden_fish_usage_bytes_or_counts | connected_dom_nodes | 42 | 3 |
| golden_fish_usage_bytes_or_counts | document_bytes | 882 | 3 |
| golden_fish_usage_bytes_or_counts | layout_boxes | 16 | 3 |
| golden_fish_usage_bytes_or_counts | peak_process_rss_bytes | 1.01704e+07 | 3 |
| golden_fish_usage_bytes_or_counts | resource_bytes | 0 | 3 |
| golden_fish_usage_bytes_or_counts | retained_scene_objects | 26 | 3 |
| firefox_navigation_ms | domContentLoadedEventEnd | 7 | 3 |
| firefox_navigation_ms | domInteractive | 7 | 3 |
| firefox_navigation_ms | loadEventEnd | 8 | 3 |
| firefox_navigation_ms | responseEnd | 1 | 3 |

## wpt-mismatch-control/800x600

### initial

[Golden Fish PNG](<wpt-mismatch-control/800x600/initial/actual.png>) · [Firefox PNG](<../GF-RENDERING-TARGETS-01/wpt-mismatch-control/800x600/initial/firefox.png>) · [Side by side (Golden Fish left)](<wpt-mismatch-control/800x600/initial/side-by-side.png>) · [Raw RGB difference](<wpt-mismatch-control/800x600/initial/diff.png>) · [Golden Fish diagnostics](<wpt-mismatch-control/800x600/initial/golden-fish.json.gz>) · [Firefox diagnostics](<wpt-mismatch-control/800x600/initial/firefox.json>) · [Element differences](<wpt-mismatch-control/800x600/initial/geometry-differences.json>) · [Harness fixture](<wpt-mismatch-control/800x600/initial/fixture.json>)

0 differing pixels · mean RGB absolute delta 0.000 · max 0

Golden Fish checks `{}` · Firefox checks `{}`

### reftest-reference

[Golden Fish PNG](<wpt-mismatch-control/800x600/reftest-reference/actual.png>) · [Firefox PNG](<../GF-RENDERING-TARGETS-01/wpt-mismatch-control/800x600/reftest-reference/firefox.png>) · [Side by side (Golden Fish left)](<wpt-mismatch-control/800x600/reftest-reference/side-by-side.png>) · [Raw RGB difference](<wpt-mismatch-control/800x600/reftest-reference/diff.png>) · [Golden Fish diagnostics](<wpt-mismatch-control/800x600/reftest-reference/golden-fish.json.gz>) · [Firefox diagnostics](<wpt-mismatch-control/800x600/reftest-reference/firefox.json>) · [Element differences](<wpt-mismatch-control/800x600/reftest-reference/geometry-differences.json>) · [Harness fixture](<wpt-mismatch-control/800x600/reftest-reference/fixture.json>) · [golden-fish reftest diff.png](<wpt-mismatch-control/800x600/reftest-golden-fish/diff.png>) · [golden-fish reftest side-by-side.png](<wpt-mismatch-control/800x600/reftest-golden-fish/side-by-side.png>) · [firefox reftest diff.png](<wpt-mismatch-control/800x600/reftest-firefox/diff.png>) · [firefox reftest side-by-side.png](<wpt-mismatch-control/800x600/reftest-firefox/side-by-side.png>)

0 differing pixels · mean RGB absolute delta 0.000 · max 0

Golden Fish checks `{}` · Firefox checks `{}`
- golden-fish mismatch **PASS**
- firefox mismatch **PASS**

- Rabbit render diagnostic: box-shadow
- Rabbit render diagnostic: text-shadow

Median timings and sample counts

| Engine | Measurement | Median | Samples |
| --- | --- | ---: | ---: |
| golden_fish_us | actual_png_encode_and_write | 415 | 3 |
| golden_fish_us | cpu_paint | 96 | 3 |
| golden_fish_us | document_load | 928 | 3 |
| golden_fish_us | engine_fixture_total | 4270 | 3 |
| golden_fish_us | fixture_eval_dom_and_controls_flush | 0 | 3 |
| golden_fish_us | html_parse_and_dom_build | 35 | 3 |
| golden_fish_us | image_decode | 0 | 3 |
| golden_fish_us | initial_layout | 30 | 3 |
| golden_fish_us | initial_retained_scene_build | 6 | 3 |
| golden_fish_us | initial_style_resolution | 390 | 3 |
| golden_fish_us | loopback_http | 908 | 3 |
| golden_fish_us | pixel_conversion | 1413 | 3 |
| golden_fish_us | resource_read | 0 | 3 |
| golden_fish_us | stylesheet_parsing | 23 | 3 |
| golden_fish_us | sunjs_evaluate | 0 | 3 |
| golden_fish_us | viewport_update | 0 | 3 |
| golden_fish_us | worker_wall | 5850 | 3 |
| golden_fish_usage_bytes_or_counts | connected_dom_nodes | 11 | 3 |
| golden_fish_usage_bytes_or_counts | document_bytes | 126 | 3 |
| golden_fish_usage_bytes_or_counts | layout_boxes | 3 | 3 |
| golden_fish_usage_bytes_or_counts | peak_process_rss_bytes | 9.78534e+06 | 3 |
| golden_fish_usage_bytes_or_counts | resource_bytes | 0 | 3 |
| golden_fish_usage_bytes_or_counts | retained_scene_objects | 5 | 3 |
| firefox_navigation_ms | domContentLoadedEventEnd | 7 | 3 |
| firefox_navigation_ms | domInteractive | 7 | 3 |
| firefox_navigation_ms | loadEventEnd | 8 | 3 |
| firefox_navigation_ms | responseEnd | 1 | 3 |

## reftest-mismatch-control/800x600

### initial

[Golden Fish PNG](<reftest-mismatch-control/800x600/initial/actual.png>) · [Firefox PNG](<../GF-RENDERING-TARGETS-01/reftest-mismatch-control/800x600/initial/firefox.png>) · [Side by side (Golden Fish left)](<reftest-mismatch-control/800x600/initial/side-by-side.png>) · [Raw RGB difference](<reftest-mismatch-control/800x600/initial/diff.png>) · [Golden Fish diagnostics](<reftest-mismatch-control/800x600/initial/golden-fish.json.gz>) · [Firefox diagnostics](<reftest-mismatch-control/800x600/initial/firefox.json>) · [Element differences](<reftest-mismatch-control/800x600/initial/geometry-differences.json>) · [Harness fixture](<reftest-mismatch-control/800x600/initial/fixture.json>)

0 differing pixels · mean RGB absolute delta 0.000 · max 0

Golden Fish checks `{}` · Firefox checks `{}`

### reftest-reference

[Golden Fish PNG](<reftest-mismatch-control/800x600/reftest-reference/actual.png>) · [Firefox PNG](<../GF-RENDERING-TARGETS-01/reftest-mismatch-control/800x600/reftest-reference/firefox.png>) · [Side by side (Golden Fish left)](<reftest-mismatch-control/800x600/reftest-reference/side-by-side.png>) · [Raw RGB difference](<reftest-mismatch-control/800x600/reftest-reference/diff.png>) · [Golden Fish diagnostics](<reftest-mismatch-control/800x600/reftest-reference/golden-fish.json.gz>) · [Firefox diagnostics](<reftest-mismatch-control/800x600/reftest-reference/firefox.json>) · [Element differences](<reftest-mismatch-control/800x600/reftest-reference/geometry-differences.json>) · [Harness fixture](<reftest-mismatch-control/800x600/reftest-reference/fixture.json>) · [golden-fish reftest diff.png](<reftest-mismatch-control/800x600/reftest-golden-fish/diff.png>) · [golden-fish reftest side-by-side.png](<reftest-mismatch-control/800x600/reftest-golden-fish/side-by-side.png>) · [firefox reftest diff.png](<reftest-mismatch-control/800x600/reftest-firefox/diff.png>) · [firefox reftest side-by-side.png](<reftest-mismatch-control/800x600/reftest-firefox/side-by-side.png>)

0 differing pixels · mean RGB absolute delta 0.000 · max 0

Golden Fish checks `{}` · Firefox checks `{}`
- golden-fish mismatch **PASS**
- firefox mismatch **PASS**

- Rabbit render diagnostic: box-shadow
- Rabbit render diagnostic: text-shadow

Median timings and sample counts

| Engine | Measurement | Median | Samples |
| --- | --- | ---: | ---: |
| golden_fish_us | actual_png_encode_and_write | 392 | 3 |
| golden_fish_us | cpu_paint | 84 | 3 |
| golden_fish_us | document_load | 919 | 3 |
| golden_fish_us | engine_fixture_total | 4106 | 3 |
| golden_fish_us | fixture_eval_dom_and_controls_flush | 0 | 3 |
| golden_fish_us | html_parse_and_dom_build | 40 | 3 |
| golden_fish_us | image_decode | 0 | 3 |
| golden_fish_us | initial_layout | 38 | 3 |
| golden_fish_us | initial_retained_scene_build | 7 | 3 |
| golden_fish_us | initial_style_resolution | 398 | 3 |
| golden_fish_us | loopback_http | 892 | 3 |
| golden_fish_us | pixel_conversion | 1264 | 3 |
| golden_fish_us | resource_read | 0 | 3 |
| golden_fish_us | stylesheet_parsing | 5 | 3 |
| golden_fish_us | sunjs_evaluate | 0 | 3 |
| golden_fish_us | viewport_update | 0 | 3 |
| golden_fish_us | worker_wall | 5731 | 3 |
| golden_fish_usage_bytes_or_counts | connected_dom_nodes | 12 | 3 |
| golden_fish_usage_bytes_or_counts | document_bytes | 185 | 3 |
| golden_fish_usage_bytes_or_counts | layout_boxes | 5 | 3 |
| golden_fish_usage_bytes_or_counts | peak_process_rss_bytes | 9.71162e+06 | 3 |
| golden_fish_usage_bytes_or_counts | resource_bytes | 0 | 3 |
| golden_fish_usage_bytes_or_counts | retained_scene_objects | 6 | 3 |
| firefox_navigation_ms | domContentLoadedEventEnd | 7 | 3 |
| firefox_navigation_ms | domInteractive | 7 | 3 |
| firefox_navigation_ms | loadEventEnd | 8 | 3 |
| firefox_navigation_ms | responseEnd | 1 | 3 |

## manjaro-homepage/1440x900

### initial

[Golden Fish PNG](<manjaro-homepage/1440x900/initial/actual.png>) · [Firefox PNG](<manjaro-homepage/1440x900/initial/firefox.png>) · [Side by side (Golden Fish left)](<manjaro-homepage/1440x900/initial/side-by-side.png>) · [Raw RGB difference](<manjaro-homepage/1440x900/initial/diff.png>) · [Golden Fish diagnostics](<manjaro-homepage/1440x900/initial/golden-fish.json.gz>) · [Firefox diagnostics](<manjaro-homepage/1440x900/initial/firefox.json>) · [Element differences](<manjaro-homepage/1440x900/initial/geometry-differences.json>) · [Harness fixture](<manjaro-homepage/1440x900/initial/fixture.json>)

950,703 differing pixels · mean RGB absolute delta 66.927 · max 246

Golden Fish checks `{'PASS': 9, 'FAIL': 3}` · Firefox checks `{'PASS': 12}`
- Golden Fish **FAIL** `{"expected": "loaded", "type": "resource", "url": "desktops.webp"}` observed `['invalid']`
- Golden Fish **FAIL** `{"expected": "loaded", "type": "resource", "url": "branch.webp"}` observed `['invalid']`
- Golden Fish **FAIL** `{"relation": "right_of", "relative_to": "#hero-copy", "selector": "#desktop-image", "type": "position"}` observed `False`
- image resource "desktops.webp": Invalid: unsupported image format
- image resource "branch.webp": Invalid: unsupported image format

- Grid track layout
- Rabbit render diagnostic: box-shadow
- Rabbit render diagnostic: text-shadow
- one or more layout boxes use Rabbit's fallback display mode
- upstream Nuxt navigation and search
- whole-page upstream parity

Median timings and sample counts

| Engine | Measurement | Median | Samples |
| --- | --- | ---: | ---: |
| golden_fish_us | actual_png_encode_and_write | 1315 | 3 |
| golden_fish_us | cpu_paint | 860 | 3 |
| golden_fish_us | document_load | 1017 | 3 |
| golden_fish_us | engine_fixture_total | 12724 | 3 |
| golden_fish_us | fixture_eval_dom_and_controls_flush | 0 | 3 |
| golden_fish_us | html_parse_and_dom_build | 112 | 3 |
| golden_fish_us | image_decode | 1 | 3 |
| golden_fish_us | initial_layout | 1003 | 3 |
| golden_fish_us | initial_retained_scene_build | 198 | 3 |
| golden_fish_us | initial_style_resolution | 1371 | 3 |
| golden_fish_us | loopback_http | 2948 | 3 |
| golden_fish_us | pixel_conversion | 3318 | 3 |
| golden_fish_us | resource_read | 0 | 3 |
| golden_fish_us | stylesheet_parsing | 147 | 3 |
| golden_fish_us | sunjs_evaluate | 0 | 3 |
| golden_fish_us | viewport_update | 0 | 3 |
| golden_fish_us | worker_wall | 14659 | 3 |
| golden_fish_usage_bytes_or_counts | connected_dom_nodes | 93 | 3 |
| golden_fish_usage_bytes_or_counts | document_bytes | 1640 | 3 |
| golden_fish_usage_bytes_or_counts | layout_boxes | 76 | 3 |
| golden_fish_usage_bytes_or_counts | peak_process_rss_bytes | 1.7367e+07 | 3 |
| golden_fish_usage_bytes_or_counts | resource_bytes | 132866 | 3 |
| golden_fish_usage_bytes_or_counts | retained_scene_objects | 123 | 3 |
| firefox_navigation_ms | domContentLoadedEventEnd | 8 | 3 |
| firefox_navigation_ms | domInteractive | 8 | 3 |
| firefox_navigation_ms | loadEventEnd | 17 | 3 |
| firefox_navigation_ms | responseEnd | 1 | 3 |

## manjaro-homepage/500x844

### initial

[Golden Fish PNG](<manjaro-homepage/500x844/initial/actual.png>) · [Firefox PNG](<manjaro-homepage/500x844/initial/firefox.png>) · [Side by side (Golden Fish left)](<manjaro-homepage/500x844/initial/side-by-side.png>) · [Raw RGB difference](<manjaro-homepage/500x844/initial/diff.png>) · [Golden Fish diagnostics](<manjaro-homepage/500x844/initial/golden-fish.json.gz>) · [Firefox diagnostics](<manjaro-homepage/500x844/initial/firefox.json>) · [Element differences](<manjaro-homepage/500x844/initial/geometry-differences.json>) · [Harness fixture](<manjaro-homepage/500x844/initial/fixture.json>)

264,924 differing pixels · mean RGB absolute delta 49.662 · max 246

Golden Fish checks `{'PASS': 10, 'FAIL': 2}` · Firefox checks `{'PASS': 12}`
- Golden Fish **FAIL** `{"expected": "loaded", "type": "resource", "url": "desktops.webp"}` observed `['invalid']`
- Golden Fish **FAIL** `{"expected": "loaded", "type": "resource", "url": "branch.webp"}` observed `['invalid']`
- image resource "desktops.webp": Invalid: unsupported image format
- image resource "branch.webp": Invalid: unsupported image format

- Grid track layout
- Rabbit render diagnostic: box-shadow
- Rabbit render diagnostic: text-shadow
- one or more layout boxes use Rabbit's fallback display mode
- upstream Nuxt navigation and search
- whole-page upstream parity

Median timings and sample counts

| Engine | Measurement | Median | Samples |
| --- | --- | ---: | ---: |
| golden_fish_us | actual_png_encode_and_write | 546 | 3 |
| golden_fish_us | cpu_paint | 389 | 3 |
| golden_fish_us | document_load | 785 | 3 |
| golden_fish_us | engine_fixture_total | 8109 | 3 |
| golden_fish_us | fixture_eval_dom_and_controls_flush | 0 | 3 |
| golden_fish_us | html_parse_and_dom_build | 77 | 3 |
| golden_fish_us | image_decode | 1 | 3 |
| golden_fish_us | initial_layout | 800 | 3 |
| golden_fish_us | initial_retained_scene_build | 156 | 3 |
| golden_fish_us | initial_style_resolution | 1646 | 3 |
| golden_fish_us | loopback_http | 2261 | 3 |
| golden_fish_us | pixel_conversion | 1087 | 3 |
| golden_fish_us | resource_read | 0 | 3 |
| golden_fish_us | stylesheet_parsing | 139 | 3 |
| golden_fish_us | sunjs_evaluate | 0 | 3 |
| golden_fish_us | viewport_update | 0 | 3 |
| golden_fish_us | worker_wall | 10163 | 3 |
| golden_fish_usage_bytes_or_counts | connected_dom_nodes | 93 | 3 |
| golden_fish_usage_bytes_or_counts | document_bytes | 1640 | 3 |
| golden_fish_usage_bytes_or_counts | layout_boxes | 76 | 3 |
| golden_fish_usage_bytes_or_counts | peak_process_rss_bytes | 1.03506e+07 | 3 |
| golden_fish_usage_bytes_or_counts | resource_bytes | 132866 | 3 |
| golden_fish_usage_bytes_or_counts | retained_scene_objects | 123 | 3 |
| firefox_navigation_ms | domContentLoadedEventEnd | 6 | 3 |
| firefox_navigation_ms | domInteractive | 5 | 3 |
| firefox_navigation_ms | loadEventEnd | 17 | 3 |
| firefox_navigation_ms | responseEnd | 1 | 3 |

## History

Baseline `2026-12-27-manjaro-firefox162-initial`

Reference changed **False**. Environment changed **False**.

| Case | Coverage | Initial visual delta (percentage points) | Structure | Interaction | Reftest |
| --- | --- | ---: | --- | --- | --- |
| wikipedia-rust/1280x720 | COMPARED | +0.000 | FAIL → FAIL | PASS → PASS | NOT_RUN → NOT_RUN |
| wikipedia-rust/500x844 | COMPARED | +0.000 | FAIL → FAIL | PASS → PASS | NOT_RUN → NOT_RUN |
| zen-paper/1440x900 | COMPARED | -14.811 | PASS → PASS | NOT_RUN → NOT_RUN | NOT_RUN → NOT_RUN |
| zen-paper/500x844 | COMPARED | +0.000 | PASS → PASS | NOT_RUN → NOT_RUN | NOT_RUN → NOT_RUN |
| zen-night/1440x900 | COMPARED | -22.105 | FAIL → PASS | NOT_RUN → NOT_RUN | NOT_RUN → NOT_RUN |
| zen-night/500x844 | COMPARED | +0.000 | PASS → PASS | NOT_RUN → NOT_RUN | NOT_RUN → NOT_RUN |
| todomvc-vanillajs/800x600 | COMPARED | +0.000 | PASS → PASS | FAIL → FAIL | NOT_RUN → NOT_RUN |
| todo-event-control/800x600 | COMPARED | +0.000 | PASS → PASS | PASS → PASS | NOT_RUN → NOT_RUN |
| wpt-flex-gap-position/800x600 | COMPARED | -0.492 | FAIL → PASS | NOT_RUN → NOT_RUN | PASS → PASS |
| wpt-flex-gap-horizontal/800x600 | COMPARED | -14.528 | FAIL → PASS | NOT_RUN → NOT_RUN | PASS → PASS |
| wpt-mismatch-control/800x600 | COMPARED | -100.000 | NOT_RUN → NOT_RUN | NOT_RUN → NOT_RUN | FAIL → PASS |
| reftest-mismatch-control/800x600 | COMPARED | -0.640 | NOT_RUN → NOT_RUN | NOT_RUN → NOT_RUN | PASS → PASS |
| manjaro-homepage/1440x900 | ADDED_COVERAGE | — | — → FAIL | — → NOT_RUN | — → NOT_RUN |
| manjaro-homepage/500x844 | ADDED_COVERAGE | — | — → FAIL | — → NOT_RUN | — → NOT_RUN |
