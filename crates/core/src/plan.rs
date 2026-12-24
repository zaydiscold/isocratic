//! Plans the next gradient from two or more scouting runs of one mixture.
//!
//! Two runs with different gradients say how strongly the solvent moves each compound. From that
//! follows when it would leave under any other gradient. Two models of retention are fitted, one
//! straight and one bent, and a condition only counts as safe when both agree and small slips
//! around it do no harm. The formulas and their tests are in docs/plan.md.
use crate::engine::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Standard deviations in the width at half height.
const HALF: f64 = 2.354_820_045;
/// The bend of the second model, the middle of what is usual for small molecules.
const BENT: f64 = 1.3;
/// Fitted here, at 35% of the strong solvent. At 0% it would be a guess far outside the runs.
const HERE: f64 = 0.35;
/// How far beyond the gradients that were run a plan may go, in steepness.
const BEYOND: f64 = 1.5;
/// Without any measured width.
const PLATES: f64 = 10_000.0;
/// Times further than this from both models were probably matched wrongly.
const OFF: f64 = 0.02;
const MOST: usize = 200;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    /// When something that is not held at all comes out.
    pub dead_min: Option<f64>,
    /// How long a change at the pump takes to reach the column. Dwell volume divided by flow.
    pub dwell_min: Option<f64>,
    /// The resolution every pair should have.
    #[serde(default = "goal")]
    pub goal: f64,
    #[serde(default)]
    pub runs: Vec<Scout>,
    #[serde(default)]
    pub compounds: Vec<Seen>,
    /// The gradient to look at closely.
    #[serde(default, rename = "try", skip_serializing_if = "Option::is_none")]
    pub attempt: Option<Vec<[f64; 2]>>,
}
fn goal() -> f64 {
    1.5
}

/// A gradient that was run: pairs of minutes and percent of the strong solvent, as set at the pump.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scout {
    pub name: String,
    /// Fingerprint of the file it comes from, so that its peaks can be found again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    pub program: Vec<[f64; 2]>,
}

/// Where one compound came out in each of the runs, in their order.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Seen {
    pub name: String,
    pub at_min: Vec<Option<f64>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub width_half_min: Vec<Option<f64>>,
}

/// The gradients to compare: every length with every start, up to one end. What is left out follows
/// from the runs.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Field {
    minutes: Option<[f64; 2]>,
    start: Option<[f64; 2]>,
    end: Option<f64>,
    #[serde(default = "columns")]
    columns: usize,
    #[serde(default = "rows")]
    rows: usize,
}
fn columns() -> usize {
    31
}
fn rows() -> usize {
    15
}

pub fn call(_: &mut Engine, op: &str, params: &Value, _: &[u8]) -> Option<Result<Value, String>> {
    match op {
        "plan" => Some(plan(params)),
        "plan_match" => Some(matched(params)),
        "plan_demo" => Some(demo(params)),
        _ => None,
    }
}

// Retention ------------------------------------------------------------------

/// How a compound is held: ln k = ln kw + 2 ln(1 + bend f) - steep f / (1 + bend f), where f is the
/// part of strong solvent (Neue and Kuss). Without a bend that is a straight line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hold {
    pub ln_kw: f64,
    pub steep: f64,
    pub bend: f64,
}

impl Hold {
    fn from_here(ln_k: f64, steep: f64, bend: f64) -> Hold {
        Hold { ln_kw: ln_k + steep * HERE / (1.0 + bend * HERE) - 2.0 * (1.0 + bend * HERE).ln(), steep, bend }
    }
    fn x(&self, f: f64) -> f64 {
        self.steep * f / (1.0 + self.bend * f)
    }
    pub fn k(&self, f: f64) -> f64 {
        (self.ln_kw + 2.0 * (1.0 + self.bend * f).ln() - self.x(f)).exp()
    }
    /// How fast ln k falls with the part of strong solvent.
    fn slope(&self, f: f64) -> f64 {
        self.steep / (1.0 + self.bend * f).powi(2) - 2.0 * self.bend / (1.0 + self.bend * f)
    }
}

