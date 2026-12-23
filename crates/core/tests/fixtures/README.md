# Test files

| File | Where it comes from |
|---|---|
| `seconds.cdf`, `minutes.cdf` | Invented traces. `write.py` makes them with Unidata's netCDF library. |
| `spectra.uv` | Invented spectra in the layout of an Agilent `.uv` file. `scripts/evenness.py write` makes it, and `judge` says what it should give. |
| `agilent_hplc.cdf` | A real Agilent HPLC run from the test data of [cheminfo/netcdfjs](https://github.com/cheminfo/netcdfjs/blob/8546832ceaba6a5b919849283f4a02d27b8199bc/src/__tests__/data/agilent_hplc.cdf), MIT licence, see `LICENSE-netcdfjs`. SHA-256 `4140333a3e870136cf9f97bb7ddc97e489726a469405997475ba5f080b4fd739`. |
