use crate::rules::{
    Bracket, Contribution, ContributionBase, PriorYearTreatment, RoundingMode, RuleSet,
};
use rust_decimal::{Decimal, RoundingStrategy};
use serde::{Deserialize, Serialize};

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum PayrollError {
    #[error("montant négatif interdit pour {0}")]
    NegativeAmount(String),
    #[error("barème invalide : {0}")]
    InvalidBrackets(String),
    #[error("taux invalide pour {0} (doit être compris entre 0 et 1)")]
    InvalidRate(String),
    #[error("paramètre d'impôt invalide : {0}")]
    InvalidTaxParam(String),
    #[error("rappel de salaire « {0} » invalide : {1}")]
    InvalidBackPay(String, String),
    #[error(
        "rappel de salaire « {0} » : période d'origine dans un exercice fiscal antérieur, mais le jeu de règles ne définit pas son traitement (back_pay.prior_fiscal_year) : faire définir et approuver ce traitement, ou annuler le rappel"
    )]
    PriorYearNotConfigured(String),
    #[error(
        "aucun taux de change {0} → {1} dans le jeu de règles (fx.rates) : le faire définir et approuver"
    )]
    MissingExchangeRate(String, String),
    #[error("présence invalide : {0} jour(s) sur {1}")]
    InvalidPresence(u32, u32),
    #[error("jours de prorata fixes invalides (1 à 31)")]
    InvalidProration,
    #[error("heures supplémentaires : {0}")]
    InvalidOvertime(String),
    #[error(
        "retenues d'avances et prêts ({0}) supérieures à la limite du jeu de règles ({1}, loans.max_share_of_net) : étaler ou différer une échéance"
    )]
    LoanCapExceeded(Decimal, Decimal),
}

/// Rappel de salaire : arriéré dû pour une période passée, payé dans la période de paie courante.
/// Conserve obligatoirement la période d'origine, la date de paiement et le montant.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackPay {
    pub id: String,
    pub label: String,
    pub amount: Decimal,
    /// Première période d'origine (année, mois).
    pub origin_from: (i32, u32),
    /// Dernière période d'origine (année, mois).
    pub origin_to: (i32, u32),
    /// Date de paiement (AAAA-MM-JJ) ; le mois de paiement est celui de la période de paie.
    pub paid_on: String,
}

fn fiscal_year(ym: (i32, u32), start_month: u32) -> i32 {
    if ym.1 >= start_month { ym.0 } else { ym.0 - 1 }
}

