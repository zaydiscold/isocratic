"""Independent reference numbers. Run with Python, NumPy and SciPy. Sources in docs/inside/studies.md."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile

import numpy as np
from scipy import integrate, stats


def qualify():
    t = np.arange(601) / 200
    peak = np.maximum(1 - 2 * abs(t - 1.5), 0)
    main, sample, a, b = integrate.trapezoid(
        np.outer([30, 15, 12, 18], peak), x=60*t, axis=1)
    ratio = sample / main
    expected = np.mean([a/main, b/main])
    print("Qualify", main, sample, ratio, expected, expected*np.array([.95, 1.05]))


def precision(groups):
    flat = np.concatenate(groups)
    size = np.array(list(map(len, groups)))
    n, k = len(flat), len(groups)
    nw = (n - size @ size / n) / (k - 1)
    within = sum(np.var(g)*len(g) for g in groups) / (n-k)
    between = stats.f_oneway(*groups).statistic * within
    raw = (between-within)/nw
    total = within + max(0, raw)
    df = total**2 / ((between/nw)**2/(k-1) + (within*(1-1/nw))**2/(n-k)) if raw > 0 else n-k
    def ci(v, d):
        return np.sqrt(d*v / stats.chi2.ppf([.975, .025], d))
    return dict(mean=flat.mean(), effective_size=nw, ms_within=within, ms_between=between,
                between_variance_raw=raw, repeat_sd=np.sqrt(within), intermediate_sd=np.sqrt(total),
                repeat_rsd=100*np.sqrt(within)/flat.mean(), intermediate_rsd=100*np.sqrt(total)/flat.mean(),
                repeat_sd_ci95=ci(within, n-k), intermediate_sd_ci95_approx=ci(total, df),
                intermediate_df=df)


def validation(levels, blanks=None):
    x, y = np.asarray([(r["amount"], y) for r in levels for y in r["responses"]]).T
    b, a, r, *_ = stats.linregress(x, y)
    resid = y - (a+b*x)
    pure = sum(np.var(row["responses"])*len(row["responses"]) for row in levels)
    lack = resid @ resid - pure
    df1, df2 = len(levels)-2, len(y)-len(levels)
    f = (lack/df1)/(pure/df2)
    sigma = np.std(blanks, ddof=1) if blanks is not None else np.std(resid, ddof=2)
    rows = []
    for row in levels:
        if "found" in row:
            v = 100*np.array(row["found"])/row["amount"]
            ci = stats.t.interval(.95, len(v)-1, loc=v.mean(), scale=stats.sem(v))
            rows.append(dict(amount=row["amount"], precision=precision(row["groups"]),
                             accuracy=dict(mean_percent=v.mean(), ci95=ci, recoveries=v)))
    return dict(levels=rows, studied_range=[min(r['amount'] for r in rows), max(r['amount'] for r in rows)],
                linearity=dict(slope=b, intercept=a, r2=r*r, residuals=resid, ss_pure=pure, ss_lack=lack,
                               f=f, p=stats.f.sf(f, df1, df2), sigma=sigma, dl=3.3*sigma/b, ql=10*sigma/b))


LEVELS = [
    dict(amount=10, responses=[21,22], found=[9,10,11], groups=[[9,11],[10,12,11],[13,12,14,13]]),
    dict(amount=20, responses=[39,42]),
    dict(amount=30, responses=[59,60,61], found=[29,30,31], groups=[[29,31],[28,32],[29,31]]),
    dict(amount=40, responses=[83,81]),
    dict(amount=50, responses=[100,101], found=[49,50,51], groups=[[48,49],[50,51],[52,53]])
]


PAIRS = [[7,7.9],[8.3,8.2],[10.5,9.6],[9,9],[5.1,6.5],[8.2,7.3],[10.2,10.2],[10.3,10.6]]


def comparison(pairs, ratio=2, margin=1):
    x, y = np.array(pairs).T
    n = len(x)
    d = y-x
    bias, sd = d.mean(), d.std(ddof=1)
    t = stats.t.ppf(.975, n-1)
    se = stats.sem(d)
    width = t*sd*np.sqrt(1/n + 1.96**2/(2*(n-1)))
    def interval(v, w):
        return [v-w, v+w]
    low, high = bias-1.96*sd, bias+1.96*sd
    # Orthogonal regression in equal-error coordinates.
    _, _, vt = np.linalg.svd(np.column_stack([x-x.mean(), (y-y.mean())/np.sqrt(ratio)]), full_matrices=False)
    b = np.sqrt(ratio)*vt[0, 1]/vt[0, 0]
    lower = stats.ttest_1samp(d, -margin, alternative="greater")
    upper = stats.ttest_1samp(d, margin, alternative="less")
    return dict(bland_altman=dict(bias=bias, sd=sd, bias_ci95=interval(bias,t*se), low=low, high=high,
                                  low_ci95=interval(low,width), high_ci95=interval(high,width)),
                deming=dict(slope=b, intercept=y.mean()-b*x.mean()),
                tost=dict(p_lower=lower.pvalue, p_upper=upper.pvalue, t_lower=lower.statistic,
                          t_upper=upper.statistic, ci90=interval(bias,stats.t.ppf(.95,n-1)*se)))


FLOW = [49.6,47.6,49.9,51.3,47.8,51.2,52.6,52.4,53.6,52.1]
GROUPS = [[9,11,13],[8,10,13],[9,10,11],[9,12,14]]


def chart(baseline):
    a = np.array(baseline)
    center = a.mean()
    if a.ndim == 1:
        mr = np.abs(np.diff(a)).mean()
        sigma = mr / 1.128
        print("Moving range", mr, 3.267*mr)
    else:
        n = a.shape[1]
        c4 = stats.chi.mean(n-1)/np.sqrt(n-1)
        sigma = a.std(axis=1, ddof=1).mean()/c4/np.sqrt(n)
    return center, sigma, center + np.arange(-3,4)*sigma


def verify(actual, expected):
    if isinstance(expected, dict):
        return sum(verify(actual[k], v) for k, v in expected.items())
    if isinstance(expected, list) and expected and isinstance(expected[0], dict):
        return sum(verify(a, b) for a, b in zip(actual, expected, strict=True))
    np.testing.assert_allclose(actual, expected, rtol=1e-8, atol=1e-8, equal_nan=False)
    return np.size(expected)


def check():
    rng = np.random.default_rng(4388)
    requests, expected = [], []

    def add(op, params, reference):
        requests.append(dict(op=op, params=params))
        expected.append(reference)

    for run in range(30):
        levels = []
        for i in range(5+run % 6):
            x = 10*(i+1)
            groups = [rng.normal(x+rng.normal(), 1, size=rng.integers(2, 10)).tolist()
                      for _ in range(2+i % 5)]
            levels.append(dict(amount=x, found=rng.normal(x, 1, size=5).tolist(), groups=groups,
                               responses=rng.normal(3*x+1, 2, size=2+i % 5).tolist()))
        rng.shuffle(levels)
        add("validation", dict(levels=levels), validation(levels))
        x = np.arange(1, 21)
        y = x*rng.uniform(.7, 1.3)+rng.normal(size=x.size)
        pairs = rng.permutation(np.column_stack([x, y])).tolist()
        ratio = 10**rng.uniform(-2, 2)
        add("compare_methods", dict(pairs=pairs, variance_y_over_x=ratio, margin=1),
            comparison(pairs, ratio))
        baseline = rng.normal(10, 1, size=(10, 2+run)).tolist()
        center, sigma, bands = chart(baseline)
        add("trends", dict(chart="xbar", baseline=baseline, results=baseline[:2]),
            dict(limits=dict(center=center, sigma=sigma, three_sigma=bands[[0,6]])))

    with tempfile.TemporaryDirectory(dir='target') as root:
        source, dest = Path(root)/'requests', Path(root)/'answers'
        source.write_text(''.join(json.dumps(r)+'\n' for r in requests))
        subprocess.run(['bin/ask', source, dest], check=True, timeout=60)
        replies = [json.loads(row) for row in dest.read_text().splitlines()]
        count = 0
        for i, (result, want) in enumerate(zip(replies, expected, strict=True)):
            assert 'ok' in result, (i, result)
            count += verify(result['ok'], want)
        print(f"{len(replies)} calls, {count} numbers agree with SciPy and NumPy at 1e-8.")


if __name__ == "__main__":
    if '--check' in sys.argv:
        check()
    else:
        qualify()
        print(validation(LEVELS))
        print(comparison(PAIRS))
        print(chart(FLOW))
        print(chart(GROUPS))