/// Where a compound leaves: the time, the solvent then, and the ramp it rides on.
#[derive(Clone, Copy, Debug)]
pub struct Exit {
    pub at: f64,
    pub part: f64,
    /// Rise of the solvent per minute at that point, and the solvent where that ramp began.
    ramp: Option<(f64, f64)>,
}

/// Solves the gradient equation exactly, stretch by stretch: the time spent, divided by k, adds up
/// to the dead time. `program` holds minutes and parts of one.
pub fn leaves(program: &[[f64; 2]], dead: f64, dwell: f64, h: &Hold) -> Option<Exit> {
    let (first, last) = (program.first()?, program.last()?);
    let mut need = dead;
    let before = [[f64::MIN, first[1]], [first[0], first[1]]];
    let after = [[last[0], last[1]], [f64::MAX, last[1]]];
    for w in std::iter::once(&before[..]).chain(program.windows(2)).chain(std::iter::once(&after[..])) {
        let (a, b) = (if w[0][0] == f64::MIN { 0.0 } else { w[0][0] + dwell }, if w[1][0] == f64::MAX { f64::INFINITY } else { w[1][0] + dwell });
        let (p, q) = (w[0][1], w[1][1]);
        if b <= a {
            continue;
        }
        let got = if (q - p).abs() < 1e-12 {
            let k = h.k(p);
            if need * k <= b - a {
                return Some(Exit { at: a + need * k + dead, part: p, ramp: None }).filter(|e| e.at.is_finite());
            }
            (b - a) / k
        } else {
            let rise = (q - p) / (b - a);
            let c = (-h.ln_kw).exp() / (h.steep * rise);
            let got = c * (h.x(q).exp() - h.x(p).exp());
            if got >= need {
                let u = (h.x(p).exp() + need / c).ln() / h.steep;
                let part = u / (1.0 - h.bend * u);
                return Some(Exit { at: a + (part - p) / rise + dead, part, ramp: Some((rise, p)) }).filter(|e| e.at.is_finite());
            }
            got
        };
        need -= got;
    }
    None
}

/// Standard deviation of the band in minutes, for a column of so many plates. A rising solvent
/// pushes the tail of a band forward, which makes it narrower (Poppe's band compression).
pub fn sigma(e: &Exit, dead: f64, plates: f64, h: &Hold) -> f64 {
    let squeeze = e.ramp.filter(|r| r.0 > 0.0).map_or(1.0, |(rise, from)| {
        let k0 = h.k(from);
        let p = (h.slope(e.part) * rise * dead * k0 / (1.0 + k0)).max(0.0);
        (1.0 + p + p * p / 3.0).sqrt() / (1.0 + p)
    });
    squeeze * dead * (1.0 + h.k(e.part)) / plates.sqrt()
}