fn ym_label(ym: (i32, u32)) -> String {
    format!("{:04}-{:02}", ym.0, ym.1)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Allowance {
    pub code: String,
    pub label: String,
    pub amount: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Deduction {
    pub code: String,
    pub label: String,
    pub amount: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PayrollInput {
    pub base_salary: Decimal,
    #[serde(default)]
    pub allowances: Vec<Allowance>,
    #[serde(default)]
    pub deductions: Vec<Deduction>,
    /// Personnes fiscalement à charge (utilisé seulement si le jeu de règles prévoit une réduction).
    #[serde(default)]
    pub dependents: u32,
    /// Minimum salarial mensuel applicable à l'employé (ex. SMIG de sa classe), si connu.
    #[serde(default)]
    pub minimum_wage: Option<Decimal>,
    /// Période de paie (année, mois) ; requise s'il y a des rappels de salaire.
    #[serde(default)]
    pub period: Option<(i32, u32)>,
    /// Rappels de salaire payés dans cette période.
    #[serde(default)]
    pub back_pays: Vec<BackPay>,
    /// Conversion de devise appliquée au salaire de base (trace d'audit, non utilisée par le calcul).
    #[serde(default)]
    pub conversion: Option<Conversion>,
    /// Jours calendaires de présence et jours du mois (entrée ou sortie en cours de mois) ; `None` = mois complet.
    #[serde(default)]
    pub presence: Option<(u32, u32)>,
    /// Heures supplémentaires approuvées du mois.
    #[serde(default)]
    pub overtime: Vec<OvertimeHours>,
}

/// Heures supplémentaires d'un palier (`id` : saisie d'origine, pour la traçabilité).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OvertimeHours {
    pub id: String,
    pub tier: String,
    pub hours: Decimal,
}

/// Trace de la conversion du salaire de base : montant d'origine, devises et taux utilisés.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Conversion {
    pub original_amount: Decimal,
    pub from: String,
    pub to: String,
    pub rate: Decimal,
}

/// Convertit `amount` de `from` vers `to` avec les taux du jeu de règles, arrondi selon ce jeu.
/// Même devise : montant inchangé, taux 1. Taux absent ou non positif : erreur.
pub fn convert_amount(
    amount: Decimal,
    from: &str,
    to: &str,
    rules: &RuleSet,
) -> Result<(Decimal, Decimal), PayrollError> {
    if from.eq_ignore_ascii_case(to) {
        return Ok((amount, Decimal::ONE));
    }
    match rules.fx.rates.get(&from.to_ascii_uppercase()) {
        Some(r) if *r > Decimal::ZERO => Ok((
            round(amount * *r, rules.rounding_scale, rules.rounding_mode),
            *r,
        )),
        _ => Err(PayrollError::MissingExchangeRate(
            from.to_string(),
            to.to_string(),
        )),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LineKind {
    Earning,
    EmployeeContribution,
    EmployerContribution,
    Tax,
    Deduction,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PayLine {
    pub kind: LineKind,
    pub code: String,
    pub label: String,
    /// Assiette utilisée (si applicable).
    pub base: Option<Decimal>,
    pub rate: Option<Decimal>,
    pub amount: Decimal,
    /// Explication du calcul (ex. réduction pour personnes à charge, plafond appliqué).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PayrollResult {
    pub gross: Decimal,
    pub total_employee_contributions: Decimal,
    pub total_employer_contributions: Decimal,
    pub tax_base: Decimal,
    pub tax: Decimal,
    pub total_deductions: Decimal,
    pub net: Decimal,
    pub employer_cost: Decimal,
    pub lines: Vec<PayLine>,
}

fn round(v: Decimal, scale: u32, mode: RoundingMode) -> Decimal {
    let strat = match mode {
        RoundingMode::HalfUp => RoundingStrategy::MidpointAwayFromZero,
        RoundingMode::HalfEven => RoundingStrategy::MidpointNearestEven,
        RoundingMode::Down => RoundingStrategy::ToZero,
    };
    v.round_dp_with_strategy(scale, strat)
}

fn check_rate(code: &str, rate: Decimal) -> Result<(), PayrollError> {
    if rate < Decimal::ZERO || rate > Decimal::ONE {
        Err(PayrollError::InvalidRate(code.to_string()))
    } else {
        Ok(())
    }
}

fn check_param(name: &str, v: Decimal) -> Result<(), PayrollError> {
    if v < Decimal::ZERO || v > Decimal::ONE {
        Err(PayrollError::InvalidTaxParam(format!(
            "{name} doit être compris entre 0 et 1"
        )))
    } else {
        Ok(())
    }
}

fn validate_brackets(brackets: &[Bracket]) -> Result<(), PayrollError> {
    if brackets.is_empty() {
        return Err(PayrollError::InvalidBrackets("aucune tranche".into()));
    }
    let mut prev: Option<Decimal> = None;
    for (i, b) in brackets.iter().enumerate() {
        check_rate("bracket", b.rate)?;
        match b.upto {
            Some(u) => {
                if let Some(p) = prev
                    && u <= p
                {
                    return Err(PayrollError::InvalidBrackets(
                        "bornes non croissantes".into(),
                    ));
                }
                prev = Some(u);
            }
            None => {
                if i != brackets.len() - 1 {
                    return Err(PayrollError::InvalidBrackets(
                        "tranche sans borne non finale".into(),
                    ));
                }
            }
        }
    }
    Ok(())
}

/// Impôt progressif : chaque tranche taxe la part de l'assiette comprise dans la tranche.
fn progressive_tax(base: Decimal, brackets: &[Bracket]) -> Decimal {
    let mut remaining = base.max(Decimal::ZERO);
    let mut lower = Decimal::ZERO;
    let mut total = Decimal::ZERO;
    for b in brackets {
        if remaining <= Decimal::ZERO {
            break;
        }
        let width = match b.upto {
            Some(u) => (u - lower).max(Decimal::ZERO),
            None => remaining,
        };
        let taxed = remaining.min(width);
        total += taxed * b.rate;
        remaining -= taxed;
        if let Some(u) = b.upto {
            lower = u;
        }
    }
    total
}

fn contribution_amount(
    c: &Contribution,
    gross: Decimal,
    base_salary: Decimal,
    minimum_wage: Option<Decimal>,
    scale: u32,
    mode: RoundingMode,
) -> Result<PayLineParts, PayrollError> {
    check_rate(&c.code, c.rate)?;
    let mut raw = match c.base {
        ContributionBase::Gross => gross,
        ContributionBase::BaseSalary => base_salary,
    };
    let mut note = None;
    if let (true, Some(min)) = (c.floor_to_minimum_wage, minimum_wage)
        && raw < min
    {
        note = Some(format!(
            "base relevée au minimum salarial applicable : {} au lieu de {}",
            min.normalize(),
            raw.normalize()
        ));
        raw = min;
    }
    let base = match c.ceiling {
        Some(cap) => raw.min(cap),
        None => raw,
    };
    Ok(PayLineParts {
        base,
        amount: round(base * c.rate, scale, mode),
        note,
    })
}

struct PayLineParts {
    base: Decimal,
    amount: Decimal,
    note: Option<String>,
}

/// Calcule une paie individuelle. Pure et déterministe : mêmes entrées + mêmes règles = même résultat.
pub fn compute(input: &PayrollInput, rules: &RuleSet) -> Result<PayrollResult, PayrollError> {
    let scale = rules.rounding_scale;
    let mode = rules.rounding_mode;
    let mut lines = Vec::new();

    if input.base_salary < Decimal::ZERO {
        return Err(PayrollError::NegativeAmount("salaire de base".into()));
    }
    // Prorata : fraction (présents, diviseur) ; mois complet ou méthode « none » = pas de prorata.
    let fraction: Option<(u32, u32)> = match input.presence {
        Some((p, m)) if p == 0 || p > m || m == 0 => {
            return Err(PayrollError::InvalidPresence(p, m));
        }
        Some((p, m)) if p < m => match rules.proration.mode {
            crate::rules::ProrationMode::None => None,
            crate::rules::ProrationMode::CalendarDays => Some((p, m)),
            crate::rules::ProrationMode::FixedDays => {
                let f = rules.proration.fixed_days;
                if !(1..=31).contains(&f) {
                    return Err(PayrollError::InvalidProration);
                }
                Some((p.min(f), f))
            }
        },
        _ => None,
    };
    let prorate = |v: Decimal| match fraction {
        Some((p, d)) => v * Decimal::from(p) / Decimal::from(d),
        None => v,
    };
    let prorata_note = fraction.map(|(p, d)| {
        format!(
            "Prorata {p}/{d} jours (salaire mensuel {})",
            input.base_salary
        )
    });
    let base_salary = round(prorate(input.base_salary), scale, mode);
    lines.push(PayLine {
        kind: LineKind::Earning,
        code: "BASE".into(),
        label: "Salaire de base".into(),
        base: None,
        rate: None,
        amount: base_salary,
        note: prorata_note,
    });

    let mut gross = base_salary;
    for a in &input.allowances {
        if a.amount < Decimal::ZERO {
            return Err(PayrollError::NegativeAmount(a.code.clone()));
        }
        let amount = round(
            if rules.proration.prorate_allowances {
                prorate(a.amount)
            } else {
                a.amount
            },
            scale,
            mode,
        );
        gross += amount;
        lines.push(PayLine {
            kind: LineKind::Earning,
            code: a.code.clone(),
            label: a.label.clone(),
            base: None,
            rate: None,
            amount,
            note: None,
        });
    }

    // Heures supplémentaires : taux horaire = salaire mensuel complet / diviseur, × coefficient du palier.
    let mut overtime_total = Decimal::ZERO;
    if !input.overtime.is_empty() {
        let ot = &rules.overtime;
        let bad = |m: String| PayrollError::InvalidOvertime(m);
        let divisor = ot
            .monthly_hours_divisor
            .filter(|d| *d > Decimal::ZERO)
            .ok_or_else(|| {
                bad("aucun diviseur horaire (overtime.monthly_hours_divisor) dans le jeu de règles : le faire définir et approuver".into())
            })?;
        let hourly = input.base_salary / divisor;
        let mut total_hours = Decimal::ZERO;
        for h in &input.overtime {
            if h.hours <= Decimal::ZERO {
                return Err(bad(format!(
                    "palier {} : nombre d'heures non positif",
                    h.tier
                )));
            }
            let tier = ot.tiers.iter().find(|t| t.code == h.tier).ok_or_else(|| {
                bad(format!(
                    "palier « {} » absent du jeu de règles (overtime.tiers)",
                    h.tier
                ))
            })?;
            if tier.multiplier <= Decimal::ZERO {
                return Err(bad(format!(
                    "palier {} : coefficient non positif",
                    tier.code
                )));
            }
            total_hours += h.hours;
            let amount = round(hourly * tier.multiplier * h.hours, scale, mode);
            overtime_total += amount;
            gross += amount;
            lines.push(PayLine {
                kind: LineKind::Earning,
                code: format!("HS_{}", tier.code),
                label: tier.label.clone(),
                base: Some(round(hourly, scale, mode)),
                rate: Some(tier.multiplier),
                amount,
                note: Some(format!(
                    "{} h × taux horaire × {}",
                    h.hours, tier.multiplier
                )),
            });
        }
        if let Some(max) = ot.max_hours_per_month
            && total_hours > max
        {
            return Err(bad(format!(
                "{total_hours} h dépassent le plafond mensuel paramétré ({max} h)"
            )));
        }
    }

    // Rappels de salaire : intégrés au brut du mois de paiement (traitement par défaut).
    let mut separate_total = Decimal::ZERO;
    let mut separate_tax = Decimal::ZERO;
    let mut separate_rate = Decimal::ZERO;
    let mut separate_in_contributions = true;
    if !input.back_pays.is_empty() {
        let bp_rule = &rules.back_pay;
        if !(1..=12).contains(&bp_rule.fiscal_year_start_month) {
            return Err(PayrollError::InvalidTaxParam(
                "premier mois de l'exercice fiscal (1 à 12)".into(),
            ));
        }
        for b in &input.back_pays {
            let bad = |m: &str| PayrollError::InvalidBackPay(b.label.clone(), m.into());
            let period = input
                .period
                .ok_or_else(|| bad("période de paie non fournie"))?;
            if b.amount <= Decimal::ZERO {
                return Err(bad("le montant doit être positif"));
            }
            if b.origin_from > b.origin_to {
                return Err(bad("période d'origine inversée"));
            }
            if b.origin_to > period {
                return Err(bad(
                    "la période d'origine est postérieure à la période de paiement",
                ));
            }
            let (fy_pay, s0) = (
                fiscal_year(period, bp_rule.fiscal_year_start_month),
                bp_rule.fiscal_year_start_month,
            );
            let (fy_from, fy_to) = (fiscal_year(b.origin_from, s0), fiscal_year(b.origin_to, s0));
            if fy_from < fy_pay && fy_to >= fy_pay {
                return Err(bad(
                    "la période d'origine chevauche deux exercices fiscaux : scinder le rappel par exercice",
                ));
            }
            let prior = fy_to < fy_pay;
            let amount = round(b.amount, scale, mode);
            let origin = if b.origin_from == b.origin_to {
                ym_label(b.origin_from)
            } else {
                format!("{} à {}", ym_label(b.origin_from), ym_label(b.origin_to))
            };
            let mut treatment = "intégré à l'assiette imposable du mois de paiement".to_string();
            if prior {
                match &bp_rule.prior_fiscal_year {
                    PriorYearTreatment::Block => {
                        return Err(PayrollError::PriorYearNotConfigured(b.label.clone()));
                    }
                    PriorYearTreatment::CurrentMonth => {
                        treatment = "exercice antérieur, traité comme un rappel courant (règle du jeu de règles)".into();
                    }
                    PriorYearTreatment::SeparateRate {
                        rate,
                        contributions_apply,
                    } => {
                        check_param("taux d'impôt distinct", *rate)?;
                        if *rate > Decimal::ONE {
                            return Err(PayrollError::InvalidTaxParam(
                                "taux d'impôt distinct (≤ 1)".into(),
                            ));
                        }
                        separate_total += amount;
                        separate_rate = *rate;
                        separate_in_contributions = *contributions_apply;
                        treatment = format!(
                            "exercice antérieur, impôt distinct à {} % hors barème progressif",
                            (*rate * Decimal::from(100)).normalize()
                        );
                    }
                }
            }
            gross += amount;
            lines.push(PayLine {
                kind: LineKind::Earning,
                code: "RAPPEL".into(),
                label: format!("Rappel de salaire : {}", b.label),
                base: None,
                rate: None,
                amount,
                note: Some(format!(
                    "période d'origine {origin} ; payé le {} ; {treatment}",
                    b.paid_on
                )),
            });
        }
        if separate_total > Decimal::ZERO {
            separate_tax = round(separate_total * separate_rate, scale, mode);
        }
    }
    let contribution_gross = (if separate_in_contributions {
        gross
    } else {
        gross - separate_total
    }) - if rules.overtime.excluded_from_contributions {
        overtime_total
    } else {
        Decimal::ZERO
    };
    let tax_excluded = separate_total
        + if rules.overtime.excluded_from_tax {
            overtime_total
        } else {
            Decimal::ZERO
        };

    let mut total_emp = Decimal::ZERO;
    for c in &rules.employee_contributions {
        let p = contribution_amount(
            c,
            contribution_gross,
            base_salary,
            input.minimum_wage.map(&prorate),
            scale,
            mode,
        )?;
        total_emp += p.amount;
        lines.push(PayLine {
            kind: LineKind::EmployeeContribution,
            code: c.code.clone(),
            label: c.label.clone(),
            base: Some(p.base),
            rate: Some(c.rate),
            amount: p.amount,
            note: p.note,
        });
    }

    let mut total_er = Decimal::ZERO;
    for c in &rules.employer_contributions {
        let p = contribution_amount(
            c,
            contribution_gross,
            base_salary,
            input.minimum_wage.map(&prorate),
            scale,
            mode,
        )?;
        total_er += p.amount;
        lines.push(PayLine {
            kind: LineKind::EmployerContribution,
            code: c.code.clone(),
            label: c.label.clone(),
            base: Some(p.base),
            rate: Some(c.rate),
            amount: p.amount,
            note: p.note,
        });
    }

    let tax_base = if rules.tax_base_after_employee_contributions {
        (gross - tax_excluded - total_emp).max(Decimal::ZERO)
    } else {
        gross - tax_excluded
    };
    let mut tax = Decimal::ZERO;
    if let Some(rule) = &rules.tax {
        validate_brackets(&rule.brackets)?;
        let mut t = progressive_tax(tax_base, &rule.brackets);
        let mut notes: Vec<String> = Vec::new();
        if let Some(f) = &rule.family_reduction {
            check_param("réduction par personne", f.rate_per_dependent)?;
            let eligible_base = match f.applies_up_to {
                Some(cap) => tax_base.min(cap),
                None => tax_base,
            };
            let eligible_tax = progressive_tax(eligible_base, &rule.brackets);
            let n = Decimal::from(input.dependents.min(f.max_dependents));
            let reduction = eligible_tax * f.rate_per_dependent * n;
            if reduction > Decimal::ZERO {
                notes.push(format!(
                    "réduction personnes à charge : {n} × {} % de l'impôt sur {} (soit {}) = -{}",
                    (f.rate_per_dependent * Decimal::from(100)).normalize(),
                    round(eligible_base, scale, mode).normalize(),
                    round(eligible_tax, scale, mode).normalize(),
                    round(reduction, scale, mode).normalize()
                ));
            }
            t -= reduction;
        }
        if let Some(cap) = rule.max_rate_of_base {
            check_param("plafond de l'impôt", cap)?;
            if t > tax_base * cap {
                notes.push(format!("plafonné à {cap} de l'assiette"));
                t = tax_base * cap;
            }
        }
        t = t.max(Decimal::ZERO);
        tax = match rule.round_to_multiple {
            Some(m) => {
                if m <= Decimal::ZERO {
                    return Err(PayrollError::InvalidTaxParam(
                        "arrondi (multiple > 0)".into(),
                    ));
                }
                round(t / m, 0, mode) * m
            }
            None => round(t, scale, mode),
        };
        let tax_note = if notes.is_empty() {
            None
        } else {
            Some(notes.join(" ; "))
        };
        lines.push(PayLine {
            kind: LineKind::Tax,
            code: rule.code.clone(),
            label: rule.label.clone(),
            base: Some(tax_base),
            rate: None,
            amount: tax,
            note: tax_note,
        });
    }

    if separate_tax > Decimal::ZERO {
        tax += separate_tax;
        lines.push(PayLine {
            kind: LineKind::Tax,
            code: "TAX_RAPPEL_ANT".into(),
            label: "Impôt distinct sur rappels d'exercices antérieurs".into(),
            base: Some(separate_total),
            rate: Some(separate_rate),
            amount: separate_tax,
            note: None,
        });
    }

    let mut total_ded = Decimal::ZERO;
    for d in &input.deductions {
        if d.amount < Decimal::ZERO {
            return Err(PayrollError::NegativeAmount(d.code.clone()));
        }
        let amount = round(d.amount, scale, mode);
        total_ded += amount;
        lines.push(PayLine {
            kind: LineKind::Deduction,
            code: d.code.clone(),
            label: d.label.clone(),
            base: None,
            rate: None,
            amount,
            note: None,
        });
    }

    if let Some(share) = rules.loans.max_share_of_net {
        let loan_total: Decimal = lines
            .iter()
            .filter(|l| matches!(l.kind, LineKind::Deduction) && l.code.starts_with("LOAN_"))
            .map(|l| l.amount)
            .sum();
        let limit = round(
            (gross - total_emp - tax).max(Decimal::ZERO) * share.max(Decimal::ZERO),
            scale,
            mode,
        );
        if loan_total > limit {
            return Err(PayrollError::LoanCapExceeded(loan_total, limit));
        }
    }

    let net = gross - total_emp - tax - total_ded;
    Ok(PayrollResult {
        gross,
        total_employee_contributions: total_emp,
        total_employer_contributions: total_er,
        tax_base,
        tax,
        total_deductions: total_ded,
        net,
        employer_cost: gross + total_er,
        lines,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::{Bracket, Contribution, ContributionBase, RoundingMode, RuleSet, TaxRule};
    use rust_decimal_macros::dec;

    /// Règles FICTIVES de test : aucune valeur ne correspond à une loi réelle.
    fn test_rules() -> RuleSet {
        RuleSet {
            back_pay: crate::rules::BackPayRule::default(),
            fx: Default::default(),
            proration: Default::default(),
            overtime: Default::default(),
            loans: Default::default(),
            rounding_scale: 2,
            rounding_mode: RoundingMode::HalfUp,
            employee_contributions: vec![Contribution {
                code: "T_EMP".into(),
                label: "Cotisation test salarié".into(),
                rate: dec!(0.05),
                base: ContributionBase::Gross,
                ceiling: None,
                floor_to_minimum_wage: false,
            }],
            employer_contributions: vec![Contribution {
                code: "T_ER".into(),
                label: "Cotisation test employeur".into(),
                rate: dec!(0.10),
                base: ContributionBase::Gross,
                ceiling: Some(dec!(1000)),
                floor_to_minimum_wage: false,
            }],
            tax_base_after_employee_contributions: true,
            tax: Some(TaxRule {
                family_reduction: None,
                max_rate_of_base: None,
                round_to_multiple: None,
                code: "T_TAX".into(),
                label: "Impôt test".into(),
                brackets: vec![
                    Bracket {
                        upto: Some(dec!(500)),
                        rate: dec!(0),
                    },
                    Bracket {
                        upto: Some(dec!(1000)),
                        rate: dec!(0.10),
                    },
                    Bracket {
                        upto: None,
                        rate: dec!(0.20),
                    },
                ],
            }),
        }
    }

    fn input(base: Decimal) -> PayrollInput {
        PayrollInput {
            base_salary: base,
            allowances: vec![],
            deductions: vec![],
            dependents: 0,
            minimum_wage: None,
            period: None,
            back_pays: vec![],
            conversion: None,
            presence: None,
            overtime: vec![],
        }
    }

    #[test]
    fn simple_computation() {
        let r = compute(&input(dec!(1200)), &test_rules()).unwrap();
        assert_eq!(r.gross, dec!(1200.00));
        assert_eq!(r.total_employee_contributions, dec!(60.00));
        // plafond employeur 1000 -> 100
        assert_eq!(r.total_employer_contributions, dec!(100.00));
        // assiette fiscale 1140 : 0*500 + 0.10*500 + 0.20*140 = 78
        assert_eq!(r.tax_base, dec!(1140.00));
        assert_eq!(r.tax, dec!(78.00));
        assert_eq!(r.net, dec!(1200.00) - dec!(60.00) - dec!(78.00));
        assert_eq!(r.employer_cost, dec!(1300.00));
    }

    #[test]
    fn zero_salary_gives_zero_everything() {
        let r = compute(&input(dec!(0)), &test_rules()).unwrap();
        assert_eq!(r.net, dec!(0));
        assert_eq!(r.tax, dec!(0));
    }

    #[test]
    fn below_first_bracket_no_tax() {
        let r = compute(&input(dec!(400)), &test_rules()).unwrap();
        assert_eq!(r.tax, dec!(0.00));
        assert_eq!(r.net, dec!(380.00));
    }

    #[test]
    fn allowances_and_deductions_flow_through() {
        let mut i = input(dec!(1000));
        i.allowances.push(Allowance {
            code: "TRANSPORT".into(),
            label: "Transport".into(),
            amount: dec!(100),
        });
        i.deductions.push(Deduction {
            code: "ADV".into(),
            label: "Avance".into(),
            amount: dec!(50),
        });
        let r = compute(&i, &test_rules()).unwrap();
        assert_eq!(r.gross, dec!(1100.00));
        assert_eq!(r.total_deductions, dec!(50.00));
        assert_eq!(
            r.net,
            r.gross - r.total_employee_contributions - r.tax - dec!(50.00)
        );
    }

    #[test]
    fn rounding_modes_differ_on_midpoint() {
        let mut rules = test_rules();
        rules.tax = None;
        rules.employee_contributions[0].rate = dec!(0.005);
        // 0.005 * 100 = 0.50 -> scale 0
        rules.rounding_scale = 0;
        rules.rounding_mode = RoundingMode::HalfUp;
        assert_eq!(
            compute(&input(dec!(100)), &rules)
                .unwrap()
                .total_employee_contributions,
            dec!(1)
        );
        rules.rounding_mode = RoundingMode::HalfEven;
        assert_eq!(
            compute(&input(dec!(100)), &rules)
                .unwrap()
                .total_employee_contributions,
            dec!(0)
        );
        rules.rounding_mode = RoundingMode::Down;
        assert_eq!(
            compute(&input(dec!(100)), &rules)
                .unwrap()
                .total_employee_contributions,
            dec!(0)
        );
    }

    #[test]
    fn deterministic() {
        let a = compute(&input(dec!(987.65)), &test_rules()).unwrap();
        let b = compute(&input(dec!(987.65)), &test_rules()).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn rejects_negative_and_invalid_rules() {
        assert!(matches!(
            compute(&input(dec!(-1)), &test_rules()),
            Err(PayrollError::NegativeAmount(_))
        ));
        let mut bad = test_rules();
        bad.employee_contributions[0].rate = dec!(1.5);
        assert!(matches!(
            compute(&input(dec!(100)), &bad),
            Err(PayrollError::InvalidRate(_))
        ));
        let mut bad = test_rules();
        bad.tax.as_mut().unwrap().brackets = vec![
            Bracket {
                upto: Some(dec!(10)),
                rate: dec!(0.1),
            },
            Bracket {
                upto: Some(dec!(5)),
                rate: dec!(0.2),
            },
        ];
        assert!(matches!(
            compute(&input(dec!(100)), &bad),
            Err(PayrollError::InvalidBrackets(_))
        ));
    }

    #[test]
    fn no_float_drift_on_repeated_small_amounts() {
        // 0.1 + 0.2 doit valoir exactement 0.3 avec Decimal
        let mut i = input(dec!(0.1));
        i.allowances.push(Allowance {
            code: "A".into(),
            label: "A".into(),
            amount: dec!(0.2),
        });
        let mut rules = test_rules();
        rules.employee_contributions.clear();
        rules.employer_contributions.clear();
        rules.tax = None;
        assert_eq!(compute(&i, &rules).unwrap().gross, dec!(0.30));
    }
}

#[cfg(test)]
mod tax_mechanics_tests {
    use super::*;
    use crate::rules::{Bracket, FamilyReduction, RoundingMode, RuleSet, TaxRule};
    use rust_decimal_macros::dec;

    /// Barème FICTIF (valeurs de test, sans valeur légale) pour exercer les mécanismes.
    fn rules(
        family: Option<FamilyReduction>,
        cap: Option<Decimal>,
        multiple: Option<Decimal>,
    ) -> RuleSet {
        RuleSet {
            back_pay: crate::rules::BackPayRule::default(),
            fx: Default::default(),
            proration: Default::default(),
            overtime: Default::default(),
            loans: Default::default(),
            rounding_scale: 2,
            rounding_mode: RoundingMode::HalfUp,
            employee_contributions: vec![],
            employer_contributions: vec![],
            tax_base_after_employee_contributions: false,
            tax: Some(TaxRule {
                code: "T".into(),
                label: "Impôt test".into(),
                brackets: vec![
                    Bracket {
                        upto: Some(dec!(1000)),
                        rate: dec!(0.10),
                    },
                    Bracket {
                        upto: Some(dec!(2000)),
                        rate: dec!(0.20),
                    },
                    Bracket {
                        upto: Some(dec!(3000)),
                        rate: dec!(0.30),
                    },
                    Bracket {
                        upto: None,
                        rate: dec!(0.40),
                    },
                ],
                family_reduction: family,
                max_rate_of_base: cap,
                round_to_multiple: multiple,
            }),
        }
    }

    fn input(base: Decimal, dependents: u32) -> PayrollInput {
        PayrollInput {
            base_salary: base,
            allowances: vec![],
            deductions: vec![],
            dependents,
            minimum_wage: None,
            period: None,
            back_pays: vec![],
            conversion: None,
            presence: None,
            overtime: vec![],
        }
    }

    fn fam() -> Option<FamilyReduction> {
        Some(FamilyReduction {
            rate_per_dependent: dec!(0.02),
            max_dependents: 3,
            applies_up_to: Some(dec!(3000)),
        })
    }

    #[test]
    fn without_options_behaviour_is_unchanged() {
        // 1000×10% + 1000×20% + 500×30% = 450
        let r = compute(&input(dec!(2500), 5), &rules(None, None, None)).unwrap();
        assert_eq!(r.tax, dec!(450.00));
        assert!(r.lines.iter().all(|l| l.note.is_none()));
    }

    #[test]
    fn family_reduction_is_limited_by_count_and_by_bracket() {
        // Base 5000 : impôt = 100+200+300+2000×40% = 1400. Éligible (≤ 3000) = 600.
        // 2 personnes → 600 × 0,02 × 2 = 24 → 1376.
        let r = compute(&input(dec!(5000), 2), &rules(fam(), None, None)).unwrap();
        assert_eq!(r.tax, dec!(1376.00));
        // 10 personnes : plafonné à 3 → 600 × 0,02 × 3 = 36 → 1364.
        let r = compute(&input(dec!(5000), 10), &rules(fam(), None, None)).unwrap();
        assert_eq!(r.tax, dec!(1364.00));
        assert!(r.lines.iter().any(|l| {
            l.note
                .as_deref()
                .is_some_and(|n| n.contains("personnes à charge"))
        }));
        // 0 personne : aucune réduction, aucune note.
        let r = compute(&input(dec!(5000), 0), &rules(fam(), None, None)).unwrap();
        assert_eq!(r.tax, dec!(1400.00));
        assert!(r.lines.iter().all(|l| l.note.is_none()));
    }

    #[test]
    fn tax_cap_applies_after_reduction_and_is_noted() {
        // Base 10000 : 100+200+300+7000×40% = 3400 > 30 % × 10000 = 3000.
        let r = compute(&input(dec!(10000), 0), &rules(None, Some(dec!(0.30)), None)).unwrap();
        assert_eq!(r.tax, dec!(3000.00));
        assert!(
            r.lines
                .iter()
                .any(|l| l.note.as_deref().is_some_and(|n| n.contains("plafonné")))
        );
        // Sous le plafond : inchangé.
        let r = compute(&input(dec!(2500), 0), &rules(None, Some(dec!(0.30)), None)).unwrap();
        assert_eq!(r.tax, dec!(450.00));
    }

    #[test]
    fn tax_rounds_to_the_requested_multiple_half_up() {
        // 2 personnes sur base 5000 → 1376 → arrondi à la centaine = 1400.
        let r = compute(&input(dec!(5000), 2), &rules(fam(), None, Some(dec!(100)))).unwrap();
        assert_eq!(r.tax, dec!(1400));
        // Reste exactement 50 → vers le haut ; 49,99 → vers le bas.
        let r = compute(&input(dec!(2350), 0), &rules(None, None, Some(dec!(100)))).unwrap();
        // 100+200+350×30% = 405 → 400
        assert_eq!(r.tax, dec!(400));
        let r = compute(&input(dec!(2500), 0), &rules(None, None, Some(dec!(100)))).unwrap();
        // 450 → 500 (≥ 50 monte)
        assert_eq!(r.tax, dec!(500));
        // net cohérent avec l'impôt arrondi
        assert_eq!(r.net, dec!(2500) - dec!(500));
    }

    #[test]
    fn invalid_tax_parameters_are_rejected() {
        let bad = Some(FamilyReduction {
            rate_per_dependent: dec!(1.5),
            max_dependents: 3,
            applies_up_to: None,
        });
        assert!(matches!(
            compute(&input(dec!(100), 1), &rules(bad, None, None)),
            Err(PayrollError::InvalidTaxParam(_))
        ));
        assert!(matches!(
            compute(&input(dec!(100), 1), &rules(None, Some(dec!(2)), None)),
            Err(PayrollError::InvalidTaxParam(_))
        ));
        assert!(matches!(
            compute(&input(dec!(100), 1), &rules(None, None, Some(dec!(0)))),
            Err(PayrollError::InvalidTaxParam(_))
        ));
    }

    #[test]
    fn computation_is_deterministic_with_new_options() {
        let rs = rules(fam(), Some(dec!(0.30)), Some(dec!(100)));
        let a = compute(&input(dec!(7777), 3), &rs).unwrap();
        let b = compute(&input(dec!(7777), 3), &rs).unwrap();
        assert_eq!(a, b);
    }
}

#[cfg(test)]
mod minimum_wage_floor_tests {
    use super::*;
    use crate::rules::{Contribution, ContributionBase, RoundingMode, RuleSet};
    use rust_decimal_macros::dec;

    fn rules(floor: bool, ceiling: Option<Decimal>) -> RuleSet {
        RuleSet {
            back_pay: crate::rules::BackPayRule::default(),
            fx: Default::default(),
            proration: Default::default(),
            overtime: Default::default(),
            loans: Default::default(),
            rounding_scale: 2,
            rounding_mode: RoundingMode::HalfUp,
            employee_contributions: vec![Contribution {
                code: "C".into(),
                label: "Cotisation test".into(),
                rate: dec!(0.05),
                base: ContributionBase::Gross,
                ceiling,
                floor_to_minimum_wage: floor,
            }],
            employer_contributions: vec![],
            tax_base_after_employee_contributions: false,
            tax: None,
        }
    }

    fn input(base: Decimal, min: Option<Decimal>) -> PayrollInput {
        PayrollInput {
            base_salary: base,
            allowances: vec![],
            deductions: vec![],
            dependents: 0,
            minimum_wage: min,
            period: None,
            back_pays: vec![],
            conversion: None,
            presence: None,
            overtime: vec![],
        }
    }

    #[test]
    fn base_is_raised_to_the_minimum_and_explained() {
        // Brut 400 < minimum 559 : cotisation sur 559 (5 % = 27,95), net = brut − cotisation.
        let r = compute(&input(dec!(400), Some(dec!(559))), &rules(true, None)).unwrap();
        assert_eq!(r.total_employee_contributions, dec!(27.95));
        assert_eq!(r.net, dec!(400) - dec!(27.95));
        let line = r.lines.iter().find(|l| l.code == "C").unwrap();
        assert_eq!(line.base, Some(dec!(559)));
        assert!(line.note.as_deref().unwrap().contains("minimum"));
    }

    #[test]
    fn floor_is_inactive_without_flag_minimum_or_when_gross_is_higher() {
        let plain = compute(&input(dec!(400), Some(dec!(559))), &rules(false, None)).unwrap();
        assert_eq!(plain.total_employee_contributions, dec!(20.00));
        let unknown = compute(&input(dec!(400), None), &rules(true, None)).unwrap();
        assert_eq!(unknown.total_employee_contributions, dec!(20.00));
        let above = compute(&input(dec!(800), Some(dec!(559))), &rules(true, None)).unwrap();
        assert_eq!(above.total_employee_contributions, dec!(40.00));
        assert!(above.lines.iter().all(|l| l.note.is_none()));
    }

    #[test]
    fn floor_applies_before_the_ceiling() {
        // Plafond 500 < minimum 559 : la base finale reste plafonnée à 500.
        let r = compute(
            &input(dec!(400), Some(dec!(559))),
            &rules(true, Some(dec!(500))),
        )
        .unwrap();
        assert_eq!(r.total_employee_contributions, dec!(25.00));
    }
}

#[cfg(test)]
mod back_pay_tests {
    use super::*;
    use crate::rules::{
        BackPayRule, Bracket, Contribution, ContributionBase, PriorYearTreatment, RoundingMode,
        RuleSet, TaxRule,
    };
    use rust_decimal_macros::dec;

    fn rules(prior: PriorYearTreatment) -> RuleSet {
        RuleSet {
            fx: Default::default(),
            proration: Default::default(),
            overtime: Default::default(),
            loans: Default::default(),
            back_pay: BackPayRule {
                fiscal_year_start_month: 1,
                prior_fiscal_year: prior,
            },
            rounding_scale: 2,
            rounding_mode: RoundingMode::HalfUp,
            employee_contributions: vec![Contribution {
                code: "C".into(),
                label: "Cotisation test".into(),
                rate: dec!(0.10),
                base: ContributionBase::Gross,
                ceiling: None,
                floor_to_minimum_wage: false,
            }],
            employer_contributions: vec![],
            tax_base_after_employee_contributions: true,
            tax: Some(TaxRule {
                code: "T".into(),
                label: "Impôt test".into(),
                brackets: vec![
                    Bracket {
                        upto: Some(dec!(1000)),
                        rate: dec!(0),
                    },
                    Bracket {
                        upto: None,
                        rate: dec!(0.20),
                    },
                ],
                family_reduction: None,
                max_rate_of_base: None,
                round_to_multiple: None,
            }),
        }
    }

    fn bp(from: (i32, u32), to: (i32, u32), amount: Decimal) -> BackPay {
        BackPay {
            id: "bp1".into(),
            label: "Rappel test".into(),
            amount,
            origin_from: from,
            origin_to: to,
            paid_on: "2026-11-25".into(),
        }
    }

    fn input(back: Vec<BackPay>) -> PayrollInput {
        PayrollInput {
            base_salary: dec!(1000),
            allowances: vec![],
            deductions: vec![],
            dependents: 0,
            minimum_wage: None,
            period: Some((2026, 11)),
            back_pays: back,
            conversion: None,
            presence: None,
            overtime: vec![],
        }
    }

    #[test]
    fn current_year_back_pay_joins_the_payment_month_tax_base() {
        let r = rules(PriorYearTreatment::Block);
        let without = compute(&input(vec![]), &r).unwrap();
        let with = compute(&input(vec![bp((2026, 8), (2026, 9), dec!(300))]), &r).unwrap();
        assert_eq!(without.gross, dec!(1000.00));
        assert_eq!(with.gross, dec!(1300.00));
        // assiette = 1300 - 10 % = 1170 ; impôt = 20 % de 170 = 34
        assert_eq!(with.tax_base, dec!(1170.00));
        assert_eq!(with.tax, dec!(34.00));
        let l = with.lines.iter().find(|l| l.code == "RAPPEL").unwrap();
        assert_eq!(l.amount, dec!(300.00));
        let n = l.note.as_deref().unwrap();
        assert!(
            n.contains("2026-08 à 2026-09") && n.contains("2026-11-25"),
            "{n}"
        );
    }

    #[test]
    fn prior_fiscal_year_is_blocked_until_the_rules_define_a_treatment() {
        let i = input(vec![bp((2025, 3), (2025, 5), dec!(300))]);
        let e = compute(&i, &rules(PriorYearTreatment::Block)).unwrap_err();
        assert!(matches!(e, PayrollError::PriorYearNotConfigured(_)), "{e}");
        // Même traitement que le courant, si le jeu de règles le décide.
        let r = compute(&i, &rules(PriorYearTreatment::CurrentMonth)).unwrap();
        assert_eq!(r.tax, dec!(34.00));
    }

    #[test]
    fn separate_rate_keeps_the_back_pay_out_of_the_progressive_base() {
        let i = input(vec![bp((2025, 3), (2025, 5), dec!(300))]);
        let r = compute(
            &i,
            &rules(PriorYearTreatment::SeparateRate {
                rate: dec!(0.10),
                contributions_apply: true,
            }),
        )
        .unwrap();
        assert_eq!(r.gross, dec!(1300.00));
        // Cotisations sur 1300 = 130 ; assiette progressive = 1000 - 130 + ... = (1300-300-130) = 870 -> impôt 0
        assert_eq!(r.tax_base, dec!(870.00));
        let sep = r.lines.iter().find(|l| l.code == "TAX_RAPPEL_ANT").unwrap();
        assert_eq!(sep.amount, dec!(30.00));
        assert_eq!(r.tax, dec!(30.00));
        assert_eq!(r.net, dec!(1300.00) - dec!(130.00) - dec!(30.00));
        // Sans cotisation sur le rappel :
        let r2 = compute(
            &i,
            &rules(PriorYearTreatment::SeparateRate {
                rate: dec!(0.10),
                contributions_apply: false,
            }),
        )
        .unwrap();
        assert_eq!(r2.total_employee_contributions, dec!(100.00));
    }

    #[test]
    fn invalid_back_pays_are_rejected() {
        let r = rules(PriorYearTreatment::CurrentMonth);
        for b in [
            bp((2026, 8), (2026, 9), dec!(0)),
            bp((2026, 9), (2026, 8), dec!(10)),
            bp((2026, 12), (2026, 12), dec!(10)), // postérieure au paiement (2026-11)
            bp((2025, 11), (2026, 2), dec!(10)),  // chevauche deux exercices
        ] {
            let e = compute(&input(vec![b]), &r).unwrap_err();
            assert!(matches!(e, PayrollError::InvalidBackPay(..)), "{e}");
        }
        let mut i = input(vec![bp((2026, 8), (2026, 9), dec!(10))]);
        i.period = None;
        assert!(matches!(
            compute(&i, &r),
            Err(PayrollError::InvalidBackPay(..))
        ));
    }

    #[test]
    fn fiscal_year_can_start_in_another_month() {
        let mut r = rules(PriorYearTreatment::Block);
        r.back_pay.fiscal_year_start_month = 7; // exercice juillet-juin
        // Paiement en novembre 2026 (exercice 2026) : un rappel de sept. 2026 est courant, de mars 2026 est antérieur.
        assert!(compute(&input(vec![bp((2026, 9), (2026, 9), dec!(10))]), &r).is_ok());
        assert!(matches!(
            compute(&input(vec![bp((2026, 3), (2026, 3), dec!(10))]), &r),
            Err(PayrollError::PriorYearNotConfigured(_))
        ));
    }

    #[test]
    fn no_back_pay_means_unchanged_results() {
        let r = rules(PriorYearTreatment::Block);
        let mut i = input(vec![]);
        i.period = None;
        let a = compute(&i, &r).unwrap();
        assert_eq!(a.gross, dec!(1000.00));
        assert!(a.lines.iter().all(|l| l.code != "RAPPEL"));
    }

    #[cfg(test)]
    mod fx_tests {
        use crate::engine::{PayrollError, convert_amount};
        use crate::rules::{BackPayRule, RoundingMode, RuleSet};
        use rust_decimal::Decimal;
        use rust_decimal_macros::dec;

        fn rules() -> RuleSet {
            let mut fx = crate::rules::FxRule::default();
            fx.rates.insert("USD".into(), dec!(2300));
            RuleSet {
                rounding_scale: 2,
                rounding_mode: RoundingMode::HalfUp,
                employee_contributions: vec![],
                employer_contributions: vec![],
                tax_base_after_employee_contributions: false,
                tax: None,
                back_pay: BackPayRule::default(),
                fx,
                proration: Default::default(),
                overtime: Default::default(),
                loans: Default::default(),
            }
        }

        #[test]
        fn converts_with_the_rule_set_rate() {
            let (v, r) = convert_amount(dec!(2500), "USD", "CDF", &rules()).unwrap();
            assert_eq!((v, r), (dec!(5750000), dec!(2300)));
            let (v, _) = convert_amount(dec!(100.555), "usd", "CDF", &rules()).unwrap();
            assert_eq!(v, dec!(231276.50));
        }

        #[test]
        fn same_currency_is_untouched_and_missing_rate_is_refused() {
            assert_eq!(
                convert_amount(dec!(10), "CDF", "cdf", &rules()).unwrap(),
                (dec!(10), Decimal::ONE)
            );
            let e = convert_amount(dec!(10), "EUR", "CDF", &rules()).unwrap_err();
            assert!(matches!(e, PayrollError::MissingExchangeRate(_, _)), "{e}");
        }
    }
}

#[cfg(test)]
mod proration_tests {
    use crate::engine::{Allowance, PayrollError, PayrollInput, compute};
    use crate::rules::{
        BackPayRule, Contribution, ContributionBase, ProrationMode, ProrationRule, RoundingMode,
        RuleSet,
    };
    use rust_decimal::Decimal;
    use rust_decimal_macros::dec;

    fn rules(mode: ProrationMode, allowances: bool) -> RuleSet {
        RuleSet {
            rounding_scale: 2,
            rounding_mode: RoundingMode::HalfUp,
            employee_contributions: vec![Contribution {
                code: "C".into(),
                label: "C".into(),
                rate: dec!(0.05),
                base: ContributionBase::Gross,
                ceiling: None,
                floor_to_minimum_wage: true,
            }],
            employer_contributions: vec![],
            tax_base_after_employee_contributions: false,
            tax: None,
            back_pay: BackPayRule::default(),
            fx: Default::default(),
            proration: ProrationRule {
                mode,
                fixed_days: 30,
                prorate_allowances: allowances,
            },
            overtime: Default::default(),
            loans: Default::default(),
        }
    }

    fn input(presence: Option<(u32, u32)>) -> PayrollInput {
        PayrollInput {
            base_salary: dec!(3100),
            allowances: vec![Allowance {
                code: "TR".into(),
                label: "Transport".into(),
                amount: dec!(310),
            }],
            deductions: vec![],
            dependents: 0,
            minimum_wage: Some(dec!(3100)),
            period: None,
            back_pays: vec![],
            conversion: None,
            presence,
            overtime: vec![],
        }
    }

    #[test]
    fn calendar_days_prorates_base_allowances_and_minimum_wage_floor() {
        let r = compute(
            &input(Some((16, 31))),
            &rules(ProrationMode::CalendarDays, true),
        )
        .unwrap();
        assert_eq!(r.lines[0].amount, dec!(1600)); // 3100 × 16/31
        assert!(r.lines[0].note.as_deref().unwrap().contains("16/31"));
        assert_eq!(r.lines[1].amount, dec!(160)); // 310 × 16/31
        assert_eq!(r.gross, dec!(1760));
        // Le plancher SMIG est proratisé lui aussi : base = max(1760, 1600) = 1760, 5 % = 88.
        assert_eq!(r.total_employee_contributions, dec!(88));
    }

    #[test]
    fn fixed_days_divides_by_the_configured_number_and_caps_at_one() {
        let r = compute(
            &input(Some((15, 30))),
            &rules(ProrationMode::FixedDays, true),
        )
        .unwrap();
        assert_eq!(r.lines[0].amount, dec!(1550));
        // 31 jours présents sur 31 : mois complet, pas de prorata.
        let full = compute(
            &input(Some((31, 31))),
            &rules(ProrationMode::FixedDays, true),
        )
        .unwrap();
        assert_eq!(full.lines[0].amount, dec!(3100));
        // Présent plus de 30 jours dans un mois de 31 jours mais pas tout le mois : plafonné à 30/30.
        let nearly = compute(
            &input(Some((30, 31))),
            &rules(ProrationMode::FixedDays, true),
        )
        .unwrap();
        assert_eq!(nearly.lines[0].amount, dec!(3100));
    }

    #[test]
    fn none_mode_and_allowance_switch_and_errors() {
        let none = compute(&input(Some((10, 31))), &rules(ProrationMode::None, true)).unwrap();
        assert_eq!(none.lines[0].amount, dec!(3100));
        assert!(none.lines[0].note.is_none());
        let fixed_allow = compute(
            &input(Some((16, 31))),
            &rules(ProrationMode::CalendarDays, false),
        )
        .unwrap();
        assert_eq!(fixed_allow.lines[1].amount, dec!(310));
        for bad in [(0, 31), (32, 31), (5, 0)] {
            let e =
                compute(&input(Some(bad)), &rules(ProrationMode::CalendarDays, true)).unwrap_err();
            assert!(matches!(e, PayrollError::InvalidPresence(_, _)), "{bad:?}");
        }
        let mut r = rules(ProrationMode::FixedDays, true);
        r.proration.fixed_days = 0;
        assert!(matches!(
            compute(&input(Some((5, 31))), &r),
            Err(PayrollError::InvalidProration)
        ));
        let _ = Decimal::ZERO;
    }
}

#[cfg(test)]
mod overtime_tests {
    use crate::engine::{OvertimeHours, PayrollError, PayrollInput, compute};
    use crate::rules::{
        BackPayRule, Contribution, ContributionBase, OvertimeRule, OvertimeTier, RoundingMode,
        RuleSet, TaxRule,
    };
    use rust_decimal::Decimal;
    use rust_decimal_macros::dec;

    fn tier(code: &str, m: Decimal) -> OvertimeTier {
        OvertimeTier {
            code: code.into(),
            label: format!("HS {code}"),
            multiplier: m,
        }
    }

    fn rules(ot: OvertimeRule) -> RuleSet {
        RuleSet {
            rounding_scale: 2,
            rounding_mode: RoundingMode::HalfUp,
            employee_contributions: vec![Contribution {
                code: "C".into(),
                label: "C".into(),
                rate: dec!(0.10),
                base: ContributionBase::Gross,
                ceiling: None,
                floor_to_minimum_wage: false,
            }],
            employer_contributions: vec![],
            tax_base_after_employee_contributions: false,
            tax: Some(TaxRule {
                code: "T".into(),
                label: "T".into(),
                brackets: vec![crate::rules::Bracket {
                    upto: None,
                    rate: dec!(0.20),
                }],
                family_reduction: None,
                max_rate_of_base: None,
                round_to_multiple: None,
            }),
            back_pay: BackPayRule::default(),
            fx: Default::default(),
            proration: Default::default(),
            overtime: ot,
            loans: Default::default(),
        }
    }

    fn cfg() -> OvertimeRule {
        OvertimeRule {
            tiers: vec![tier("A", dec!(1.5)), tier("B", dec!(2))],
            monthly_hours_divisor: Some(dec!(200)),
            max_hours_per_month: Some(dec!(20)),
            excluded_from_contributions: false,
            excluded_from_tax: false,
        }
    }

    fn input(hours: &[(&str, Decimal)]) -> PayrollInput {
        PayrollInput {
            base_salary: dec!(2000),
            allowances: vec![],
            deductions: vec![],
            dependents: 0,
            minimum_wage: None,
            period: None,
            back_pays: vec![],
            conversion: None,
            presence: None,
            overtime: hours
                .iter()
                .enumerate()
                .map(|(i, (t, h))| OvertimeHours {
                    id: i.to_string(),
                    tier: (*t).into(),
                    hours: *h,
                })
                .collect(),
        }
    }

    #[test]
    fn hours_are_paid_at_the_configured_hourly_rate_and_multiplier() {
        // Taux horaire 2000 / 200 = 10 ; palier A : 4 h × 10 × 1,5 = 60 ; palier B : 2 h × 10 × 2 = 40.
        let r = compute(&input(&[("A", dec!(4)), ("B", dec!(2))]), &rules(cfg())).unwrap();
        let by = |c: &str| r.lines.iter().find(|l| l.code == c).unwrap().amount;
        assert_eq!((by("HS_A"), by("HS_B")), (dec!(60), dec!(40)));
        assert_eq!(r.gross, dec!(2100));
        assert_eq!(r.total_employee_contributions, dec!(210));
        assert_eq!(r.tax_base, dec!(2100));
    }

    #[test]
    fn exclusions_from_contributions_and_tax_are_configurable() {
        let mut c = cfg();
        c.excluded_from_contributions = true;
        c.excluded_from_tax = true;
        let r = compute(&input(&[("A", dec!(4))]), &rules(c)).unwrap();
        assert_eq!(r.gross, dec!(2060));
        assert_eq!(r.total_employee_contributions, dec!(200)); // 10 % de 2 000
        assert_eq!(r.tax_base, dec!(2000));
    }

    #[test]
    fn nothing_is_assumed_when_the_rule_set_has_no_configuration() {
        // Aucun diviseur, aucun palier : refus explicite.
        let e = compute(&input(&[("A", dec!(1))]), &rules(OvertimeRule::default())).unwrap_err();
        assert!(matches!(e, PayrollError::InvalidOvertime(_)), "{e}");
        // Sans heures saisies, une configuration vide ne gêne pas.
        assert!(compute(&input(&[]), &rules(OvertimeRule::default())).is_ok());
        // Palier inconnu, heures non positives, plafond dépassé.
        for hours in [
            vec![("Z", dec!(1))],
            vec![("A", dec!(0))],
            vec![("A", dec!(12)), ("B", dec!(9))],
        ] {
            let e = compute(&input(&hours), &rules(cfg())).unwrap_err();
            assert!(matches!(e, PayrollError::InvalidOvertime(_)), "{hours:?}");
        }
        let _ = Decimal::ZERO;
    }

    #[test]
    fn hourly_rate_uses_the_full_monthly_salary_not_the_prorated_one() {
        let mut rs = rules(cfg());
        rs.proration.mode = crate::rules::ProrationMode::CalendarDays;
        let mut i = input(&[("A", dec!(4))]);
        i.presence = Some((16, 31));
        let r = compute(&i, &rs).unwrap();
        assert_eq!(
            r.lines.iter().find(|l| l.code == "HS_A").unwrap().amount,
            dec!(60)
        );
    }
}

#[cfg(test)]
mod loan_tests {
    use super::*;
    use crate::rules::{LoanRule, RoundingMode, RuleSet};
    use rust_decimal_macros::dec;

    fn rules(cap: Option<Decimal>) -> RuleSet {
        RuleSet {
            rounding_scale: 2,
            rounding_mode: RoundingMode::HalfUp,
            employee_contributions: vec![],
            employer_contributions: vec![],
            tax_base_after_employee_contributions: false,
            tax: None,
            back_pay: Default::default(),
            fx: Default::default(),
            proration: Default::default(),
            overtime: Default::default(),
            loans: LoanRule {
                max_share_of_net: cap,
            },
        }
    }
    fn input(amount: Decimal) -> PayrollInput {
        PayrollInput {
            base_salary: dec!(1000),
            allowances: vec![],
            deductions: vec![Deduction {
                code: "LOAN_X".into(),
                label: "Prêt".into(),
                amount,
            }],
            dependents: 0,
            minimum_wage: None,
            period: Some((2026, 5)),
            back_pays: vec![],
            conversion: None,
            presence: None,
            overtime: vec![],
        }
    }

    #[test]
    fn loan_cap_is_only_applied_when_configured() {
        // Sans limite paramétrée : aucune limite supposée.
        assert_eq!(
            compute(&input(dec!(900)), &rules(None)).unwrap().net,
            dec!(100.00)
        );
        // Limite 30 % de 1 000 = 300.
        assert!(compute(&input(dec!(300)), &rules(Some(dec!(0.3)))).is_ok());
        let e = compute(&input(dec!(300.01)), &rules(Some(dec!(0.3)))).unwrap_err();
        assert!(matches!(e, PayrollError::LoanCapExceeded(..)), "{e}");
    }
}
