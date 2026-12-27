# Golden Fish rendering targets

Run `2026-12-27-manjaro-firefox162-initial`

Reference `Mozilla Firefox 162.0.2` · fixture revision `2026-12-27.1`

| Target / viewport | Rendering evidence | Golden Fish structure | Golden Fish interaction | Reftest | Initial differing pixels |
| --- | --- | --- | --- | --- | ---: |
| wikipedia-rust/1280x720 | PASS | FAIL | PASS | NOT_RUN | 21.818% |
| wikipedia-rust/500x844 | PASS | FAIL | PASS | NOT_RUN | 18.622% |
| zen-paper/1440x900 | PASS | PASS | NOT_RUN | NOT_RUN | 19.719% |
| zen-paper/500x844 | PASS | PASS | NOT_RUN | NOT_RUN | 21.508% |
| zen-night/1440x900 | PASS | FAIL | NOT_RUN | NOT_RUN | 27.004% |
| zen-night/500x844 | PASS | PASS | NOT_RUN | NOT_RUN | 21.478% |
| todomvc-vanillajs/800x600 | PASS | PASS | FAIL | NOT_RUN | 29.041% |
| todo-event-control/800x600 | PASS | PASS | PASS | NOT_RUN | 2.872% |
| wpt-flex-gap-position/800x600 | PASS | FAIL | NOT_RUN | PASS | 0.587% |
| wpt-flex-gap-horizontal/800x600 | PASS | FAIL | NOT_RUN | PASS | 17.229% |
| wpt-mismatch-control/800x600 | PASS | NOT_RUN | NOT_RUN | FAIL | 100.000% |
| reftest-mismatch-control/800x600 | PASS | NOT_RUN | NOT_RUN | PASS | 0.640% |

## wikipedia-rust/1280x720

### initial

[Golden Fish PNG](<wikipedia-rust/1280x720/initial/actual.png>) · [Firefox PNG](<wikipedia-rust/1280x720/initial/firefox.png>) · [Side by side (Golden Fish left)](<wikipedia-rust/1280x720/initial/side-by-side.png>) · [Raw RGB difference](<wikipedia-rust/1280x720/initial/diff.png>) · [Golden Fish diagnostics](<wikipedia-rust/1280x720/initial/golden-fish.json.gz>) · [Firefox diagnostics](<wikipedia-rust/1280x720/initial/firefox.json>) · [Element differences](<wikipedia-rust/1280x720/initial/geometry-differences.json>) · [Harness fixture](<wikipedia-rust/1280x720/initial/fixture.json>)

201,075 differing pixels · mean RGB absolute delta 17.066 · max 255

Golden Fish checks `{'PASS': 13, 'FAIL': 1}` · Firefox checks `{'PASS': 14}`
- Golden Fish **FAIL** `{"expected": "loaded", "type": "resource", "url": "rust-logo.svg"}` observed `['invalid']`
- image resource "rust-logo.svg": Invalid: SVG InvalidSvg

### scroll

[Golden Fish PNG](<wikipedia-rust/1280x720/scroll/actual.png>) · [Firefox PNG](<wikipedia-rust/1280x720/scroll/firefox.png>) · [Side by side (Golden Fish left)](<wikipedia-rust/1280x720/scroll/side-by-side.png>) · [Raw RGB difference](<wikipedia-rust/1280x720/scroll/diff.png>) · [Golden Fish diagnostics](<wikipedia-rust/1280x720/scroll/golden-fish.json.gz>) · [Firefox diagnostics](<wikipedia-rust/1280x720/scroll/firefox.json>) · [Element differences](<wikipedia-rust/1280x720/scroll/geometry-differences.json>) · [Harness fixture](<wikipedia-rust/1280x720/scroll/fixture.json>)

152,327 differing pixels · mean RGB absolute delta 17.378 · max 223

Golden Fish checks `{'PASS': 2}` · Firefox checks `{'PASS': 1}`
- image resource "rust-logo.svg": Invalid: SVG InvalidSvg

- Ordinary anchor navigation is outside the harness. The scroll checkpoint uses the production paint offset and a Firefox document scroll.
- Rabbit render diagnostic: box-shadow
- Rabbit render diagnostic: text-shadow
- one or more layout boxes use Rabbit's fallback display mode
- The logo request succeeds. Golden Fish reports SVG InvalidSvg during image decode and paints a placeholder. Firefox decodes the same bytes. Width, heading and table structure checks pass. Both scroll views reach the requested offset.

Median timings and sample counts

| Engine | Measurement | Median | Samples |
| --- | --- | ---: | ---: |
| golden_fish_us | actual_png_encode_and_write | 4086 | 3 |
| golden_fish_us | cpu_paint | 15866 | 3 |
| golden_fish_us | document_load | 2589 | 3 |
| golden_fish_us | engine_fixture_total | 170090 | 3 |
| golden_fish_us | fixture_eval_dom_and_controls_flush | 0 | 3 |
| golden_fish_us | html_parse_and_dom_build | 3238 | 3 |
| golden_fish_us | image_decode | 117 | 3 |
| golden_fish_us | initial_layout | 56970 | 3 |
| golden_fish_us | initial_retained_scene_build | 15937 | 3 |
| golden_fish_us | initial_style_resolution | 52790 | 3 |
| golden_fish_us | loopback_http | 7074 | 3 |
| golden_fish_us | pixel_conversion | 6511 | 3 |
| golden_fish_us | resource_read | 0 | 3 |
| golden_fish_us | stylesheet_parsing | 319 | 3 |
| golden_fish_us | sunjs_evaluate | 0 | 3 |
| golden_fish_us | viewport_update | 0 | 3 |
| golden_fish_us | worker_wall | 175622 | 3 |
| golden_fish_usage_bytes_or_counts | connected_dom_nodes | 1854 | 3 |
| golden_fish_usage_bytes_or_counts | document_bytes | 53992 | 3 |
| golden_fish_usage_bytes_or_counts | layout_boxes | 1849 | 3 |
| golden_fish_usage_bytes_or_counts | peak_process_rss_bytes | 1.76374e+07 | 3 |
| golden_fish_usage_bytes_or_counts | resource_bytes | 3980 | 3 |
| golden_fish_usage_bytes_or_counts | retained_scene_objects | 3176 | 3 |
| firefox_navigation_ms | domContentLoadedEventEnd | 50 | 3 |
| firefox_navigation_ms | domInteractive | 46 | 3 |
| firefox_navigation_ms | loadEventEnd | 137 | 3 |
| firefox_navigation_ms | responseEnd | 6 | 3 |

## wikipedia-rust/500x844

### initial

[Golden Fish PNG](<wikipedia-rust/500x844/initial/actual.png>) · [Firefox PNG](<wikipedia-rust/500x844/initial/firefox.png>) · [Side by side (Golden Fish left)](<wikipedia-rust/500x844/initial/side-by-side.png>) · [Raw RGB difference](<wikipedia-rust/500x844/initial/diff.png>) · [Golden Fish diagnostics](<wikipedia-rust/500x844/initial/golden-fish.json.gz>) · [Firefox diagnostics](<wikipedia-rust/500x844/initial/firefox.json>) · [Element differences](<wikipedia-rust/500x844/initial/geometry-differences.json>) · [Harness fixture](<wikipedia-rust/500x844/initial/fixture.json>)

78,585 differing pixels · mean RGB absolute delta 15.248 · max 250

Golden Fish checks `{'PASS': 13, 'FAIL': 1}` · Firefox checks `{'PASS': 14}`
- Golden Fish **FAIL** `{"expected": "loaded", "type": "resource", "url": "rust-logo.svg"}` observed `['invalid']`
- image resource "rust-logo.svg": Invalid: SVG InvalidSvg