/// The model that comes closest to the times that were seen, by Levenberg and Marquardt.
fn fitted(runs: &[(&[[f64; 2]], f64)], dead: f64, dwell: f64, bend: f64) -> Option<(Hold, f64)> {
    let miss = |x: [f64; 2]| -> Option<Vec<f64>> {
        let h = Hold::from_here(x[0], x[1].exp(), bend);
        runs.iter().map(|(p, t)| Some((leaves(p, dead, dwell, &h)?.at - t) / t)).collect()
    };
    let cost = |r: &[f64]| r.iter().map(|v| v * v).sum::<f64>();
    let mut best: Option<([f64; 2], f64)> = None;
    for ln_k in [-2.0, 0.0, 2.0, 4.0] {
        for steep in [6.0f64, 14.0, 30.0] {
            let mut x = [ln_k, (steep * (1.0 + 0.6 * bend)).ln()];
            let Some(mut r) = miss(x) else { continue };
            let mut damp = 1e-2;
            for _ in 0..60 {
                let mut slope = [vec![], vec![]];
                for k in 0..2 {
                    let mut y = x;
                    y[k] += 1e-6;
                    let Some(s) = miss(y) else { break };
                    slope[k] = s.iter().zip(&r).map(|(a, b)| (a - b) / 1e-6).collect();
                }
                if slope[1].len() != r.len() || slope[0].len() != r.len() {
                    break;
                }
                let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
                let (a, b, c) = (dot(&slope[0], &slope[0]), dot(&slope[0], &slope[1]), dot(&slope[1], &slope[1]));
                let (g, h) = (dot(&slope[0], &r), dot(&slope[1], &r));
                let (a, c) = (a * (1.0 + damp) + 1e-15, c * (1.0 + damp) + 1e-15);
                let det = a * c - b * b;
                let step = [(b * h - c * g) / det, (b * g - a * h) / det];
                let next = [(x[0] + step[0].clamp(-2.0, 2.0)).clamp(-15.0, 25.0), (x[1] + step[1].clamp(-0.7, 0.7)).clamp(0.0, 5.0)];
                match miss(next).filter(|n| cost(n) < cost(&r)) {
                    Some(n) => {
                        let gain = cost(&r) - cost(&n);
                        (x, r, damp) = (next, n, (damp * 0.2).max(1e-12));
                        if gain < 1e-24 {
                            break;
                        }
                    }
                    None if damp > 1e8 => break,
                    None => damp *= 8.0,
                }
            }
            if best.is_none_or(|b| cost(&r) < b.1) {
                best = Some((x, cost(&r)));
            }
        }
    }
    let (x, _) = best?;
    let worst = miss(x)?.iter().fold(0.0f64, |m, v| m.max(v.abs()));
    Some((Hold::from_here(x[0], x[1].exp(), bend), worst))
}

// The plan -------------------------------------------------------------------

struct Known {
    name: String,
    /// The straight model, then the bent one.
    holds: [Hold; 2],
    plates: f64,
}

struct Seen2 {
    at: f64,
    sigma: f64,
    who: usize,
}

fn predicted(all: &[Known], model: usize, program: &[[f64; 2]], dead: f64, dwell: f64) -> Option<Vec<Seen2>> {
    let mut v = all.iter().enumerate().map(|(who, c)| {
        let h = &c.holds[model];
        let e = leaves(program, dead, dwell, h)?;
        Some(Seen2 { at: e.at, sigma: sigma(&e, dead, c.plates, h), who })
    }).collect::<Option<Vec<_>>>()?;
    v.sort_by(|a, b| a.at.total_cmp(&b.at));
    Some(v)
}

/// The pair that is hardest to part: resolution and who.
fn worst(v: &[Seen2]) -> Option<(f64, usize, usize)> {
    v.windows(2).map(|w| ((w[1].at - w[0].at) / (2.0 * (w[0].sigma + w[1].sigma)), w[0].who, w[1].who)).min_by(|a, b| a.0.total_cmp(&b.0))
}

fn parts(program: &[[f64; 2]]) -> Vec<[f64; 2]> {
    program.iter().map(|p| [p[0], p[1] / 100.0]).collect()
}

fn sound(program: &[[f64; 2]], whose: &str) -> Result<(), String> {
    if program.is_empty() || program.len() > 50 {
        return Err(format!("{whose} needs a gradient: pairs of minutes and percent"));
    }
    if program.iter().any(|p| !(0.0..=10_000.0).contains(&p[0]) || !(0.0..=100.0).contains(&p[1])) || program.windows(2).any(|w| w[1][0] < w[0][0]) {
        return Err(format!("{whose}: minutes must go up from 0, and percent lie between 0 and 100"));
    }
    if program.windows(2).any(|w| w[1][0] == w[0][0] && w[1][1] != w[0][1]) {
        return Err(format!("{whose}: a sudden step needs a moment, such as 0.01 min"));
    }
    Ok(())
}

/// The steepest rise of a gradient, in percent per minute.
fn rise(program: &[[f64; 2]]) -> f64 {
    program.windows(2).filter(|w| w[1][0] > w[0][0]).map(|w| (w[1][1] - w[0][1]) / (w[1][0] - w[0][0])).fold(0.0, f64::max)
}

/// Until when a gradient stays at its first mixture.
fn still(program: &[[f64; 2]]) -> f64 {
    program.iter().take_while(|p| p[1] == program[0][1]).last().map_or(0.0, |p| p[0])
}

