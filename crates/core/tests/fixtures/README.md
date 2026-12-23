# Test files

| File | Where it comes from |
|---|---|
| `seconds.cdf`, `minutes.cdf` | Invented traces. `write.py` makes them with Unidata's netCDF library. |
| `agilent_hplc.cdf` | A real Agilent HPLC run from the test data of [cheminfo/netcdfjs](https://github.com/cheminfo/netcdfjs/blob/8546832ceaba6a5b919849283f4a02d27b8199bc/src/__tests__/data/agilent_hplc.cdf), MIT licence, see `LICENSE-netcdfjs`. SHA-256 `4140333a3e870136cf9f97bb7ddc97e489726a469405997475ba5f080b4fd739`. |
| `thirty_lots.bin` | Invented: 30 injections of a tablet extract with four planted faults, made for the design study of the page that puts runs side by side. 1201 points each, one every 0.02 min from 0, in hundredths of mAU. |
| `wasps.bin` | Ten real GC-FID runs of wasp surface wax (`PDOM_F_CO_002`, `006`, `012`, `PDOM_F_NY_013`, `014`, `015`, `017`, `021`, `PDOM_M_CO_023`, `PDOM_M_NY_024`) from [Zenodo 7378368](https://zenodo.org/records/7378368), CC0. 25 to 50 min, means of 16 points, divided by 4: 2344 points each, one every 0.0106667 min. 013 and 014 are failed injections. |

Both `.bin` files hold the difference to the point before (each run starts from 0), as
`(d << 1) ^ (d >> 63)`, seven bits to a byte, lowest first, the top bit set while more follow.