### scroll

[Golden Fish PNG](<wikipedia-rust/500x844/scroll/actual.png>) · [Firefox PNG](<wikipedia-rust/500x844/scroll/firefox.png>) · [Side by side (Golden Fish left)](<wikipedia-rust/500x844/scroll/side-by-side.png>) · [Raw RGB difference](<wikipedia-rust/500x844/scroll/diff.png>) · [Golden Fish diagnostics](<wikipedia-rust/500x844/scroll/golden-fish.json.gz>) · [Firefox diagnostics](<wikipedia-rust/500x844/scroll/firefox.json>) · [Element differences](<wikipedia-rust/500x844/scroll/geometry-differences.json>) · [Harness fixture](<wikipedia-rust/500x844/scroll/fixture.json>)

40,373 differing pixels · mean RGB absolute delta 8.649 · max 216

Golden Fish checks `{'PASS': 2}` · Firefox checks `{'PASS': 1}`
- image resource "rust-logo.svg": Invalid: SVG InvalidSvg

- Ordinary anchor navigation is outside the harness. The scroll checkpoint uses the production paint offset and a Firefox document scroll.
- Rabbit render diagnostic: box-shadow
- Rabbit render diagnostic: text-shadow
- one or more layout boxes use Rabbit's fallback display mode
- The logo request succeeds. Golden Fish reports SVG InvalidSvg during image decode and paints a placeholder. Firefox decodes the same bytes. Width, heading and table structure checks pass. Both scroll views reach the requested offset.

Median timings and sample counts

| Engine | Measurement | Median | Samples |
| --- | --- | ---: | ---: |
| golden_fish_us | actual_png_encode_and_write | 955 | 3 |
| golden_fish_us | cpu_paint | 5047 | 3 |
| golden_fish_us | document_load | 1286 | 3 |
| golden_fish_us | engine_fixture_total | 77879 | 3 |
| golden_fish_us | fixture_eval_dom_and_controls_flush | 0 | 3 |
| golden_fish_us | html_parse_and_dom_build | 1782 | 3 |
| golden_fish_us | image_decode | 63 | 3 |
| golden_fish_us | initial_layout | 26795 | 3 |
| golden_fish_us | initial_retained_scene_build | 8116 | 3 |
| golden_fish_us | initial_style_resolution | 26803 | 3 |
| golden_fish_us | loopback_http | 3365 | 3 |
| golden_fish_us | pixel_conversion | 1550 | 3 |
| golden_fish_us | resource_read | 0 | 3 |
| golden_fish_us | stylesheet_parsing | 195 | 3 |
| golden_fish_us | sunjs_evaluate | 0 | 3 |
| golden_fish_us | viewport_update | 0 | 3 |
| golden_fish_us | worker_wall | 81117 | 3 |
| golden_fish_usage_bytes_or_counts | connected_dom_nodes | 1854 | 3 |
| golden_fish_usage_bytes_or_counts | document_bytes | 53992 | 3 |
| golden_fish_usage_bytes_or_counts | layout_boxes | 1849 | 3 |
| golden_fish_usage_bytes_or_counts | peak_process_rss_bytes | 1.36315e+07 | 3 |
| golden_fish_usage_bytes_or_counts | resource_bytes | 3980 | 3 |
| golden_fish_usage_bytes_or_counts | retained_scene_objects | 3177 | 3 |
| firefox_navigation_ms | domContentLoadedEventEnd | 13 | 3 |
| firefox_navigation_ms | domInteractive | 12 | 3 |
| firefox_navigation_ms | loadEventEnd | 35 | 3 |
| firefox_navigation_ms | responseEnd | 1 | 3 |

## zen-paper/1440x900

### initial

[Golden Fish PNG](<zen-paper/1440x900/initial/actual.png>) · [Firefox PNG](<zen-paper/1440x900/initial/firefox.png>) · [Side by side (Golden Fish left)](<zen-paper/1440x900/initial/side-by-side.png>) · [Raw RGB difference](<zen-paper/1440x900/initial/diff.png>) · [Golden Fish diagnostics](<zen-paper/1440x900/initial/golden-fish.json.gz>) · [Firefox diagnostics](<zen-paper/1440x900/initial/firefox.json>) · [Element differences](<zen-paper/1440x900/initial/geometry-differences.json>) · [Harness fixture](<zen-paper/1440x900/initial/fixture.json>)

255,558 differing pixels · mean RGB absolute delta 7.432 · max 215

Golden Fish checks `{'PASS': 6}` · Firefox checks `{'PASS': 6}`

- Rabbit render diagnostic: box-shadow
- Rabbit render diagnostic: text-shadow
- one or more layout boxes use Rabbit's fallback display mode
- The imported stylesheet loads and the ID selector wins the border-color check in both engines. Different heading metrics and wrapping remain visible.

Median timings and sample counts

| Engine | Measurement | Median | Samples |
| --- | --- | ---: | ---: |
| golden_fish_us | actual_png_encode_and_write | 3624 | 3 |
| golden_fish_us | cpu_paint | 18825 | 3 |
| golden_fish_us | document_load | 1500 | 3 |
| golden_fish_us | engine_fixture_total | 43290 | 3 |
| golden_fish_us | fixture_eval_dom_and_controls_flush | 0 | 3 |
| golden_fish_us | html_parse_and_dom_build | 152 | 3 |
| golden_fish_us | image_decode | 0 | 3 |
| golden_fish_us | initial_layout | 2121 | 3 |
| golden_fish_us | initial_retained_scene_build | 428 | 3 |
| golden_fish_us | initial_style_resolution | 2933 | 3 |
| golden_fish_us | loopback_http | 3498 | 3 |
| golden_fish_us | pixel_conversion | 9094 | 3 |
| golden_fish_us | resource_read | 0 | 3 |
| golden_fish_us | stylesheet_parsing | 270 | 3 |
| golden_fish_us | sunjs_evaluate | 0 | 3 |
| golden_fish_us | viewport_update | 0 | 3 |
| golden_fish_us | worker_wall | 46886 | 3 |
| golden_fish_usage_bytes_or_counts | connected_dom_nodes | 63 | 3 |
| golden_fish_usage_bytes_or_counts | document_bytes | 1026 | 3 |
| golden_fish_usage_bytes_or_counts | layout_boxes | 51 | 3 |
| golden_fish_usage_bytes_or_counts | peak_process_rss_bytes | 1.67199e+07 | 3 |
| golden_fish_usage_bytes_or_counts | resource_bytes | 771 | 3 |
| golden_fish_usage_bytes_or_counts | retained_scene_objects | 120 | 3 |
| firefox_navigation_ms | domContentLoadedEventEnd | 17 | 3 |
| firefox_navigation_ms | domInteractive | 15 | 3 |
| firefox_navigation_ms | loadEventEnd | 50 | 3 |
| firefox_navigation_ms | responseEnd | 2 | 3 |

## zen-paper/500x844

### initial

[Golden Fish PNG](<zen-paper/500x844/initial/actual.png>) · [Firefox PNG](<zen-paper/500x844/initial/firefox.png>) · [Side by side (Golden Fish left)](<zen-paper/500x844/initial/side-by-side.png>) · [Raw RGB difference](<zen-paper/500x844/initial/diff.png>) · [Golden Fish diagnostics](<zen-paper/500x844/initial/golden-fish.json.gz>) · [Firefox diagnostics](<zen-paper/500x844/initial/firefox.json>) · [Element differences](<zen-paper/500x844/initial/geometry-differences.json>) · [Harness fixture](<zen-paper/500x844/initial/fixture.json>)

90,764 differing pixels · mean RGB absolute delta 15.279 · max 215

