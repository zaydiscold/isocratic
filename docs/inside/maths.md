# iso.maths: the reference's maths, bit for bit

`engine/maths` is a port of the functions of the Rust crate libm 0.2.16 that Isocratic 1.0 calls: `exp`, `log`, `log10`, `exp10`, `pow`, `sin`, `cos`, `acos`, `erfc`, `hypot`, and `powi` as Rust works it out. `scalbn` is public too, because the others need it.

## What libm really runs on Mac arm64

Found by reading `src/math/arch/mod.rs` and `aarch64.rs` of the crate, built with its default feature `arch`:

- Only `sqrt`, `rint` and `fma` have an arm64 version there (one instruction each: `fsqrt`, `frintn`, `fmadd`).
- Of our functions only `pow`, `acos` and `hypot` reach one of them, and only `sqrt`. A square root is rounded correctly by every processor and by Blood's `x.sqrt()`, so the result is the same.
- Nothing we port calls libm's `fma` or `rint`. Everything else is the generic code, which is what was ported: `floor` and `fabs` are exact whatever makes them.
- `rem_pio2_large` picks its table of 2/pi by pointer width. A 64-bit build takes the long one (690 words), so we do. The short one is its first 66 words.
- `powi` is not in libm. Rust calls `__powidf2`, which squares and multiplies one step at a time. Ported as that loop, and proven against Rust's own `powi` with the power read at run time.

Constants are not typed by hand: `tools/libm_consts.py` reads them out of the crate's source and writes `engine/maths/consts.blood` with every double as its bits.

## Proof

`sh tools/prove_maths.sh` builds the Rust side (`tools/reference`, pinned to libm 0.2.16) and the Blood side (`apps/check`), gives both the same file of inputs, and compares the raw result bits. NaN counts with its sign and payload. 24 December 2026, Blood 0.0.22, Mac arm64:

| Function | Inputs | Different |
|---|---:|---:|
| exp, log, log10, exp10, acos, erfc | 5,009,090 each | 0 |
| sin, cos | 5,269,090 each | 0 |
| pow, hypot | 5,001,764 pairs each | 0 |
| powi | 5,008,400 pairs | 0 |

The inputs: 1.5 million random bit patterns, 1.5 million spread over the range that matters for the function, 1 million of every size from the smallest subnormal to the largest, half a million of everyday size, and edges: zeros, infinities, four kinds of NaN, subnormals, and a few values each side of every one of the 41 high words the routines branch on. For sine and cosine also 360,000 values at and beside whole quarter turns and 400,000 far out, up to 2^1023. For `pow`: negative bases with whole and broken powers, bases one step from 1 with huge powers, and overflow and underflow on both sides.

The whole run takes 26 seconds.

## No fused multiply-add

`objdump -d bin/check | grep -cE 'f(n)?m(add|sub)|fmla|fmls'` gives 0, against 747 plain multiplications and additions. Blood 0.0.22 does not fuse `a * b + c` by itself on arm64. Keep it that way: never call `std.f64.fma` or the `std.simd` fused forms in a ported part.

## Rust's own float operations in Blood

The same script checks what 1.0 uses from Rust's standard library against Blood's, 5 million inputs each, all with 0 different: `sqrt`, `round` (halves away from zero), `floor`, `ceil`, `trunc`, `fract`, `abs`, `signum`, and the casts `as i64`, `as usize` and `as i32` against `to_i64()`, `to_u64()` and `to_i32()` (both stop at the type's limits, NaN gives 0).

`std.f64.max(a, b)` and `min` give the same as Rust's `a.max(b)` for every pair but two NaNs. Use `iso.maths.max` and `iso.maths.min`, which also give Rust's answer there (the first NaN, with its first fraction bit set).

## Order: max, min, clamp and sorted lists

`engine/maths/order.blood` has what Rust's standard library does with numbers in order. 1.0 calls `.max(` 274 times, `.min(` 183 times and `.clamp(` 45 times, so these are worth having exact.

| Blood | Rust |
|---|---|
| `iso.maths.max(a, b)`, `min(a, b)` | `a.max(b)`, `a.min(b)` |
| `iso.maths.clamp(x, low, high)` | `x.clamp(low, high)` |
| `iso.maths.first_above(xs, x)` | `xs.partition_point(\|v\| *v <= x)` |
| `iso.maths.first_not_below(xs, x)` | `xs.partition_point(\|v\| *v < x)` |
| `iso.maths.total_cmp(a, b)` | `a.total_cmp(&b)` |
| `iso.maths.sum(xs)` | `xs.iter().sum::<f64>()`, which starts from -0.0, so an empty list sums to -0.0 |

`sh tools/prove_order.sh`: 2,000,000 lists and numbers (NaNs of both kinds, infinities, lists that are not sorted after all), 0 different for each of the seven. The search takes the same steps as Rust 1.100's, so a list that is not quite sorted gives the same answer.

## The native tail fit, 25 December 2026

Four expressions in [the 1.0.0 integration code](https://github.com/zaydiscold/isocratic/blob/v1.0.0/crates/core/src/integrate.rs) use the host's exp, ln and powf. One exponential appears in both the test of how well the fitted background follows the surrounding trace and the final integration. The portable code above reproduces the browser. Rounding the exponential differently can change which fitted curve passes, so the impact can be larger than a last digit.

The Mac command briefly supplied the system functions to process and demo only. That made native process agree with the release, but the same file could then give different answers in peaks, explain, the tool server and the browser. All commands now use the portable fit. The desktop comparison reports every changed number and rejects a relative gap above 1e-11. The web comparison still requires identical process bytes.

The [December 24 release](https://github.com/zaydiscold/isocratic/releases/tag/v1.0.0) and a local native build both returned the same complete 1,000-run JSON (SHA-256 33576b594a4b30306749dcb9ba08b03dc6dc96ec658d175bc754b7f825788dd3). Before the change, Blood returned 9753a4dcc58091f49f0e64df44bc06efc0ebd6add8c08fc551201081129f394e. It differed on 45 runs, on all 45 when processed in reverse order as a separate project, and on 34 when processed individually. A method estimates a shared width from the runs, so a single file may use a different width. Calling the Blood standard library's own elementary functions still gave differences. Using the Mac functions gave zero in the original batch, reversed group and individual checks.

