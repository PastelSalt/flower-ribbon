# Audit: Tauri app (`apps/ribbon-app`), 2026-12-21

Scope: layout at five window sizes (760x560 to 1920x1080), DOM accessibility scan of all five pages,
a read of every Rust command and every front-end module, and the Tauri config. Method: CDP-driven
runs of the real app plus code review. Not covered: a real screen reader, a release build.

| ID | Severity | Finding | Fix |
|---|---|---|---|
| S1 | High | `csp` was `null`, so any injected markup could run script or call out. | Strict CSP (self only, `img-src data:`). |
| S2 | Medium | `open_folder` and `reveal` passed any string to `explorer.exe`; a file path would launch that file. | `open_folder` accepts directories only; `reveal` accepts existing paths only. |
| S3 | Medium | Reloading the page left an unlocked vault in Rust memory with no UI showing it. | Lock on every page start. |
| S4 | Low | `describe_cover` read the whole file before checking its size. | Check the size first; skip the preview above 12 MiB. |
| S5 | Low | Browser chrome in release builds: right-click menu (Reload, Back), F5, Ctrl+R, Ctrl+P. | Blocked outside text fields. |
| D1 | Medium | Discreet mode changed only `document.title`; the window title, header name, About logo and welcome credit still showed the app. | Native title set to "Notes", header name "Notes", credit and logos hidden. |
| L1 | Medium | At the default 1100x740 the "Will it fit?" panel is cut off by the footer. | Compact spacing on short windows. |
| A1 | Medium | Esc inside a text or password field stepped back a page. | Esc only steps back when focus is not in a field. |
| A2 | Medium | The whole stage was `aria-live`, so a screen reader re-read it on every render. | Removed; focus moves to the step heading when the step changes. |
| A3 | Low | No high-contrast (`forced-colors`) styles. | Added borders and focus colours for forced colours. |
| U1 | Low | Dropping a folder or an unsupported file did nothing, silently. | A short message says what was skipped. |
| P1 | Info | Release build (`panic = "abort"`, fat LTO, `custom-protocol`) is untested. | Build once before shipping. |
| P2 | Info | The taskbar icon cannot change in Discreet mode. | Documented. |

Checked and fine: every dynamic string in the templates goes through `esc()`; image previews are
accepted by magic bytes only (no SVG); passwords are wiped after use; saving never overwrites; no
horizontal scroll at any tested size; headings, landmarks, `lang`, labels and names present on all
controls; reduced motion honoured.