Golden Fish checks `{'PASS': 6}` · Firefox checks `{'PASS': 6}`

- Rabbit render diagnostic: box-shadow
- Rabbit render diagnostic: text-shadow
- one or more layout boxes use Rabbit's fallback display mode
- The imported stylesheet loads and the ID selector wins the border-color check in both engines. Different heading metrics and wrapping remain visible.

Median timings and sample counts

| Engine | Measurement | Median | Samples |
| --- | --- | ---: | ---: |
| golden_fish_us | actual_png_encode_and_write | 706 | 3 |
| golden_fish_us | cpu_paint | 2983 | 3 |
| golden_fish_us | document_load | 789 | 3 |
| golden_fish_us | engine_fixture_total | 9902 | 3 |
| golden_fish_us | fixture_eval_dom_and_controls_flush | 0 | 3 |
| golden_fish_us | html_parse_and_dom_build | 59 | 3 |
| golden_fish_us | image_decode | 0 | 3 |
| golden_fish_us | initial_layout | 628 | 3 |
| golden_fish_us | initial_retained_scene_build | 164 | 3 |
| golden_fish_us | initial_style_resolution | 1045 | 3 |
| golden_fish_us | loopback_http | 1735 | 3 |
| golden_fish_us | pixel_conversion | 1170 | 3 |
| golden_fish_us | resource_read | 0 | 3 |
| golden_fish_us | stylesheet_parsing | 108 | 3 |
| golden_fish_us | sunjs_evaluate | 0 | 3 |
| golden_fish_us | viewport_update | 0 | 3 |
| golden_fish_us | worker_wall | 11452 | 3 |
| golden_fish_usage_bytes_or_counts | connected_dom_nodes | 63 | 3 |
| golden_fish_usage_bytes_or_counts | document_bytes | 1026 | 3 |
| golden_fish_usage_bytes_or_counts | layout_boxes | 54 | 3 |
| golden_fish_usage_bytes_or_counts | peak_process_rss_bytes | 9.76486e+06 | 3 |
| golden_fish_usage_bytes_or_counts | resource_bytes | 771 | 3 |
| golden_fish_usage_bytes_or_counts | retained_scene_objects | 120 | 3 |
| firefox_navigation_ms | domContentLoadedEventEnd | 7 | 3 |
| firefox_navigation_ms | domInteractive | 5 | 3 |
| firefox_navigation_ms | loadEventEnd | 16 | 3 |
| firefox_navigation_ms | responseEnd | 1 | 3 |

## zen-night/1440x900

### initial

[Golden Fish PNG](<zen-night/1440x900/initial/actual.png>) · [Firefox PNG](<zen-night/1440x900/initial/firefox.png>) · [Side by side (Golden Fish left)](<zen-night/1440x900/initial/side-by-side.png>) · [Raw RGB difference](<zen-night/1440x900/initial/diff.png>) · [Golden Fish diagnostics](<zen-night/1440x900/initial/golden-fish.json.gz>) · [Firefox diagnostics](<zen-night/1440x900/initial/firefox.json>) · [Element differences](<zen-night/1440x900/initial/geometry-differences.json>) · [Harness fixture](<zen-night/1440x900/initial/fixture.json>)

349,967 differing pixels · mean RGB absolute delta 8.298 · max 217

Golden Fish checks `{'PASS': 5, 'FAIL': 1}` · Firefox checks `{'PASS': 6}`
- Golden Fish **FAIL** `{"relation": "left_of", "relative_to": "#content", "selector": "#sidebar", "type": "position"}` observed `False`

- Rabbit render diagnostic: box-shadow
- Rabbit render diagnostic: text-shadow
- one or more layout boxes use Rabbit's fallback display mode
- The wide case records the parsed styles and the sidebar box to the right in Golden Fish. Firefox uses the reversed flex order. The narrow layout stacks correctly in both engines.

Median timings and sample counts

| Engine | Measurement | Median | Samples |
| --- | --- | ---: | ---: |
| golden_fish_us | actual_png_encode_and_write | 3606 | 3 |
| golden_fish_us | cpu_paint | 27944 | 3 |
| golden_fish_us | document_load | 1990 | 3 |
| golden_fish_us | engine_fixture_total | 69338 | 3 |
| golden_fish_us | fixture_eval_dom_and_controls_flush | 0 | 3 |
| golden_fish_us | html_parse_and_dom_build | 161 | 3 |
| golden_fish_us | image_decode | 0 | 3 |
| golden_fish_us | initial_layout | 3660 | 3 |
| golden_fish_us | initial_retained_scene_build | 694 | 3 |
| golden_fish_us | initial_style_resolution | 6109 | 3 |
| golden_fish_us | loopback_http | 7403 | 3 |
| golden_fish_us | pixel_conversion | 8904 | 3 |
| golden_fish_us | resource_read | 0 | 3 |
| golden_fish_us | stylesheet_parsing | 299 | 3 |
| golden_fish_us | sunjs_evaluate | 0 | 3 |
| golden_fish_us | viewport_update | 0 | 3 |
| golden_fish_us | worker_wall | 77000 | 3 |
| golden_fish_usage_bytes_or_counts | connected_dom_nodes | 63 | 3 |
| golden_fish_usage_bytes_or_counts | document_bytes | 1026 | 3 |
| golden_fish_usage_bytes_or_counts | layout_boxes | 51 | 3 |
| golden_fish_usage_bytes_or_counts | peak_process_rss_bytes | 1.69165e+07 | 3 |
| golden_fish_usage_bytes_or_counts | resource_bytes | 817 | 3 |
| golden_fish_usage_bytes_or_counts | retained_scene_objects | 120 | 3 |
| firefox_navigation_ms | domContentLoadedEventEnd | 43 | 3 |
| firefox_navigation_ms | domInteractive | 35 | 3 |
| firefox_navigation_ms | loadEventEnd | 82 | 3 |
| firefox_navigation_ms | responseEnd | 6 | 3 |

## zen-night/500x844

### initial

[Golden Fish PNG](<zen-night/500x844/initial/actual.png>) · [Firefox PNG](<zen-night/500x844/initial/firefox.png>) · [Side by side (Golden Fish left)](<zen-night/500x844/initial/side-by-side.png>) · [Raw RGB difference](<zen-night/500x844/initial/diff.png>) · [Golden Fish diagnostics](<zen-night/500x844/initial/golden-fish.json.gz>) · [Firefox diagnostics](<zen-night/500x844/initial/firefox.json>) · [Element differences](<zen-night/500x844/initial/geometry-differences.json>) · [Harness fixture](<zen-night/500x844/initial/fixture.json>)

90,638 differing pixels · mean RGB absolute delta 14.510 · max 217

Golden Fish checks `{'PASS': 6}` · Firefox checks `{'PASS': 6}`

- Rabbit render diagnostic: box-shadow
- Rabbit render diagnostic: text-shadow
- one or more layout boxes use Rabbit's fallback display mode
- The wide case records the parsed styles and the sidebar box to the right in Golden Fish. Firefox uses the reversed flex order. The narrow layout stacks correctly in both engines.

Median timings and sample counts

