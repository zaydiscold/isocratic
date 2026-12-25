# iso.matrix

Small dense real systems in Blood 0.0.22. GPL-3.0-or-later. No dependencies.

Use `iso.matrix.Matrix { rows: 2, cols: 2, data: [3.0, 1.0, 1.0, 3.0] }` or `iso.matrix.dense(m,n)`. All storage is row major. Callers size allocations and must check compatible shapes for dot, transpose and multiply. Solvers require nonempty finite matrices and return None on bad dimensions, numerical failure or exhausted active-set/Jacobi budgets.

* `qr(a)` gives thin Q and R. `least_squares(a,b)` uses unpivoted Householder QR and rejects small pivots. Use `svd(a)` for rank decisions. It gives U, s and V transpose, with min(m,n) singular values in descending order. Use a cutoff appropriate to the data. QR scales columns separately and normalizes each active reflector. Least squares scales projections per triangular row so it preserves the unweighted objective. SVD scales by the largest absolute entry. Extreme within-matrix dynamic range can underflow, and scaled column lengths below 1e-145 count as zero in SVD.
* `nnls(a,b)` minimizes squared residual under x >= 0. Columns and the right hand side are normalized separately. Gradient tolerances accumulate per column from the magnitudes in each observation row. Ratios beyond floating-point range can still be lost. A singular passive set can fail, and near dependence can make individual coefficients arbitrary. Check the fitted signal too.
* `levenberg_marquardt(initial,limit) { p => ... }` takes an Evaluation with residual (prediction minus observation) and its row-major Jacobian at p. Inspect converged and sum_squares. The stopping test uses a stable residual norm even where its final square rounds to zero. Supply well-scaled differentiable functions. A stationary point can be local. For accumulated normal equations, `damped_step(h,rhs,lambda)` uses diagonally equilibrated Cholesky with rhs = -J' r. This faster path squares conditioning. Use augmented QR in the full routine when possible.
* `cholesky(a)` reads the lower triangle of a symmetric positive definite matrix. Reuse the output with `solve_factor(l,b)`.

Run `blood test` here. From the repository root run `python tools/split/check_matrix.py` with NumPy and SciPy available. It adds reference cases to a temporary copy and runs release tests. Includes a condition number of 1e10, a duplicate column, wide and tall systems, and nonlinear regression.
