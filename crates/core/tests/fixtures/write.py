"""Write the small AIA/ANDI test files with Unidata's own netCDF library (pip install netCDF4),
so our reader is tested against the format's owners and not against itself."""
from math import exp
from pathlib import Path

from netCDF4 import Dataset

HERE = Path(__file__).parent
TRACE = [1000 + 50000 * exp(-0.5 * ((i * 0.5 - 300) / 6) ** 2) for i in range(1200)]

# Seconds, as the standard asks, with the exporting program's own peak table.
with Dataset(HERE / "seconds.cdf", "w", format="NETCDF3_CLASSIC") as f:
    f.sample_name = "Invented peak"
    f.retention_unit = "seconds"
    f.detector_unit = "uV"
    for name, size in (("point_number", 1200), ("peak_number", 1), ("_2_byte_string", 2)):
        f.createDimension(name, size)
    f.createVariable("actual_delay_time", "f4", ())[...] = 0
    f.createVariable("actual_sampling_interval", "f4", ())[...] = 0.5
    f.createVariable("ordinate_values", "f4", ("point_number",))[:] = TRACE
    for name, value in (("peak_retention_time", 300), ("peak_area", 752000), ("peak_height", 50000)):
        f.createVariable(name, "f4", ("peak_number",))[:] = [value]
    for name in ("peak_start_detection_code", "peak_stop_detection_code"):
        f.createVariable(name, "S1", ("peak_number", "_2_byte_string"))[0, :] = [b"B", b"\0"]

# The same trace, but each value names its own unit, and the points sit on the growing dimension
# beside a second growing value, so the records are interleaved. 64-bit offsets.
with Dataset(HERE / "minutes.cdf", "w", format="NETCDF3_64BIT_OFFSET") as f:
    f.createDimension("point_number", None)
    for name, value in (("actual_delay_time", 0), ("actual_sampling_interval", 0.5 / 60)):
        v = f.createVariable(name, "f8", ())
        v.units = "Minutes"
        v[...] = value
    y = f.createVariable("ordinate_values", "f8", ("point_number",))
    y.units = "uV"
    y[:] = TRACE
    f.createVariable("point_flag", "i2", ("point_number",))[:] = [7] * 1200

for name in ("seconds.cdf", "minutes.cdf"):
    with Dataset(HERE / name) as f:
        got = f["ordinate_values"][:]
        assert len(got) == 1200 and all(abs(a - b) < 0.01 for a, b in zip(got, TRACE)), name