| Engine | Measurement | Median | Samples |
| --- | --- | ---: | ---: |
| golden_fish_us | actual_png_encode_and_write | 2242 | 3 |
| golden_fish_us | cpu_paint | 17778 | 3 |
| golden_fish_us | document_load | 3051 | 3 |
| golden_fish_us | engine_fixture_total | 53764 | 3 |
| golden_fish_us | fixture_eval_dom_and_controls_flush | 0 | 3 |
| golden_fish_us | html_parse_and_dom_build | 176 | 3 |
| golden_fish_us | image_decode | 0 | 3 |
| golden_fish_us | initial_layout | 3670 | 3 |
| golden_fish_us | initial_retained_scene_build | 448 | 3 |
| golden_fish_us | initial_style_resolution | 6493 | 3 |
| golden_fish_us | loopback_http | 8273 | 3 |
| golden_fish_us | pixel_conversion | 4826 | 3 |
| golden_fish_us | resource_read | 0 | 3 |
| golden_fish_us | stylesheet_parsing | 278 | 3 |
| golden_fish_us | sunjs_evaluate | 0 | 3 |
| golden_fish_us | viewport_update | 0 | 3 |
| golden_fish_us | worker_wall | 57524 | 3 |
| golden_fish_usage_bytes_or_counts | connected_dom_nodes | 63 | 3 |
| golden_fish_usage_bytes_or_counts | document_bytes | 1026 | 3 |
| golden_fish_usage_bytes_or_counts | layout_boxes | 54 | 3 |
| golden_fish_usage_bytes_or_counts | peak_process_rss_bytes | 1.00721e+07 | 3 |
| golden_fish_usage_bytes_or_counts | resource_bytes | 817 | 3 |
| golden_fish_usage_bytes_or_counts | retained_scene_objects | 120 | 3 |
| firefox_navigation_ms | domContentLoadedEventEnd | 46 | 3 |
| firefox_navigation_ms | domInteractive | 42 | 3 |
| firefox_navigation_ms | loadEventEnd | 96 | 3 |
| firefox_navigation_ms | responseEnd | 5 | 3 |

## todomvc-vanillajs/800x600

### initial

[Golden Fish PNG](<todomvc-vanillajs/800x600/initial/actual.png>) · [Firefox PNG](<todomvc-vanillajs/800x600/initial/firefox.png>) · [Side by side (Golden Fish left)](<todomvc-vanillajs/800x600/initial/side-by-side.png>) · [Raw RGB difference](<todomvc-vanillajs/800x600/initial/diff.png>) · [Golden Fish diagnostics](<todomvc-vanillajs/800x600/initial/golden-fish.json.gz>) · [Firefox diagnostics](<todomvc-vanillajs/800x600/initial/firefox.json>) · [Element differences](<todomvc-vanillajs/800x600/initial/geometry-differences.json>) · [Harness fixture](<todomvc-vanillajs/800x600/initial/fixture.json>)

139,397 differing pixels · mean RGB absolute delta 2.945 · max 254

Golden Fish checks `{'PASS': 3}` · Firefox checks `{'PASS': 3}`

### ready

[Golden Fish PNG](<todomvc-vanillajs/800x600/initial/actual.png>) · [Firefox PNG](<todomvc-vanillajs/800x600/ready/firefox.png>) · [Side by side (Golden Fish left)](<todomvc-vanillajs/800x600/ready/side-by-side.png>) · [Raw RGB difference](<todomvc-vanillajs/800x600/ready/diff.png>) · [Golden Fish diagnostics](<todomvc-vanillajs/800x600/ready/golden-fish.json.gz>) · [Firefox diagnostics](<todomvc-vanillajs/800x600/ready/firefox.json>) · [Element differences](<todomvc-vanillajs/800x600/ready/geometry-differences.json>) · [Harness fixture](<todomvc-vanillajs/800x600/ready/fixture.json>)

131,475 differing pixels · mean RGB absolute delta 3.090 · max 254

Golden Fish checks `{'FAIL': 1, 'NOT_RUN': 1}` · Firefox checks `{'PASS': 1}`
- Golden Fish **FAIL** `{"op": "run_scripts"}` observed `None`
- Golden Fish **NOT_RUN** `{"expected": 0, "selector": ".todo-list li", "type": "count"}` observed `None`

### add

[Golden Fish PNG](<todomvc-vanillajs/800x600/initial/actual.png>) · [Firefox PNG](<todomvc-vanillajs/800x600/add/firefox.png>) · [Side by side (Golden Fish left)](<todomvc-vanillajs/800x600/add/side-by-side.png>) · [Raw RGB difference](<todomvc-vanillajs/800x600/add/diff.png>) · [Golden Fish diagnostics](<todomvc-vanillajs/800x600/add/golden-fish.json.gz>) · [Firefox diagnostics](<todomvc-vanillajs/800x600/add/firefox.json>) · [Element differences](<todomvc-vanillajs/800x600/add/geometry-differences.json>) · [Harness fixture](<todomvc-vanillajs/800x600/add/fixture.json>)

175,505 differing pixels · mean RGB absolute delta 3.912 · max 254

Golden Fish checks `{'FAIL': 1, 'NOT_RUN': 4}` · Firefox checks `{'PASS': 1}`
- Golden Fish **FAIL** `{"op": "run_scripts"}` observed `None`
- Golden Fish **NOT_RUN** `{"op": "click", "selector": ".new-todo"}` observed `None`
- Golden Fish **NOT_RUN** `{"op": "text", "text": "Measure rendering"}` observed `None`
- Golden Fish **NOT_RUN** `{"key": "enter", "op": "key"}` observed `None`
- Golden Fish **NOT_RUN** `{"expected": "Measure rendering", "selector": ".todo-list li label", "type": "text"}` observed `None`

### toggle

[Golden Fish PNG](<todomvc-vanillajs/800x600/initial/actual.png>) · [Firefox PNG](<todomvc-vanillajs/800x600/toggle/firefox.png>) · [Side by side (Golden Fish left)](<todomvc-vanillajs/800x600/toggle/side-by-side.png>) · [Raw RGB difference](<todomvc-vanillajs/800x600/toggle/diff.png>) · [Golden Fish diagnostics](<todomvc-vanillajs/800x600/toggle/golden-fish.json.gz>) · [Firefox diagnostics](<todomvc-vanillajs/800x600/toggle/firefox.json>) · [Element differences](<todomvc-vanillajs/800x600/toggle/geometry-differences.json>) · [Harness fixture](<todomvc-vanillajs/800x600/toggle/fixture.json>)

175,621 differing pixels · mean RGB absolute delta 3.719 · max 254

Golden Fish checks `{'FAIL': 1, 'NOT_RUN': 5}` · Firefox checks `{'PASS': 1}`
- Golden Fish **FAIL** `{"op": "run_scripts"}` observed `None`
- Golden Fish **NOT_RUN** `{"op": "click", "selector": ".new-todo"}` observed `None`
- Golden Fish **NOT_RUN** `{"op": "text", "text": "Measure rendering"}` observed `None`
- Golden Fish **NOT_RUN** `{"key": "enter", "op": "key"}` observed `None`
- Golden Fish **NOT_RUN** `{"op": "click", "selector": ".todo-list .toggle"}` observed `None`
- Golden Fish **NOT_RUN** `{"expected": 1, "selector": ".todo-list li.completed", "type": "count"}` observed `None`

### filter-active

[Golden Fish PNG](<todomvc-vanillajs/800x600/initial/actual.png>) · [Firefox PNG](<todomvc-vanillajs/800x600/filter-active/firefox.png>) · [Side by side (Golden Fish left)](<todomvc-vanillajs/800x600/filter-active/side-by-side.png>) · [Raw RGB difference](<todomvc-vanillajs/800x600/filter-active/diff.png>) · [Golden Fish diagnostics](<todomvc-vanillajs/800x600/filter-active/golden-fish.json.gz>) · [Firefox diagnostics](<todomvc-vanillajs/800x600/filter-active/firefox.json>) · [Element differences](<todomvc-vanillajs/800x600/filter-active/geometry-differences.json>) · [Harness fixture](<todomvc-vanillajs/800x600/filter-active/fixture.json>)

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

