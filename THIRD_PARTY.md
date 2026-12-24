# What this is built with

Isocratic is under the [GPL, version 3 or later](LICENSE). Everything it is made of is under the MIT licence or something as free, and keeps its own licence.

| Part | Built from |
|---|---|
| The engine | [serde](https://serde.rs), [sha2](https://github.com/RustCrypto/hashes), [libm](https://github.com/rust-lang/compiler-builtins), [miniz_oxide](https://github.com/Frommi/miniz_oxide). The readers, the peak finding, the fitting and the unpacker for LZMA2 are our own |
| The page | The engine and plain JavaScript. No framework, nothing loaded from elsewhere |
| Command line and agent server | The engine, and [resvg](https://github.com/linebender/resvg) to turn a drawing into a picture. The letters in it are outlines of [Inter](https://github.com/rsms/inter), under the [SIL Open Font License](crates/cli/font/OFL.txt) |
| Desktop app | The page inside [Tauri](https://tauri.app). It shows it in the web view your system already has |

Tauri brings along a few libraries under the MPL-2.0 (`cssparser`, `dtoa-short`, `option-ext`, `selectors`), used as they come from their authors.

`python3 scripts/notices.py` prints the full licence text of every library, and stops if one of them would bind the whole program. Each release carries that list.

## Test data

Every file in `crates/core/tests/fixtures`, with its source, licence and what we cut away, is listed in [the README there](crates/core/tests/fixtures/README.md). Data used only to measure accuracy are named with their source in [docs/accuracy.md](docs/accuracy.md) and [docs/spectra.md](docs/spectra.md). They are not in this repository.

File formats were learned from files and published descriptions, checked against the instrument programs' own exports.

## Names

Agilent, ChemStation, OpenLab, MassHunter and EZChrom, Shimadzu and LabSolutions, Thermo and Chromeleon, Cytiva, ÄKTA and UNICORN, Waters and Empower, DataApex and Clarity, DryLab, and the other product names here belong to their owners. They are used to say which files open and what else exists. None of these companies made, checked or endorsed Isocratic.
