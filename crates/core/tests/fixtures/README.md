# Test files

| File | Where it comes from |
|---|---|
| `seconds.cdf`, `minutes.cdf` | Invented traces. `write.py` makes them with Unidata's netCDF library. |
| `agilent_hplc.cdf` | A real Agilent HPLC run from the test data of [cheminfo/netcdfjs](https://github.com/cheminfo/netcdfjs/blob/8546832ceaba6a5b919849283f4a02d27b8199bc/src/__tests__/data/agilent_hplc.cdf), MIT licence, see `LICENSE-netcdfjs`. SHA-256 `4140333a3e870136cf9f97bb7ddc97e489726a469405997475ba5f080b4fd739`. |
| `unicorn.zip` | A real result from an ÄKTA system, four of its twenty curves, cut out by `trim.py` from [iandonaldson/fictional-spoon-fplc-2-ids](https://github.com/iandonaldson/fictional-spoon-fplc-2-ids/blob/b05b7d6d2e28ee9a8829c6d08b8e9f2c766a6a3c/data/akta/sample.zip), MIT licence, see `LICENSE-instruments`. SHA-256 of the original `aa40452e8b3bf8e4b6bd3baedf421e21de21bc69ab41c45296ffd8cc19c1b554`. |
| `labsolutions.lcd` | A real Shimadzu LC run, its three traces and nothing else, cut out by `trim.py` from `multichannel_chrom.lcd` in [ethanbass/chromConverterExtraTests](https://github.com/ethanbass/chromConverterExtraTests/blob/main/inst/multichannel_chrom.lcd), MIT licence, see `LICENSE-instruments`. SHA-256 of the original `f54fd4008481b8f1146db674fec4c200a4a933ec35602a4a649b360c242f03a6`. |
| `chromeleon.cmbx` | Three injections, one of them empty, of the archive in [Particle size (DLS), surface charge (ELS), ... of oat and bovine milk](https://doi.org/10.25949/28560326.v1) by Tina Kayeye, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Changed: `trim.py` kept one signal of each and dropped the folder paths. SHA-256 of the original `7167d434a800ea58fda3b59f409d997d5ae959d6f9a181c6bb21799455450baa`. |
| `ezchrom.asc` | A real EZChrom text export, `05_25_BB.asc` in [PlethoraChutney/Appia](https://github.com/PlethoraChutney/Appia/blob/main/test-files/05_25_BB.asc), MIT licence, see `LICENSE-instruments`. SHA-256 `63217e4d76adb9f00f569d3139f803f69c9184c4e0d4d8ea3c60ea506596b8b0`. |
| `words.lzma2` | Invented words, packed with liblzma, to test our own unpacker. |