[Golden Fish PNG](<todomvc-vanillajs/800x600/initial/actual.png>) · [Firefox PNG](<todomvc-vanillajs/800x600/filter-completed/firefox.png>) · [Side by side (Golden Fish left)](<todomvc-vanillajs/800x600/filter-completed/side-by-side.png>) · [Raw RGB difference](<todomvc-vanillajs/800x600/filter-completed/diff.png>) · [Golden Fish diagnostics](<todomvc-vanillajs/800x600/filter-completed/golden-fish.json.gz>) · [Firefox diagnostics](<todomvc-vanillajs/800x600/filter-completed/firefox.json>) · [Element differences](<todomvc-vanillajs/800x600/filter-completed/geometry-differences.json>) · [Harness fixture](<todomvc-vanillajs/800x600/filter-completed/fixture.json>)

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

[Golden Fish PNG](<todomvc-vanillajs/800x600/initial/actual.png>) · [Firefox PNG](<todomvc-vanillajs/800x600/filter-completed/firefox.png>) · [Side by side (Golden Fish left)](<todomvc-vanillajs/800x600/filter-completed/side-by-side.png>) · [Raw RGB difference](<todomvc-vanillajs/800x600/filter-completed/diff.png>) · [Golden Fish diagnostics](<todomvc-vanillajs/800x600/reload/golden-fish.json.gz>) · [Firefox diagnostics](<todomvc-vanillajs/800x600/reload/firefox.json>) · [Element differences](<todomvc-vanillajs/800x600/reload/geometry-differences.json>) · [Harness fixture](<todomvc-vanillajs/800x600/reload/fixture.json>)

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

[Golden Fish PNG](<todomvc-vanillajs/800x600/initial/actual.png>) · [Firefox PNG](<todomvc-vanillajs/800x600/ready/firefox.png>) · [Side by side (Golden Fish left)](<todomvc-vanillajs/800x600/ready/side-by-side.png>) · [Raw RGB difference](<todomvc-vanillajs/800x600/ready/diff.png>) · [Golden Fish diagnostics](<todomvc-vanillajs/800x600/remove/golden-fish.json.gz>) · [Firefox diagnostics](<todomvc-vanillajs/800x600/remove/firefox.json>) · [Element differences](<todomvc-vanillajs/800x600/remove/geometry-differences.json>) · [Harness fixture](<todomvc-vanillajs/800x600/remove/fixture.json>)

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
- SunJS fails at helpers.js:22:4 on a binding identifier. Its later checkpoints preserve the stopped frame, with dependent operations NOT_RUN. Firefox passes creation, completion, filters, persistence on reload and removal.

Median timings and sample counts

| Engine | Measurement | Median | Samples |
| --- | --- | ---: | ---: |
| golden_fish_us | actual_png_encode_and_write | 2668 | 3 |
| golden_fish_us | cpu_paint | 2523 | 3 |
| golden_fish_us | document_load | 2040 | 3 |
| golden_fish_us | engine_fixture_total | 42022 | 3 |
| golden_fish_us | fixture_eval_dom_and_controls_flush | 0 | 3 |
| golden_fish_us | html_parse_and_dom_build | 223 | 3 |
| golden_fish_us | image_decode | 0 | 3 |
| golden_fish_us | initial_layout | 2788 | 3 |
| golden_fish_us | initial_retained_scene_build | 251 | 3 |
| golden_fish_us | initial_style_resolution | 10414 | 3 |
| golden_fish_us | loopback_http | 7717 | 3 |
| golden_fish_us | pixel_conversion | 7443 | 3 |
| golden_fish_us | resource_read | 0 | 3 |
| golden_fish_us | stylesheet_parsing | 1647 | 3 |
| golden_fish_us | sunjs_evaluate | 0 | 3 |
| golden_fish_us | viewport_update | 0 | 3 |
| golden_fish_us | worker_wall | 50491 | 3 |
| golden_fish_usage_bytes_or_counts | connected_dom_nodes | 105 | 3 |
| golden_fish_usage_bytes_or_counts | document_bytes | 1561 | 3 |
| golden_fish_usage_bytes_or_counts | layout_boxes | 84 | 3 |
| golden_fish_usage_bytes_or_counts | peak_process_rss_bytes | 1.11698e+07 | 3 |
| golden_fish_usage_bytes_or_counts | resource_bytes | 8352 | 3 |
| golden_fish_usage_bytes_or_counts | retained_scene_objects | 59 | 3 |
| firefox_navigation_ms | domContentLoadedEventEnd | 78 | 3 |
| firefox_navigation_ms | domInteractive | 72 | 3 |
| firefox_navigation_ms | loadEventEnd | 123 | 3 |
| firefox_navigation_ms | responseEnd | 5 | 3 |

## todo-event-control/800x600

### initial

[Golden Fish PNG](<todo-event-control/800x600/initial/actual.png>) · [Firefox PNG](<todo-event-control/800x600/initial/firefox.png>) · [Side by side (Golden Fish left)](<todo-event-control/800x600/initial/side-by-side.png>) · [Raw RGB difference](<todo-event-control/800x600/initial/diff.png>) · [Golden Fish diagnostics](<todo-event-control/800x600/initial/golden-fish.json.gz>) · [Firefox diagnostics](<todo-event-control/800x600/initial/firefox.json>) · [Element differences](<todo-event-control/800x600/initial/geometry-differences.json>) · [Harness fixture](<todo-event-control/800x600/initial/fixture.json>)

13,786 differing pixels · mean RGB absolute delta 2.085 · max 255

Golden Fish checks `{'PASS': 2}` · Firefox checks `{'PASS': 2}`

### add

[Golden Fish PNG](<todo-event-control/800x600/add/actual.png>) · [Firefox PNG](<todo-event-control/800x600/add/firefox.png>) · [Side by side (Golden Fish left)](<todo-event-control/800x600/add/side-by-side.png>) · [Raw RGB difference](<todo-event-control/800x600/add/diff.png>) · [Golden Fish diagnostics](<todo-event-control/800x600/add/golden-fish.json.gz>) · [Firefox diagnostics](<todo-event-control/800x600/add/firefox.json>) · [Element differences](<todo-event-control/800x600/add/geometry-differences.json>) · [Harness fixture](<todo-event-control/800x600/add/fixture.json>)

16,232 differing pixels · mean RGB absolute delta 2.736 · max 255

Golden Fish checks `{'PASS': 6}` · Firefox checks `{'PASS': 2}`

### toggle

[Golden Fish PNG](<todo-event-control/800x600/toggle/actual.png>) · [Firefox PNG](<todo-event-control/800x600/toggle/firefox.png>) · [Side by side (Golden Fish left)](<todo-event-control/800x600/toggle/side-by-side.png>) · [Raw RGB difference](<todo-event-control/800x600/toggle/diff.png>) · [Golden Fish diagnostics](<todo-event-control/800x600/toggle/golden-fish.json.gz>) · [Firefox diagnostics](<todo-event-control/800x600/toggle/firefox.json>) · [Element differences](<todo-event-control/800x600/toggle/geometry-differences.json>) · [Harness fixture](<todo-event-control/800x600/toggle/fixture.json>)

16,316 differing pixels · mean RGB absolute delta 2.742 · max 255

Golden Fish checks `{'PASS': 7}` · Firefox checks `{'PASS': 2}`

### remove

[Golden Fish PNG](<todo-event-control/800x600/remove/actual.png>) · [Firefox PNG](<todo-event-control/800x600/remove/firefox.png>) · [Side by side (Golden Fish left)](<todo-event-control/800x600/remove/side-by-side.png>) · [Raw RGB difference](<todo-event-control/800x600/remove/diff.png>) · [Golden Fish diagnostics](<todo-event-control/800x600/remove/golden-fish.json.gz>) · [Firefox diagnostics](<todo-event-control/800x600/remove/firefox.json>) · [Element differences](<todo-event-control/800x600/remove/geometry-differences.json>) · [Harness fixture](<todo-event-control/800x600/remove/fixture.json>)