/// A gradient of so many minutes between two mixtures. What is still held then leaves at the end mixture.
fn ramp(minutes: f64, start: f64, end: f64) -> Vec<[f64; 2]> {
    vec![[0.0, start], [minutes, end]]
}

fn plan(params: &Value) -> Result<Value, String> {
    let read = |k: &str| params.get(k).cloned().unwrap_or(Value::Null);
    let p: Plan = serde_json::from_value(read("plan")).map_err(|e| format!("the plan: {e}"))?;
    let field: Option<Field> = serde_json::from_value(read("map")).map_err(|e| format!("the map: {e}"))?;
    let dead = p.dead_min.filter(|v| *v > 0.0 && *v < 1000.0).ok_or("Give the dead time, when something that is not held comes out")?;
    let dwell = p.dwell_min.filter(|v| (0.0..1000.0).contains(v)).ok_or("Give the dwell time: how long a change at the pump takes to reach the column. It is the dwell volume divided by the flow. A wrong one shifts every prediction, so it is not guessed")?;
    if !(p.goal > 0.0 && p.goal < 100.0) {
        return Err("The resolution to reach must be above 0".into());
    }
    if p.runs.len() < 2 || p.runs.len() > 20 {
        return Err("A plan needs from 2 to 20 runs with different gradients".into());
    }
    if p.compounds.len() < 2 || p.compounds.len() > MOST {
        return Err(format!("A plan needs from 2 to {MOST} compounds"));
    }
    for r in &p.runs {
        sound(&r.program, &r.name)?;
    }
    let steeps: Vec<f64> = p.runs.iter().map(|r| rise(&r.program)).collect();
    let (gentle, steepest) = steeps.iter().fold((f64::MAX, 0.0f64), |(a, b), v| (a.min(*v), b.max(*v)));
    let programs: Vec<Vec<[f64; 2]>> = p.runs.iter().map(|r| parts(&r.program)).collect();
    if programs.iter().skip(1).all(|q| *q == programs[0]) {
        return Err("All runs have the same gradient, so they do not say what another one would do".into());
    }
    let mut notes: Vec<String> = vec![];
    if steepest < 2.0 * gentle && p.runs.iter().all(|r| r.program[0][1] == p.runs[0].program[0][1]) {
        notes.push("The gradients are much alike. Runs of which one is about three times as long as the other tell more".into());
    }
    if p.runs.len() == 2 {
        notes.push("With two runs, a peak matched to the wrong compound cannot be noticed. A third run would show it".into());
    }

    let mut known: Vec<Known> = vec![];
    let mut said: Vec<Value> = vec![];
    let mut own: Vec<Option<f64>> = vec![];
    let mut far = [0.0f64; 2];
    for c in &p.compounds {
        if c.at_min.len() != p.runs.len() || !(c.width_half_min.is_empty() || c.width_half_min.len() == p.runs.len()) {
            return Err(format!("{} needs one time for every run, or null where it was not seen", c.name));
        }
        let seen: Vec<(&[[f64; 2]], f64)> = programs.iter().zip(&c.at_min).filter_map(|(q, t)| Some((&q[..], (*t)?))).collect();
        let problem = if seen.iter().any(|s| !s.1.is_finite() || s.1 <= dead) {
            Some("comes out at or before the dead time, so nothing holds it")
        } else if seen.len() < 2 || seen.iter().skip(1).all(|s| s.0 == seen[0].0) {
            Some("was seen under fewer than two different gradients")
        } else if seen.iter().all(|(q, t)| t - dead <= still(q) + dwell && q[0][1] == seen[0].0[0][1]) {
            Some("leaves before any gradient reaches it, so its answer to one is not known")
        } else {
            None
        };
        let fits = if problem.is_none() { [0.0, BENT].map(|b| fitted(&seen, dead, dwell, b)) } else { [None, None] };
        let ([Some((straight, a)), Some((bent, b))], None) = (fits, problem) else {
            said.push(json!({ "name": c.name, "problem": problem.unwrap_or("does not follow either model") }));
            continue;
        };
        let holds = [straight, bent];
        // Plates from the widths that were measured, as the straight model sees them.
        let mut n: Vec<f64> = programs.iter().zip(&c.at_min).zip(&c.width_half_min).filter_map(|((q, t), w)| {
            let (_, w) = ((*t)?, w.filter(|w| *w > 0.0)?);
            Some((sigma(&leaves(q, dead, dwell, &straight)?, dead, 1.0, &straight) * HALF / w).powi(2))
        }).collect();
        n.sort_by(f64::total_cmp);
        own.push((!n.is_empty()).then(|| n[n.len() / 2]));
        let off = a.min(b);
        if seen.len() > 2 { far = [far[0] + a * a, far[1] + b * b] }
        let mut remarks: Vec<String> = vec![];
        if off > OFF {
            remarks.push(format!("Neither model fits its times: at best {:.1}% off. Probably one of its peaks belongs to another compound", 100.0 * off));
        }
        if !(2.0..=80.0).contains(&straight.slope(HERE)) {
            remarks.push("Its answer to the solvent is very unusual. Check that the same peak was chosen in each run".into());
        }
        said.push(json!({ "name": c.name, "ln_k_at_35": straight.k(HERE).ln(), "steepness": straight.steep, "off_percent": 100.0 * off, "runs": seen.len(), "notes": remarks }));
        known.push(Known { name: c.name.clone(), holds, plates: PLATES });
    }
    let mut all: Vec<f64> = own.iter().flatten().copied().collect();
    all.sort_by(f64::total_cmp);
    let usual = all.get(all.len() / 2).copied();
    known.iter_mut().zip(&own).for_each(|(k, n)| k.plates = n.or(usual).unwrap_or(PLATES).clamp(100.0, 1e7));
    if usual.is_none() {
        notes.push(format!("No peak widths were given, so a column of {PLATES} plates is assumed. Every resolution here rests on that"));
    }
    let left: Vec<&str> = said.iter().filter(|s| s["problem"].is_string()).filter_map(|s| s["name"].as_str()).collect();
    if !left.is_empty() {
        notes.push(format!("Not in the plan: {}. It may come out on top of another peak", left.join(", ")));
    }
    if known.len() < 2 {
        return Err(format!("Fewer than two compounds can be predicted. {}", said.iter().filter_map(|s| Some(format!("{} {}", s["name"].as_str()?, s["problem"].as_str()?))).collect::<Vec<_>>().join(". ")));
    }
    let doubtful = said.iter().any(|s| s["notes"].as_array().is_some_and(|n| !n.is_empty()));

    // The times shown come from the model that fits better. Two runs fit both exactly, and the bent one
    // is closer to most mixtures.
    let lead = if far[0] < far[1] { 0 } else { 1 };
    let inside = |program: &[[f64; 2]]| {
        let r = rise(program);
        r <= steepest * BEYOND && r >= gentle / BEYOND
    };
    let look = |program: &[[f64; 2]]| -> Option<Value> {
        let q = parts(program);
        let [a, b] = [lead, 1 - lead].map(|m| predicted(&known, m, &q, dead, dwell));
        let (a, b) = (a?, b?);
        let (wa, wb) = (worst(&a)?, worst(&b)?);
        let low = if wa.0 <= wb.0 { wa } else { wb };
        let other = |who: usize| b.iter().find(|x| x.who == who).map(|x| x.at);
        Some(json!({
            "program": program, "resolution": low.0, "other_model_resolution": wa.0.max(wb.0), "pair": [known[low.1].name, known[low.2].name], "inside": inside(program),
            "last_min": a.last()?.at.max(b.last()?.at),
            "peaks": a.iter().map(|x| json!({ "name": known[x.who].name, "at_min": x.at, "other_model_min": other(x.who), "width_half_min": x.sigma * HALF })).collect::<Vec<_>>(),
        }))
    };

    let mut out = json!({ "compounds": said, "goal": p.goal, "model": if lead == 0 { "straight" } else { "bent" }, "doubtful": doubtful });
    if let Some(t) = &p.attempt {
        sound(t, "The gradient to try")?;
        out["try"] = look(t).ok_or("Something would not come out at all under this gradient")?;
        if !inside(t) {
            notes.push("This gradient is much steeper or gentler than the ones that were run. What it says is a guess".into());
        }
    }
    if let Some(f) = field {
        out["map"] = map(&f, &p, &known, dead, dwell, doubtful, [gentle, steepest], &inside, &look)?;
    }
    out["notes"] = json!(notes);
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn map(f: &Field, p: &Plan, known: &[Known], dead: f64, dwell: f64, doubtful: bool, steeps: [f64; 2], inside: &dyn Fn(&[[f64; 2]]) -> bool, look: &dyn Fn(&[[f64; 2]]) -> Option<Value>) -> Result<Value, String> {
    let ok = |r: [f64; 2], most: f64| r[0] >= 0.0 && r[1] > r[0] && r[1] <= most;
    let ends = |g: fn(&Scout) -> f64, m: fn(f64, f64) -> f64| p.runs.iter().map(g).reduce(m).unwrap_or(0.0);
    let low = ends(|r| r.program[0][1], f64::min);
    let high = f.end.unwrap_or_else(|| ends(|r| r.program.iter().fold(0.0, |m, q| q[1].max(m)), f64::max));
    let start = f.start.unwrap_or([low, (low + 30.0).min((low + high) / 2.0)]);
    let length = f.minutes.unwrap_or_else(|| {
        let shortest = ((high - low) / (steeps[1] * BEYOND)).max(0.1);
        [shortest, ((high - low) / (steeps[0] / BEYOND).max(1e-9)).min(shortest * 12.0).min(1000.0)]
    });
    if !ok(length, 1000.0) || length[0] <= 0.0 || !ok(start, 99.0) || !(high > start[1] && high <= 100.0) || !(3..=80).contains(&f.columns) || !(3..=60).contains(&f.rows) {
        return Err("the map: minutes and start go from low to high, and the end lies above every start and at most at 100%".into());
    }
    let step = |r: [f64; 2], n: usize, i: usize| r[0] + (r[1] - r[0]) * i as f64 / (n - 1) as f64;
    // Lengths grow by a factor, as a minute matters more in a short gradient. Both are rounded to what
    // a person would set at a pump.
    let minutes: Vec<f64> = (0..f.columns).map(|i| length[0] * (length[1] / length[0]).powf(i as f64 / (f.columns - 1) as f64)).map(|m| if m < 3.0 { (m * 100.0).round() / 100.0 } else { (m * 10.0).round() / 10.0 }).collect();
    let starts: Vec<f64> = (0..f.rows).map(|j| (step(start, f.rows, j) * 2.0).round() / 2.0).collect();
    let mut both = vec![];
    for s in &starts {
        for m in &minutes {
            let program = ramp(*m, *s, high);
            let q = parts(&program);
            let r = [0, 1].map(|k| predicted(known, k, &q, dead, dwell).and_then(|v| Some((worst(&v)?.0, v.last()?.at))));
            both.push(match r { [Some(a), Some(b)] => Some((a.0.min(b.0), a.0.max(b.0), a.1.max(b.1), inside(&program))), _ => None });
        }
    }
    let good = |i: usize| both[i].is_some_and(|c| c.0 >= p.goal && c.3);
    // Pumps and solvents are never exact, so the gradients right beside it must do as well.
    let safe = |i: usize| {
        let (x, y) = ((i % f.columns) as i64, (i / f.columns) as i64);
        !doubtful && (-1..=1).all(|a| (-1..=1).all(|b| {
            let (u, v) = (x + a, y + b);
            u < 0 || v < 0 || u >= f.columns as i64 || v >= f.rows as i64 || good((v * f.columns as i64 + u) as usize)
        }))
    };
    let word = |i: usize| match both[i] {
        None => "none",
        Some(c) if !c.3 => "beyond",
        Some(_) if safe(i) => "safe",
        Some(c) if c.1 >= p.goal => "maybe",
        Some(_) => "no",
    };
    let words: Vec<&str> = (0..both.len()).map(word).collect();
    let at = |i: usize| look(&ramp(minutes[i % f.columns], starts[i / f.columns], high));
    let of = |better: &dyn Fn(usize, usize) -> bool| (0..both.len()).filter(|i| words[*i] == "safe").reduce(|a, b| if better(b, a) { b } else { a }).and_then(at);
    let cell = |i: usize| both[i].unwrap_or((0.0, 0.0, f64::MAX, false));
    // Where the two models disagree the most, a run teaches the most.
    let split = |i: usize| { let c = cell(i); c.1.min(2.0 * p.goal) - c.0.min(2.0 * p.goal) };
    let ask = (0..both.len()).filter(|i| both[*i].is_some_and(|c| c.3)).max_by(|a, b| split(*a).total_cmp(&split(*b))).filter(|i| split(*i) > 0.1);
    // The shortest lies at the edge of what is safe, so it keeps a tenth in hand where it can.
    let quick = |least: f64| (0..both.len()).filter(|i| words[*i] == "safe" && cell(*i).0 >= least).min_by(|a, b| cell(*a).2.total_cmp(&cell(*b).2));
    let fastest = quick(p.goal * 1.1).or_else(|| quick(p.goal)).and_then(at);
    Ok(json!({
        "minutes": minutes, "start": starts, "end": high,
        "resolution": both.iter().map(|c| c.map(|c| c.0)).collect::<Vec<_>>(), "last_min": both.iter().map(|c| c.map(|c| c.2)).collect::<Vec<_>>(), "words": words,
        "fastest": fastest, "roomiest": of(&|a, b| cell(a).0 > cell(b).0),
        "teaches_most": ask.and_then(at),
    }))
}

// Which peak is which --------------------------------------------------------

/// Proposes which peaks of different gradients are the same compound. The amount injected is the
/// same, so the share of the area hardly changes, and the order seldom does. A person confirms.
fn matched(params: &Value) -> Result<Value, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Spot {
        at_min: f64,
        area: f64,
    }
    let runs: Vec<Vec<Spot>> = serde_json::from_value(params["runs"].clone()).map_err(|e| format!("the peaks: {e}"))?;
    if runs.len() < 2 || runs.iter().any(|r| r.is_empty() || r.len() > 500 || r.iter().any(|s| !s.at_min.is_finite() || !(s.area.is_finite() && s.area > 0.0))) {
        return Err("Matching needs two runs or more, each with peaks above zero".into());
    }
    let share: Vec<Vec<f64>> = runs.iter().map(|r| { let all: f64 = r.iter().map(|s| s.area).sum(); r.iter().map(|s| s.area / all).collect() }).collect();
    // The run with the most peaks parts the mixture best, so the others are compared with it.
    let lead = (0..runs.len()).max_by_key(|i| (runs[*i].len(), std::cmp::Reverse(*i))).unwrap_or(0);
    let rank = |r: usize| -> Vec<f64> {
        let mut o: Vec<usize> = (0..runs[r].len()).collect();
        o.sort_by(|a, b| runs[r][*a].at_min.total_cmp(&runs[r][*b].at_min));
        let mut v = vec![0.0; o.len()];
        o.iter().enumerate().for_each(|(k, i)| v[*i] = (k as f64 + 0.5) / o.len() as f64);
        v
    };
    let ours = rank(lead);
    let mut rows: Vec<Vec<Option<usize>>> = (0..runs[lead].len()).map(|i| { let mut v = vec![None; runs.len()]; v[lead] = Some(i); v }).collect();
    let mut unsure = vec![false; rows.len()];
    for r in (0..runs.len()).filter(|r| *r != lead) {
        let theirs = rank(r);
        let cost = |i: usize, j: usize| (share[lead][i] / share[r][j]).ln().abs() + 4.0 * (ours[i] - theirs[j]).abs();
        let mut pairs: Vec<(f64, usize, usize)> = (0..ours.len()).flat_map(|i| (0..theirs.len()).map(move |j| (i, j))).map(|(i, j)| (cost(i, j), i, j)).collect();
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut taken = vec![false; theirs.len()];
        for &(c, i, j) in &pairs {
            if c > 1.5 || taken[j] || rows[i][r].is_some() {
                continue;
            }
            (rows[i][r], taken[j]) = (Some(j), true);
            // Another peak would have done nearly as well.
            unsure[i] |= c > 0.7 || (0..theirs.len()).any(|k| k != j && cost(i, k) < c + 0.25);
        }
    }
    let mut out: Vec<(f64, Value)> = rows.iter().zip(&unsure).enumerate().map(|(i, (v, u))| (runs[lead][i].at_min, json!({ "peaks": v, "unsure": u }))).collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(json!({ "rows": out.into_iter().map(|o| o.1).collect::<Vec<_>>() }))
}

