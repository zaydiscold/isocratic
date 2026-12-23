//! From a weighed amount to a solution and back, standards on both sides of a sample, and content
//! uniformity. Everything here is plain arithmetic on numbers the engine has already measured.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// Which standards a sample is measured against.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Bracketing {
    /// One curve through every standard, wherever it stands.
    #[default]
    None,
    /// One curve too, but every sample needs standards before and after it.
    Overall,
    /// Only the nearest set of standards before and the nearest after.
    Each,
}

/// One step of a preparation: made up to a volume, or some of it taken and made up again.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Step {
    Flask(f64),
    Dilute([f64; 2]),
}

/// How a solution was made, as a line in a lab notebook. Weights are in the mass unit of the
/// calibration and volumes in its volume unit: mg and mL for mg/mL.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Prep {
    pub weight: Option<f64>,
    pub purity_percent: Option<f64>,
    /// `[50, [5, 50]]`: dissolved to 50, then 5 made up to 50.
    pub volumes: Vec<Step>,
    /// Average weight of one tablet or vial, where a pooled powder was weighed.
    pub unit_weight: Option<f64>,
    /// What one unit should hold.
    pub label_claim: Option<f64>,
    pub label_claims: BTreeMap<String, f64>,
    pub recovery_percent: Option<f64>,
}

/// A number as a spreadsheet formula takes it, with every digit it has.
pub fn exact(v: f64) -> String {
    if v == 0.0 || (1e-9..1e15).contains(&v.abs()) { v.to_string() } else { format!("{v:e}") }
}

/// A number with up to six digits that say something.
pub fn digits(v: f64) -> String {
    if v == 0.0 || !v.is_finite() {
        return "0".into();
    }
    let places = 5 - libm::log10(v.abs()).floor() as i32;
    if !(0..=12).contains(&places) {
        return if places < 0 { format!("{v:.0}") } else { format!("{v:.5e}") };
    }
    let t = format!("{v:.*}", places as usize);
    if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.').into() } else { t }
}

impl Prep {
    pub fn sound(&self) -> Result<(), String> {
        let named = [("weight", self.weight), ("purity", self.purity_percent), ("weight of one unit", self.unit_weight), ("label claim", self.label_claim), ("recovery", self.recovery_percent)];
        if let Some((what, _)) = named.iter().find(|n| n.1.is_some_and(|v| !(v > 0.0))) {
            return Err(format!("the {what} must be above zero"));
        }
        if self.label_claims.values().any(|v| !(*v > 0.0)) {
            return Err("the label claim must be above zero".into());
        }
        for (i, s) in self.volumes.iter().enumerate() {
            match *s {
                Step::Flask(v) if !(v > 0.0) => return Err("a volume must be above zero".into()),
                Step::Flask(_) if i > 0 => return Err("only the first volume stands alone. Give each dilution as [taken, made up to]".into()),
                Step::Dilute([a, b]) if !(a > 0.0 && b > 0.0) => return Err("a volume must be above zero".into()),
                Step::Dilute([a, b]) if a > b => return Err(format!("{} cannot be made up to {}. Give each dilution as [taken, made up to]", digits(a), digits(b))),
                _ => {}
            }
        }
        Ok(())
    }

    fn flask(&self) -> Option<f64> {
        self.volumes.iter().find_map(|s| match s { Step::Flask(v) => Some(*v), _ => None })
    }