14,787 differing pixels · mean RGB absolute delta 2.368 · max 255

Golden Fish checks `{'PASS': 7}` · Firefox checks `{'PASS': 1}`

- Rabbit render diagnostic: box-shadow
- Rabbit render diagnostic: text-shadow
- one or more layout boxes use Rabbit's fallback display mode
- Both engines add, mark and remove the task. The linked stylesheet still supplies the completion color after Golden Fish publishes the changed class.

Median timings and sample counts

| Engine | Measurement | Median | Samples |
| --- | --- | ---: | ---: |
| golden_fish_us | actual_png_encode_and_write | 1127 | 3 |
| golden_fish_us | cpu_paint | 3297 | 3 |
| golden_fish_us | document_load | 3155 | 3 |
| golden_fish_us | engine_fixture_total | 19649 | 3 |
| golden_fish_us | fixture_eval_dom_and_controls_flush | 0 | 3 |
| golden_fish_us | html_parse_and_dom_build | 149 | 3 |
| golden_fish_us | image_decode | 0 | 3 |
| golden_fish_us | initial_layout | 493 | 3 |
| golden_fish_us | initial_retained_scene_build | 61 | 3 |
| golden_fish_us | initial_style_resolution | 3559 | 3 |
| golden_fish_us | loopback_http | 4340 | 3 |
| golden_fish_us | pixel_conversion | 3773 | 3 |
| golden_fish_us | resource_read | 0 | 3 |
| golden_fish_us | stylesheet_parsing | 136 | 3 |
| golden_fish_us | sunjs_evaluate | 0 | 3 |
| golden_fish_us | viewport_update | 0 | 3 |
| golden_fish_us | worker_wall | 23222 | 3 |
| golden_fish_usage_bytes_or_counts | connected_dom_nodes | 42 | 3 |
| golden_fish_usage_bytes_or_counts | document_bytes | 528 | 3 |
| golden_fish_usage_bytes_or_counts | layout_boxes | 30 | 3 |
| golden_fish_usage_bytes_or_counts | peak_process_rss_bytes | 1.02646e+07 | 3 |
| golden_fish_usage_bytes_or_counts | resource_bytes | 179 | 3 |
| golden_fish_usage_bytes_or_counts | retained_scene_objects | 18 | 3 |
| firefox_navigation_ms | domContentLoadedEventEnd | 37 | 3 |
| firefox_navigation_ms | domInteractive | 36 | 3 |
| firefox_navigation_ms | loadEventEnd | 69 | 3 |
| firefox_navigation_ms | responseEnd | 5 | 3 |

## wpt-flex-gap-position/800x600

### initial

[Golden Fish PNG](<wpt-flex-gap-position/800x600/initial/actual.png>) · [Firefox PNG](<wpt-flex-gap-position/800x600/initial/firefox.png>) · [Side by side (Golden Fish left)](<wpt-flex-gap-position/800x600/initial/side-by-side.png>) · [Raw RGB difference](<wpt-flex-gap-position/800x600/initial/diff.png>) · [Golden Fish diagnostics](<wpt-flex-gap-position/800x600/initial/golden-fish.json.gz>) · [Firefox diagnostics](<wpt-flex-gap-position/800x600/initial/firefox.json>) · [Element differences](<wpt-flex-gap-position/800x600/initial/geometry-differences.json>) · [Harness fixture](<wpt-flex-gap-position/800x600/initial/fixture.json>)

2,818 differing pixels · mean RGB absolute delta 0.534 · max 255

Golden Fish checks `{'FAIL': 1}` · Firefox checks `{'PASS': 1}`
- Golden Fish **FAIL** `{"type": "min_box_width", "selector": "div", "expected": 100}` observed `[26.0]`

### reftest-reference

[Golden Fish PNG](<wpt-flex-gap-position/800x600/initial/actual.png>) · [Firefox PNG](<wpt-flex-gap-position/800x600/initial/firefox.png>) · [Side by side (Golden Fish left)](<wpt-flex-gap-position/800x600/initial/side-by-side.png>) · [Raw RGB difference](<wpt-flex-gap-position/800x600/initial/diff.png>) · [Golden Fish diagnostics](<wpt-flex-gap-position/800x600/reftest-reference/golden-fish.json.gz>) · [Firefox diagnostics](<wpt-flex-gap-position/800x600/reftest-reference/firefox.json>) · [Element differences](<wpt-flex-gap-position/800x600/reftest-reference/geometry-differences.json>) · [Harness fixture](<wpt-flex-gap-position/800x600/reftest-reference/fixture.json>) · [golden-fish reftest diff.png](<wpt-flex-gap-position/800x600/reftest-golden-fish/diff.png>) · [golden-fish reftest side-by-side.png](<wpt-flex-gap-position/800x600/reftest-golden-fish/side-by-side.png>) · [firefox reftest diff.png](<wpt-flex-gap-position/800x600/reftest-golden-fish/diff.png>) · [firefox reftest side-by-side.png](<wpt-flex-gap-position/800x600/reftest-firefox/side-by-side.png>)

2,818 differing pixels · mean RGB absolute delta 0.534 · max 255

Golden Fish checks `{}` · Firefox checks `{}`
- golden-fish match **PASS**
- firefox match **PASS**

- Rabbit render diagnostic: box-shadow
- Rabbit render diagnostic: text-shadow
- one or more layout boxes use Rabbit's fallback display mode
- Both exact match verdicts pass, while Golden Fish gives the main box 26 CSS px instead of the independent minimum of 100 CSS px. Firefox measures about 120 CSS px.

Median timings and sample counts

| Engine | Measurement | Median | Samples |
| --- | --- | ---: | ---: |
| golden_fish_us | actual_png_encode_and_write | 648 | 3 |
| golden_fish_us | cpu_paint | 200 | 3 |
| golden_fish_us | document_load | 1339 | 3 |
| golden_fish_us | engine_fixture_total | 7465 | 3 |
| golden_fish_us | fixture_eval_dom_and_controls_flush | 0 | 3 |
| golden_fish_us | html_parse_and_dom_build | 92 | 3 |
| golden_fish_us | image_decode | 0 | 3 |
| golden_fish_us | initial_layout | 165 | 3 |
| golden_fish_us | initial_retained_scene_build | 19 | 3 |
| golden_fish_us | initial_style_resolution | 921 | 3 |
| golden_fish_us | loopback_http | 1307 | 3 |
| golden_fish_us | pixel_conversion | 2508 | 3 |
| golden_fish_us | resource_read | 0 | 3 |
| golden_fish_us | stylesheet_parsing | 49 | 3 |
| golden_fish_us | sunjs_evaluate | 0 | 3 |
| golden_fish_us | viewport_update | 0 | 3 |
| golden_fish_us | worker_wall | 9316 | 3 |
| golden_fish_usage_bytes_or_counts | connected_dom_nodes | 38 | 3 |
| golden_fish_usage_bytes_or_counts | document_bytes | 941 | 3 |
| golden_fish_usage_bytes_or_counts | layout_boxes | 27 | 3 |
| golden_fish_usage_bytes_or_counts | peak_process_rss_bytes | 9.73619e+06 | 3 |
| golden_fish_usage_bytes_or_counts | resource_bytes | 0 | 3 |
| golden_fish_usage_bytes_or_counts | retained_scene_objects | 9 | 3 |
| firefox_navigation_ms | domContentLoadedEventEnd | 15 | 3 |
| firefox_navigation_ms | domInteractive | 14 | 3 |
| firefox_navigation_ms | loadEventEnd | 17 | 3 |
| firefox_navigation_ms | responseEnd | 2 | 3 |