// The demo -------------------------------------------------------------------

/// An example mixture in three scouting gradients, as text files, or in the `program` that is asked
/// for. Its compounds bend more or less than either model assumes, as real ones do.
fn demo(params: &Value) -> Result<Value, String> {
    // ln k at 35%, steepness, bend, height. The first is not held.
    const MIX: [(f64, f64, f64, f64); 8] = [(-0.9, 17.0, 0.9, 62.0), (0.1, 21.0, 1.7, 118.0), (0.55, 16.0, 0.8, 34.0), (0.95, 23.0, 1.5, 150.0), (1.15, 18.5, 1.1, 81.0), (1.9, 25.0, 1.8, 47.0), (2.15, 21.0, 1.0, 205.0), (3.1, 27.0, 1.6, 98.0)];
    const DEAD: f64 = 1.0;
    const DWELL: f64 = 0.8;
    let run = |name: &str, program: Vec<[f64; 2]>, seed: u64| -> Result<Value, String> {
        sound(&program, name)?;
        let q = parts(&program);
        let peaks: Vec<(f64, f64, f64)> = MIX.iter().filter_map(|m| {
            let h = Hold::from_here(m.0, m.1, m.2);
            let e = leaves(&q, DEAD, DWELL, &h)?;
            let s = sigma(&e, DEAD, 11_000.0, &h);
            Some((e.at, s, m.3 * 0.05 / s))
        }).collect();
        let end = peaks.iter().fold(DEAD, |m, p| m.max(p.0 + 20.0 * p.1)).min(600.0) + 1.0;
        let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x5DEE_CE66;
        let mut even = || { state ^= state << 13; state ^= state >> 7; state ^= state << 17; (state >> 11) as f64 / (1u64 << 53) as f64 };
        let step = (end / 60_000.0).max(0.004);
        let mut text = String::from("Time (min),Signal (mAU)\n");
        for i in 0..=(end / step) as usize {
            let t = i as f64 * step;
            let bell = |c: f64, w: f64| libm::exp(-0.5 * ((t - c) / w).powi(2));
            let y = 0.8 + 0.05 * t + 0.12 * ((0..12).map(|_| even()).sum::<f64>() - 6.0) + 9.0 * bell(DEAD, 0.025) + peaks.iter().filter(|p| (t - p.0).abs() < 8.0 * p.1).map(|p| p.2 * bell(p.0, p.1)).sum::<f64>();
            text += &format!("{t:.4},{y:.3}\n");
        }
        Ok(json!({ "name": name, "program": program, "text": text }))
    };
    let runs = match params.get("program").filter(|p| !p.is_null()) {
        Some(p) => vec![run("Asked for.csv", serde_json::from_value(p.clone()).map_err(|e| format!("the gradient: {e}"))?, 9)?],
        None => vec![run("Scouting 1, 5 min.csv", ramp(5.0, 5.0, 95.0), 1)?, run("Scouting 2, 15 min.csv", ramp(15.0, 5.0, 95.0), 2)?, run("Scouting 3, from 25%.csv", ramp(12.0, 25.0, 95.0), 3)?],
    };
    Ok(json!({ "dead_min": DEAD, "dwell_min": DWELL, "runs": runs }))
}