    /// Taken and made up to, for every dilution.
    fn dilutions(&self) -> impl Iterator<Item = [f64; 2]> + '_ {
        self.volumes.iter().filter_map(|s| match s { Step::Dilute(d) => Some(*d), _ => None })
    }

    pub fn dilutes(&self) -> bool {
        self.dilutions().next().is_some()
    }

    /// The concentration of a standard made this way, and the sum in words.
    pub fn concentration(&self) -> Option<(f64, String)> {
        let (weight, flask) = (self.weight?, self.flask()?);
        let purity = self.purity_percent.unwrap_or(100.0);
        let c = self.dilutions().fold(weight * purity / 100.0 / flask, |c, [taken, to]| c * taken / to);
        let steps: String = self.dilutions().map(|[a, b]| format!(" × {}/{}", digits(a), digits(b))).collect();
        let pure = if self.purity_percent.is_some() { format!(" × {}%", digits(purity)) } else { String::new() };
        Some((c, format!("{}{pure} / {}{steps} = {}", digits(weight), digits(flask), digits(c))))
    }

    /// What the amount in the injected solution is multiplied by to give the content, written out for
    /// a spreadsheet: "250*50/5*305.8/612.4".
    pub fn factor(&self) -> String {
        let mut f = String::from("1");
        if let Some(v) = self.flask() {
            f = exact(v);
        }
        for [taken, to] in self.dilutions() {
            f += &format!("*{}/{}", exact(to), exact(taken));
        }
        if let Some(w) = self.weight {
            f += &format!("*{}/{}", exact(self.unit_weight.unwrap_or(1.0)), exact(w));
        }
        if let Some(r) = self.recovery_percent {
            f += &format!("/{}*100", exact(r));
        }
        f
    }

    /// Back from the solution that was injected to what was weighed or dissolved.
    pub fn content(&self, compound: &str, found: f64) -> Option<Value> {
        let flask = self.flask();
        let claim = self.label_claims.get(compound).copied().or(self.label_claim);
        // A dilution alone says nothing that the amount does not say already.
        if flask.is_none() && claim.is_none() && self.recovery_percent.is_none() && self.weight.is_none() && !self.dilutes() {
            return None;
        }
        let (mut v, mut sum) = (found, digits(found));
        if let Some(f) = flask {
            v *= f;
            sum += &format!(" × {}", digits(f));
        }
        for [taken, to] in self.dilutions() {
            v *= to / taken;
            sum += &format!(" × {}/{}", digits(to), digits(taken));
        }
        if let Some(w) = self.weight {
            v *= self.unit_weight.unwrap_or(1.0) / w;
            sum += &self.unit_weight.map_or(format!(" / {}", digits(w)), |u| format!(" × {}/{}", digits(u), digits(w)));
        }
        if let Some(r) = self.recovery_percent {
            v /= r / 100.0;
            sum += &format!(" / {}%", digits(r));
        }
        let of = match (self.weight, self.unit_weight, flask) {
            (Some(_), Some(_), _) => "unit",
            (Some(_), None, _) => "weight",
            (None, _, Some(_)) => "flask",
            _ => "solution",
        };
        sum += &format!(" = {}", digits(v));
        let percent = claim.map(|l| 100.0 * v / l);
        if let Some((l, p)) = claim.zip(percent) {
            sum += &format!(", of {} = {}%", digits(l), digits(p));
        }
        Some(json!({ "content": v, "of": of, "label_claim": claim, "percent_of_label": percent, "sum": sum }))
    }
}

/// Runs of standards that stand together in the running order. Blanks between them do not part them.
pub fn sets_of(roles: &[&str]) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = vec![];
    let mut open = false;
    for (i, role) in roles.iter().enumerate() {
        match *role {
            "standard" if open => out.last_mut().unwrap().push(i),
            "standard" => {
                out.push(vec![i]);
                open = true;
            }
            "blank" => {}
            _ => open = false,
        }
    }
    out
}

/// The last set before a run and the first after it. A standard lies between its own set and the next.
pub fn between(sets: &[Vec<usize>], i: usize) -> (Option<usize>, Option<usize>) {
    if let Some(k) = sets.iter().position(|s| s.contains(&i)) {
        return if k > 0 { (Some(k - 1), Some(k)) } else { (Some(0), (sets.len() > 1).then_some(1)) };
    }
    (sets.iter().rposition(|s| s[s.len() - 1] < i), sets.iter().position(|s| s[0] > i))
}

/// Content uniformity of dosage units: which compound, and the content aimed at.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Uniformity {
    pub compound: String,
    /// In percent of the label claim.
    #[serde(default = "hundred")]
    pub target_percent: f64,
}
fn hundred() -> f64 {
    100.0
}

pub fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len() as f64
}

/// Standard deviation with n - 1.
pub fn deviation(v: &[f64]) -> f64 {
    let m = mean(v);
    (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (v.len() as f64 - 1.0)).sqrt()
}

/// The acceptance value of USP <905>, harmonised with Ph. Eur. 2.9.40, for 10 or 30 units in percent
/// of the label claim.
pub fn acceptance(units: &[f64], target: f64) -> Value {
    let k = match units.len() {
        10 => 2.4,
        30 => 2.0,
        n => return json!({ "units": n, "problem": format!("The test takes 10 units, or 30. There {} {n} here", if n == 1 { "is" } else { "are" }) }),
    };
    let (m, s) = (mean(units), deviation(units));
    let reference = m.clamp(98.5, target.max(101.5));
    let value = (reference - m).abs() + k * s;
    let outside = units.iter().filter(|u| **u < 0.75 * reference || **u > 1.25 * reference).count();
    let verdict = match (units.len(), value <= 15.0) {
        (10, true) => "pass",
        (10, false) => "test 20 more",
        (_, true) if outside == 0 => "pass",
        _ => "fail",
    };
    json!({ "units": units.len(), "mean": m, "deviation": s, "reference": reference, "k": k, "acceptance_value": value, "limit": 15.0, "outside": outside, "verdict": verdict, "problem": null })
}