## wpt-flex-gap-horizontal/800x600

### initial

[Golden Fish PNG](<wpt-flex-gap-horizontal/800x600/initial/actual.png>) · [Firefox PNG](<wpt-flex-gap-horizontal/800x600/initial/firefox.png>) · [Side by side (Golden Fish left)](<wpt-flex-gap-horizontal/800x600/initial/side-by-side.png>) · [Raw RGB difference](<wpt-flex-gap-horizontal/800x600/initial/diff.png>) · [Golden Fish diagnostics](<wpt-flex-gap-horizontal/800x600/initial/golden-fish.json.gz>) · [Firefox diagnostics](<wpt-flex-gap-horizontal/800x600/initial/firefox.json>) · [Element differences](<wpt-flex-gap-horizontal/800x600/initial/geometry-differences.json>) · [Harness fixture](<wpt-flex-gap-horizontal/800x600/initial/fixture.json>)

82,701 differing pixels · mean RGB absolute delta 22.627 · max 255

Golden Fish checks `{'FAIL': 2}` · Firefox checks `{'PASS': 2}`
- Golden Fish **FAIL** `{"expected": 100.0, "field": "height", "rect": "border", "selector": "section", "tolerance": 1.0, "type": "geometry"}` observed `0.0`
- Golden Fish **FAIL** `{"type": "min_box_width", "selector": "section > div", "expected": 200}` observed `[0.0, 0.0, 0.0]`

### reftest-reference

[Golden Fish PNG](<wpt-flex-gap-horizontal/800x600/initial/actual.png>) · [Firefox PNG](<wpt-flex-gap-horizontal/800x600/initial/firefox.png>) · [Side by side (Golden Fish left)](<wpt-flex-gap-horizontal/800x600/initial/side-by-side.png>) · [Raw RGB difference](<wpt-flex-gap-horizontal/800x600/initial/diff.png>) · [Golden Fish diagnostics](<wpt-flex-gap-horizontal/800x600/reftest-reference/golden-fish.json.gz>) · [Firefox diagnostics](<wpt-flex-gap-horizontal/800x600/reftest-reference/firefox.json>) · [Element differences](<wpt-flex-gap-horizontal/800x600/reftest-reference/geometry-differences.json>) · [Harness fixture](<wpt-flex-gap-horizontal/800x600/reftest-reference/fixture.json>) · [golden-fish reftest diff.png](<wpt-flex-gap-position/800x600/reftest-golden-fish/diff.png>) · [golden-fish reftest side-by-side.png](<wpt-flex-gap-horizontal/800x600/reftest-golden-fish/side-by-side.png>) · [firefox reftest diff.png](<wpt-flex-gap-position/800x600/reftest-golden-fish/diff.png>) · [firefox reftest side-by-side.png](<wpt-flex-gap-horizontal/800x600/reftest-firefox/side-by-side.png>)

82,701 differing pixels · mean RGB absolute delta 22.627 · max 255

Golden Fish checks `{}` · Firefox checks `{}`
- golden-fish match **PASS**
- firefox match **PASS**

- Rabbit render diagnostic: box-shadow
- Rabbit render diagnostic: text-shadow
- one or more layout boxes use Rabbit's fallback display mode
- Both exact match verdicts pass. Golden Fish gives the section and its three children zero height or width in the independent checks. Firefox shows the 100 px section and the three visible items.

Median timings and sample counts

| Engine | Measurement | Median | Samples |
| --- | --- | ---: | ---: |
| golden_fish_us | actual_png_encode_and_write | 687 | 3 |
| golden_fish_us | cpu_paint | 238 | 3 |
| golden_fish_us | document_load | 1031 | 3 |
| golden_fish_us | engine_fixture_total | 7159 | 3 |
| golden_fish_us | fixture_eval_dom_and_controls_flush | 0 | 3 |
| golden_fish_us | html_parse_and_dom_build | 126 | 3 |
| golden_fish_us | image_decode | 0 | 3 |
| golden_fish_us | initial_layout | 261 | 3 |
| golden_fish_us | initial_retained_scene_build | 45 | 3 |
| golden_fish_us | initial_style_resolution | 944 | 3 |
| golden_fish_us | loopback_http | 990 | 3 |
| golden_fish_us | pixel_conversion | 2086 | 3 |
| golden_fish_us | resource_read | 0 | 3 |
| golden_fish_us | stylesheet_parsing | 67 | 3 |
| golden_fish_us | sunjs_evaluate | 0 | 3 |
| golden_fish_us | viewport_update | 0 | 3 |
| golden_fish_us | worker_wall | 9268 | 3 |
| golden_fish_usage_bytes_or_counts | connected_dom_nodes | 40 | 3 |
| golden_fish_usage_bytes_or_counts | document_bytes | 882 | 3 |
| golden_fish_usage_bytes_or_counts | layout_boxes | 25 | 3 |
| golden_fish_usage_bytes_or_counts | peak_process_rss_bytes | 9.58464e+06 | 3 |
| golden_fish_usage_bytes_or_counts | resource_bytes | 0 | 3 |
| golden_fish_usage_bytes_or_counts | retained_scene_objects | 25 | 3 |
| firefox_navigation_ms | domContentLoadedEventEnd | 13 | 3 |
| firefox_navigation_ms | domInteractive | 12 | 3 |
| firefox_navigation_ms | loadEventEnd | 15 | 3 |
| firefox_navigation_ms | responseEnd | 2 | 3 |

## wpt-mismatch-control/800x600

### initial

[Golden Fish PNG](<wpt-mismatch-control/800x600/initial/actual.png>) · [Firefox PNG](<wpt-mismatch-control/800x600/initial/firefox.png>) · [Side by side (Golden Fish left)](<wpt-mismatch-control/800x600/initial/side-by-side.png>) · [Raw RGB difference](<wpt-mismatch-control/800x600/initial/diff.png>) · [Golden Fish diagnostics](<wpt-mismatch-control/800x600/initial/golden-fish.json.gz>) · [Firefox diagnostics](<wpt-mismatch-control/800x600/initial/firefox.json>) · [Element differences](<wpt-mismatch-control/800x600/initial/geometry-differences.json>) · [Harness fixture](<wpt-mismatch-control/800x600/initial/fixture.json>)

480,000 differing pixels · mean RGB absolute delta 212.333 · max 255

Golden Fish checks `{}` · Firefox checks `{}`

### reftest-reference

[Golden Fish PNG](<wpt-mismatch-control/800x600/initial/actual.png>) · [Firefox PNG](<wpt-mismatch-control/800x600/reftest-reference/firefox.png>) · [Side by side (Golden Fish left)](<wpt-mismatch-control/800x600/reftest-reference/side-by-side.png>) · [Raw RGB difference](<wpt-mismatch-control/800x600/reftest-reference/diff.png>) · [Golden Fish diagnostics](<wpt-mismatch-control/800x600/reftest-reference/golden-fish.json.gz>) · [Firefox diagnostics](<wpt-mismatch-control/800x600/reftest-reference/firefox.json>) · [Element differences](<wpt-mismatch-control/800x600/reftest-reference/geometry-differences.json>) · [Harness fixture](<wpt-mismatch-control/800x600/reftest-reference/fixture.json>) · [golden-fish reftest diff.png](<wpt-flex-gap-position/800x600/reftest-golden-fish/diff.png>) · [golden-fish reftest side-by-side.png](<wpt-mismatch-control/800x600/reftest-golden-fish/side-by-side.png>) · [firefox reftest diff.png](<wpt-mismatch-control/800x600/reftest-firefox/diff.png>) · [firefox reftest side-by-side.png](<wpt-mismatch-control/800x600/reftest-firefox/side-by-side.png>)

