# Isocratic in Blood

Isocratic 1.0 was Rust and JavaScript. It's now written in [Blood](https://github.com/anomalyco/blood): the engine, the page, the command line, the desktop apps and the Python package. This page has the numbers, how they were taken, and what went back to Blood and to other science software on the way.

## How much faster

1.0.0 as released against this version, on an M4 Pro Mac. Medians of 20 alternating rounds.

| Command line | 1.0.0 | Now | |
|---|---:|---:|---:|
| Open a file of 300,000 points | 131 ms | 27 ms | **4.9x** |
| 100 files | 412 ms | 130 ms | **3.2x** |
| 1,000 files | 4,678 ms | 1,772 ms | **2.6x** |
| Explain a number | 558 ms | 293 ms | **1.9x** |
| Fix a peak by hand | 332 ms | 197 ms | **1.7x** |
| Find and measure every peak | 295 ms | 193 ms | **1.5x** |
| Export to Excel | 293 ms | 193 ms | **1.5x** |

| Engine of the web page | 1.0.0 | Now | |
|---|---:|---:|---:|
| Fix a peak by hand | 162 ms | 4.1 ms | **39x** |
| Explain a number | 647 ms | 128 ms | **5.0x** |
| Open a file of 300,000 points | 288 ms | 104 ms | **2.8x** |
| Export to Excel | 165 ms | 88 ms | **1.9x** |
| 100 files | 985 ms | 741 ms | **1.3x** |
| 1,000 files | 9,750 ms | 7,570 ms | **1.3x** |
| Find and measure every peak | 296 ms | 283 ms | **1.05x** |

The command line times include starting the program and reading the files. The page's engine was timed in Node, without drawing.

Half the work, too: 1,000 files take 88 billion processor instructions where 1.0.0 took 172 billion.

## How much smaller

| | 1.0.0 | Now | |
|---|---:|---:|---:|
| Mac app, download, Apple chip | 3.14 MB | 2.38 MB | **24% less** |
| Linux package | 4.04 MB | 2.14 MB | **47% less** |
| Windows installer | 3.28 MB | 2.24 MB | **32% less** |
| First visit to the web page | 826 KB | 775 KB | **6% less** |
| Command line program on disk | 7.12 MB | 6.88 MB | **3% less** |

Two things grew, because the new version does far more. The command line download went from 3.17 to 3.42 MB. The web page fetches another 1.2 MB of tools once a run is open. Its engine uses about a tenth more memory, 221 MB against 199 on one large file.

[Every figure with its range](bench/results/release/versus-2026-12-25.md)

## Same answers

- 15,726 calculations were recorded from 1.0 and asked again. Every one came out the same, letter by letter.
- The page was asked 193,677 questions beside the old one. No difference.
- In 1,000 test files, 58 differ from 1.0.0 in the last digits, by at most 8 parts in a million million. The command line and the web page used to disagree there. Now they don't.
- 1.0 had seventeen faults of its own that turned up while it was being ported. They're fixed here. The [changelog](CHANGELOG.md) says which.

## Sent to Blood

Rewriting this turned up six things in the compiler and its library. Each was reported with a patch.

| | |
|---|---|
| [#5642](https://github.com/anomalyco/blood/issues/5642) | Text handed to a function was rebuilt at every call. The patch makes a web build with a lot of text 4% smaller |
| [#5578](https://github.com/anomalyco/blood/issues/5578) | Fused multiply-add costs 7 to 10 times as much on the web, and nothing said so |
| [#5643](https://github.com/anomalyco/blood/issues/5643) | A pair of plain values was refused as the default of a field |
| [#5546](https://github.com/anomalyco/blood/issues/5546) | A second program in one package got an error about generics, which had nothing to do with it |
| [#5646](https://github.com/anomalyco/blood/issues/5646) | One of the compiler's own tests failed on a clean checkout |
| [#1955](https://github.com/anomalyco/blood/issues/1955#issuecomment-8061969694) | Somebody else's report: a function kept in a variable seemed to borrow its arguments. A second case, and a patch for it |

## Sent to other science software

Building Isocratic meant reading how others do it, and fixing what turned up there.

| | |
|---|---|
| [MOCCA](https://github.com/Bayer-Group/MOCCA) | [31% less processor time](https://github.com/Bayer-Group/MOCCA/pull/26) and [nine small bugs](https://github.com/Bayer-Group/MOCCA/pull/27) |
| [rainbow](https://github.com/evanyeyeye/rainbow) | [The trace of another ion came back](https://github.com/evanyeyeye/rainbow/pull/97) when labels were out of order, and [a blank Waters function](https://github.com/evanyeyeye/rainbow/pull/98) stopped the whole run |
| [hplc-py](https://github.com/cremerlab/hplc-py) | [Matched compounds were dropped](https://github.com/cremerlab/hplc-py/pull/34) when only some had a calibration |
| [netcdfjs](https://github.com/cheminfo/netcdfjs) | [Names with accents](https://github.com/cheminfo/netcdfjs/pull/41) and [files without variables](https://github.com/cheminfo/netcdfjs/pull/42) |
| [HPLC Simulator](https://github.com/pgboswell/hplc-simulator) | [A delay from a mixer without volume](https://github.com/pgboswell/hplc-simulator/pull/1) and [overlays that work 33 times faster](https://github.com/pgboswell/hplc-simulator/pull/2) |

## Build it yourself

```sh
blood build --release iso.cli.main -o isocratic   # the command line
sh scripts/build-web.sh                           # the page, in dist/
blood test                                        # 752 tests of the engine, the command line and the page
```

Blood 0.0.22 is pinned in `workspace.blood`. `scripts/build-web.sh` says what else the page needs.
