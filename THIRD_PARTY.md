# What this is built with

Isocratic is under the [GPL, version 3 or later](LICENSE). Everything it is made of is under the MIT licence or something as free, and keeps its own licence.

| Part | Built from |
|---|---|
| All of it | [Blood](https://github.com/anomalyco/blood) and its standard library ([its licence](licenses/blood.txt), [what it brings along](licenses/blood-third-party.md)), with tables made from the [Unicode](licenses/unicode.txt) character data |
| The engine | Two pieces rewritten after others: the sines, exponentials and logarithms after [libm](licenses/libm.txt), and the packing of files after [miniz_oxide](licenses/miniz_oxide.md) ([and miniz](licenses/miniz.md)). The readers, the peak finding, the fitting and the unpacker for LZMA2 are our own |
| The page | The engine, and plain JavaScript for what only a browser can do. No framework, nothing loaded from elsewhere |
| Command line and agent server | The engine. Drawings become pictures with a piece rewritten [after others](licenses/raster.md). The letters in them are outlines of [Inter](https://github.com/rsms/inter), under the [SIL Open Font License](licenses/inter-OFL.txt) |
| Desktop app | The page in the web view your system already has. On Windows, Microsoft's `WebView2Loader.dll` lies beside it, under its own [free licence](https://www.nuget.org/packages/Microsoft.Web.WebView2) |

## Test data

Data used to measure accuracy are named with their source in [docs/accuracy.md](docs/accuracy.md) and [docs/spectra.md](docs/spectra.md). They are not in this repository.

File formats were learned from files and published descriptions, checked against the instrument programs' own exports.

## Names

Agilent, ChemStation, OpenLab, MassHunter and EZChrom, Shimadzu and LabSolutions, Thermo and Chromeleon, Cytiva, ÄKTA and UNICORN, Waters and Empower, DataApex and Clarity, DryLab, and the other product names here belong to their owners. They are used to say which files open and what else exists. None of these companies made, checked or endorsed Isocratic.