480,000 differing pixels · mean RGB absolute delta 170.000 · max 255

Golden Fish checks `{}` · Firefox checks `{}`
- golden-fish mismatch **FAIL**
- firefox mismatch **PASS**

- Rabbit render diagnostic: box-shadow
- Rabbit render diagnostic: text-shadow
- one or more layout boxes use Rabbit's fallback display mode
- Golden Fish parses the :root declaration but reports no html/body elements in either minimal document. Both Golden Fish frames are white. Firefox creates the implicit root and paints green and red respectively.

Median timings and sample counts

| Engine | Measurement | Median | Samples |
| --- | --- | ---: | ---: |
| golden_fish_us | actual_png_encode_and_write | 837 | 3 |
| golden_fish_us | cpu_paint | 177 | 3 |
| golden_fish_us | document_load | 1083 | 3 |
| golden_fish_us | engine_fixture_total | 7072 | 3 |
| golden_fish_us | fixture_eval_dom_and_controls_flush | 0 | 3 |
| golden_fish_us | html_parse_and_dom_build | 66 | 3 |
| golden_fish_us | image_decode | 0 | 3 |
| golden_fish_us | initial_layout | 53 | 3 |
| golden_fish_us | initial_retained_scene_build | 7 | 3 |
| golden_fish_us | initial_style_resolution | 609 | 3 |
| golden_fish_us | loopback_http | 1037 | 3 |
| golden_fish_us | pixel_conversion | 2636 | 3 |
| golden_fish_us | resource_read | 0 | 3 |
| golden_fish_us | stylesheet_parsing | 48 | 3 |
| golden_fish_us | sunjs_evaluate | 0 | 3 |
| golden_fish_us | viewport_update | 0 | 3 |
| golden_fish_us | worker_wall | 9276 | 3 |
| golden_fish_usage_bytes_or_counts | connected_dom_nodes | 8 | 3 |
| golden_fish_usage_bytes_or_counts | document_bytes | 126 | 3 |
| golden_fish_usage_bytes_or_counts | layout_boxes | 3 | 3 |
| golden_fish_usage_bytes_or_counts | peak_process_rss_bytes | 9.60922e+06 | 3 |
| golden_fish_usage_bytes_or_counts | resource_bytes | 0 | 3 |
| golden_fish_usage_bytes_or_counts | retained_scene_objects | 2 | 3 |
| firefox_navigation_ms | domContentLoadedEventEnd | 13 | 3 |
| firefox_navigation_ms | domInteractive | 12 | 3 |
| firefox_navigation_ms | loadEventEnd | 14 | 3 |
| firefox_navigation_ms | responseEnd | 2 | 3 |

## reftest-mismatch-control/800x600

### initial

[Golden Fish PNG](<reftest-mismatch-control/800x600/initial/actual.png>) · [Firefox PNG](<reftest-mismatch-control/800x600/initial/firefox.png>) · [Side by side (Golden Fish left)](<reftest-mismatch-control/800x600/initial/side-by-side.png>) · [Raw RGB difference](<reftest-mismatch-control/800x600/initial/diff.png>) · [Golden Fish diagnostics](<reftest-mismatch-control/800x600/initial/golden-fish.json.gz>) · [Firefox diagnostics](<reftest-mismatch-control/800x600/initial/firefox.json>) · [Element differences](<reftest-mismatch-control/800x600/initial/geometry-differences.json>) · [Harness fixture](<reftest-mismatch-control/800x600/initial/fixture.json>)

3,072 differing pixels · mean RGB absolute delta 1.359 · max 255

Golden Fish checks `{}` · Firefox checks `{}`

### reftest-reference

[Golden Fish PNG](<reftest-mismatch-control/800x600/reftest-reference/actual.png>) · [Firefox PNG](<reftest-mismatch-control/800x600/reftest-reference/firefox.png>) · [Side by side (Golden Fish left)](<reftest-mismatch-control/800x600/reftest-reference/side-by-side.png>) · [Raw RGB difference](<reftest-mismatch-control/800x600/reftest-reference/diff.png>) · [Golden Fish diagnostics](<reftest-mismatch-control/800x600/reftest-reference/golden-fish.json.gz>) · [Firefox diagnostics](<reftest-mismatch-control/800x600/reftest-reference/firefox.json>) · [Element differences](<reftest-mismatch-control/800x600/reftest-reference/geometry-differences.json>) · [Harness fixture](<reftest-mismatch-control/800x600/reftest-reference/fixture.json>) · [golden-fish reftest diff.png](<reftest-mismatch-control/800x600/reftest-golden-fish/diff.png>) · [golden-fish reftest side-by-side.png](<reftest-mismatch-control/800x600/reftest-golden-fish/side-by-side.png>) · [firefox reftest diff.png](<reftest-mismatch-control/800x600/reftest-firefox/diff.png>) · [firefox reftest side-by-side.png](<reftest-mismatch-control/800x600/reftest-firefox/side-by-side.png>)

3,072 differing pixels · mean RGB absolute delta 1.088 · max 255

Golden Fish checks `{}` · Firefox checks `{}`
- golden-fish mismatch **PASS**
- firefox mismatch **PASS**

- Rabbit render diagnostic: box-shadow
- Rabbit render diagnostic: text-shadow
- one or more layout boxes use Rabbit's fallback display mode
- The two authored block backgrounds differ by 10,000 pixels in each engine, satisfying the mismatch relationship.

Median timings and sample counts

| Engine | Measurement | Median | Samples |
| --- | --- | ---: | ---: |
| golden_fish_us | actual_png_encode_and_write | 758 | 3 |
| golden_fish_us | cpu_paint | 144 | 3 |
| golden_fish_us | document_load | 1006 | 3 |
| golden_fish_us | engine_fixture_total | 6369 | 3 |
| golden_fish_us | fixture_eval_dom_and_controls_flush | 0 | 3 |
| golden_fish_us | html_parse_and_dom_build | 55 | 3 |
| golden_fish_us | image_decode | 0 | 3 |
| golden_fish_us | initial_layout | 51 | 3 |
| golden_fish_us | initial_retained_scene_build | 7 | 3 |
| golden_fish_us | initial_style_resolution | 529 | 3 |
| golden_fish_us | loopback_http | 963 | 3 |
| golden_fish_us | pixel_conversion | 2333 | 3 |
| golden_fish_us | resource_read | 0 | 3 |
| golden_fish_us | stylesheet_parsing | 6 | 3 |
| golden_fish_us | sunjs_evaluate | 0 | 3 |
| golden_fish_us | viewport_update | 0 | 3 |
| golden_fish_us | worker_wall | 9279 | 3 |
| golden_fish_usage_bytes_or_counts | connected_dom_nodes | 9 | 3 |
| golden_fish_usage_bytes_or_counts | document_bytes | 185 | 3 |
| golden_fish_usage_bytes_or_counts | layout_boxes | 6 | 3 |
| golden_fish_usage_bytes_or_counts | peak_process_rss_bytes | 9.59693e+06 | 3 |
| golden_fish_usage_bytes_or_counts | resource_bytes | 0 | 3 |
| golden_fish_usage_bytes_or_counts | retained_scene_objects | 4 | 3 |
| firefox_navigation_ms | domContentLoadedEventEnd | 9 | 3 |
| firefox_navigation_ms | domInteractive | 8 | 3 |
| firefox_navigation_ms | loadEventEnd | 9 | 3 |
| firefox_navigation_ms | responseEnd | 2 | 3 |
