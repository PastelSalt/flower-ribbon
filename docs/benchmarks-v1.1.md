# Benchmarks and measurements (v1.1 Wave 3)

Measured on the development laptop (2 cores, 16 GB). Synthetic covers only (no `samples/` needed):
`tests/fixtures/covers/cover-{420,444}.jpg` (about 20 k dry coefficients) and two generated
1280 x 960 textured JPEGs, quality 85, 4:2:0 and 4:4:4 (about 150 k dry coefficients).
"Dry" means a luminance AC coefficient with `|c| >= 2`.

## JPEG: UERD cost fix (`CP-02`, `CP-03`)

Same cover, same payload, v1.0.0 release binary against this branch (`ribbon-cli eval --json`).
Fewer modified coefficients at the same payload means a lower embedding footprint. Decoding does
not depend on the cost function, so files from both builds open with both builds
(checked with the v1.0.0 binary on 4:2:0 and 4:4:4 stego files from this branch).

| Cover | Payload | Modified coeffs v1.0.0 | Modified coeffs v1.1 | Change |
|---|---:|---:|---:|---:|
| `cover-420.jpg` | 600 B | 2,624 | 2,501 | -4.7 % |
| `cover-444.jpg` | 600 B | 2,596 | 2,511 | -3.3 % |
| generated 4:2:0 | 5,000 B | 11,141 | 10,244 | -8.1 % |
| generated 4:4:4 | 5,000 B | 11,152 | 10,261 | -8.0 % |

## JPEG: real wet-paper capacity (`CP-01`)

Largest payload that embeds with wet-paper STC (`h = 7`), found by bisection with a fresh random key
per attempt, as a fraction of the nominal dry-coefficient capacity:

| Cover | Dry bits | Best measured | Worst measured |
|---|---:|---:|---:|
| `cover-420.jpg` | 20,226 | 56 % | 49 % |
| `cover-444.jpg` | 20,227 | 57 % | 37 % |
| generated 4:2:0 | 149,839 | 41 % | n/a |
| generated 4:4:4 | 149,839 | 41 % | n/a |

Near the limit success depends on the random key: at 28 to 33 % of nominal about 2 to 5 % of keys fail (1 to 2 of 40 on each small cover; none at 25 % or below in 80 tries). `hide` therefore retries with a fresh key up to 5 times. The gate (`JPEG_STC_PRACTICAL_FRACTION`) is `0.33`. `hide` now reports this figure in the capacity
error and `inspect` shows it as the maximum payload. Larger payloads need `--allow-overflow`.

## PNG: HILL + STC cost (`CP-07`)

2000 x 2000 RGB noise image (4 MP), `ribbon-cli eval`:

| Mode | Encode time | Peak RSS |
|---|---:|---:|
| `png-v2` (HILL + STC h=7) | 30.6 s | 399 MB |
| `png-v3` (HILL + STC h=10) | 85.1 s | 400 MB |
| `png-v4` (ternary +-1 STC) | 50.9 s | 413 MB |

That is about 100 bytes per pixel and linear time growth, so 24 MP would need about 2.4 GB and several
minutes. HILL + STC modes now refuse covers above 16 MP (`MAX_STC_PIXELS`) with a message that points
to `png-v1`. The 24 MP run itself was not done: it would exceed what this laptop can do comfortably.

## Steganalysis estimators (`CE-06`, `CE-08`)

RS now uses the standard groups of 4 horizontally adjacent pixels; chi-square uses pairs - 1 degrees of
freedom. On a textured test image with a known LSB replacement rate, the RS estimate was 0.45 for a true
rate of 0.5 (tests assert 0.1 to 0.55 at 25 %, 0.3 to 0.7 at 50 %, above 0.8 at 100 %). When the
quadratic has no real root (fully randomized LSB plane) the estimator falls back to `1 - |d0| / |d-0|`
instead of reporting 0. Treat both numbers as indicators, not proof.
