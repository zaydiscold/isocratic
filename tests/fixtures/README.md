# Test files

| File | Where it comes from |
|---|---|
| `seconds.cdf`, `minutes.cdf` | Simulated traces. `write.py` makes them with Unidata's netCDF library. |
| `spectra.uv` | Simulated spectra in the layout of an Agilent `.uv` file. `scripts/evenness.py write` makes it, and `judge` says what it should give. |
| `agilent_hplc.cdf` | A real Agilent HPLC run from the test data of [cheminfo/netcdfjs](https://github.com/cheminfo/netcdfjs/blob/8546832ceaba6a5b919849283f4a02d27b8199bc/src/__tests__/data/agilent_hplc.cdf), MIT licence, see `LICENSE-netcdfjs`. SHA-256 `4140333a3e870136cf9f97bb7ddc97e489726a469405997475ba5f080b4fd739`. |
| `unicorn.zip` | A real result from an ÄKTA system, four of its twenty curves, cut out by `trim.py` from [iandonaldson/fictional-spoon-fplc-2-ids](https://github.com/iandonaldson/fictional-spoon-fplc-2-ids/blob/b05b7d6d2e28ee9a8829c6d08b8e9f2c766a6a3c/data/akta/sample.zip), MIT licence, see `LICENSE-instruments`. SHA-256 of the original `aa40452e8b3bf8e4b6bd3baedf421e21de21bc69ab41c45296ffd8cc19c1b554`. |
| `labsolutions.lcd` | A real Shimadzu LC run, its three traces and nothing else, cut out by `trim.py` from `multichannel_chrom.lcd` in [ethanbass/chromConverterExtraTests](https://github.com/ethanbass/chromConverterExtraTests/blob/main/inst/multichannel_chrom.lcd), MIT licence, see `LICENSE-instruments`. SHA-256 of the original `f54fd4008481b8f1146db674fec4c200a4a933ec35602a4a649b360c242f03a6`. |
| `diodes.lcd` | Sixty diode array spectra of a real Shimadzu run and nothing else, cut out by `trim.py` from `shimadzu_tlm_sim.lcd`, by Alexander Wilson, MassIVE [MSV000095616](https://massive.ucsd.edu/ProteoSAFe/dataset.jsp?accession=MSV000095616), CC0, as kept in [ethanbass/chromConverterExtraTests](https://github.com/ethanbass/chromConverterExtraTests/blob/main/inst/shimadzu_tlm_sim.lcd). Changed: the number of spectra it states. SHA-256 of the original `f798b6a18b6a2171be3bf119029513b46c389450f223ada52aa0b3037fcb5f7c`. |
| `masslynx.zip` | Sixty diode array spectra of a real Waters MassLynx run, cut out by `trim.py` from the two files of `masslynx_test.Raw` in [Bayer-Group/MOCCA](https://github.com/Bayer-Group/MOCCA/tree/7e036e949644feb56a81ae86ab5c8625d65960a9/tests/test_data/masslynx_test.Raw), MIT licence, see `LICENSE-instruments`. Changed: where each spectrum starts, now that there are fewer. SHA-256 of the original `_FUNC001.DAT` `5fb2930399cc6a55bfde4043731b09072a9078bef5c151b6a043b1768018eef8`. |
| `chromeleon.cmbx` | Three injections, one of them empty, of the archive in [Particle size (DLS), surface charge (ELS), ... of oat and bovine milk](https://doi.org/10.25949/28560326.v1) by Tina Kayeye, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Changed: `trim.py` kept one signal of each and dropped the folder paths. SHA-256 of the original `7167d434a800ea58fda3b59f409d997d5ae959d6f9a181c6bb21799455450baa`. |
| `openlab.dx` | One trace of a real OpenLab run, cut out by `trim.py` from `MeOH1.dx` in [ethanbass/chromConverterExtraTests](https://github.com/ethanbass/chromConverterExtraTests/blob/main/inst/MeOH1.dx), CC0. SHA-256 of the original `49f981ff8b75fce37db0774d6cacacd63794b61f4d3f4106d22165437cdbb1d0`. |
| `ezchrom.asc` | A real EZChrom text export, `05_25_BB.asc` in [PlethoraChutney/Appia](https://github.com/PlethoraChutney/Appia/blob/main/test-files/05_25_BB.asc), MIT licence, see `LICENSE-instruments`. SHA-256 `63217e4d76adb9f00f569d3139f803f69c9184c4e0d4d8ea3c60ea506596b8b0`. |
| `chemstation/DAD1A.ch`, `chemstation/REPORT01.CSV` | One trace of a real ChemStation run and the peak table ChemStation wrote beside it, from [HaasCP/mocca_tutorial](https://github.com/HaasCP/mocca_tutorial/tree/main/notebooks/tutorial_data/2022-01-26_19-48-52_ba_1.D), MIT licence, see `LICENSE-instruments`. |
| `words.lzma2` | Random words, packed with liblzma, to test our own unpacker. |
| `thirty_lots.bin` | Simulated: 30 injections of a tablet extract with four planted faults, made for the design study of the page that puts runs side by side. 1201 points each, one every 0.02 min from 0, in hundredths of mAU. |
| `wasps.bin` | Ten real GC-FID runs of wasp surface wax (`PDOM_F_CO_002`, `006`, `012`, `PDOM_F_NY_013`, `014`, `015`, `017`, `021`, `PDOM_M_CO_023`, `PDOM_M_NY_024`) from [Zenodo 7378368](https://zenodo.org/records/7378368), CC0. 25 to 50 min, means of 16 points, divided by 4: 2344 points each, one every 0.0106667 min. 013 and 014 are failed injections. |

Both `.bin` files hold the difference to the point before (each run starts from 0), as
`(d << 1) ^ (d >> 63)`, seven bits to a byte, lowest first, the top bit set while more follow.

**Formats without a file here.** Clarity `.prm`, Excel, OpenChrom text, zips of run folders and the
unfinished Agilent run are built inside `readers.rs`, byte by byte, from simulated traces. The real ones
that the readers were checked on state no licence, or are too large, so they are not copied here. The
two unusual `.lcd` layouts are made there from `diodes.lcd`, by changing a few bytes.
