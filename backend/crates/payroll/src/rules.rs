use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoundingMode {
    /// Arrondi commercial (0,5 vers le haut).
    HalfUp,
    /// Arrondi bancaire.
    HalfEven,
    /// Troncature.
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContributionBase {
    /// Salaire brut (base + indemnités).
    Gross,
    /// Salaire de base uniquement.
    BaseSalary,
}

/// Cotisation à taux, avec plafond de base facultatif.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Contribution {
    pub code: String,
    pub label: String,
    pub rate: Decimal,
    pub base: ContributionBase,
    /// Plafond de la base de calcul (même période que la paie). `None` = sans plafond.
    #[serde(default)]
    pub ceiling: Option<Decimal>,
    /// Si vrai et si un minimum salarial est connu pour l'employé, la base ne peut pas lui être inférieure
    /// (appliqué avant le plafond).
    #[serde(default)]
    pub floor_to_minimum_wage: bool,
}

/// Tranche d'un barème progressif. `upto = None` : dernière tranche (sans borne).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bracket {
    pub upto: Option<Decimal>,
    pub rate: Decimal,
}

/// Réduction d'impôt pour personnes à charge : `rate_per_dependent` × min(personnes, `max_dependents`)
/// appliqué à l'impôt calculé sur la fraction de l'assiette ne dépassant pas `applies_up_to`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FamilyReduction {
    pub rate_per_dependent: Decimal,
    pub max_dependents: u32,
    /// Borne haute de l'assiette sur laquelle la réduction s'applique (`None` = toute l'assiette).
    #[serde(default)]
    pub applies_up_to: Option<Decimal>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TaxRule {
    pub code: String,
    pub label: String,
    /// Barème exprimé pour la période de paie (ex. mensuel). Les bornes sont croissantes.
    pub brackets: Vec<Bracket>,
    /// Réduction pour personnes à charge, appliquée à l'impôt progressif (facultative).
    #[serde(default)]
    pub family_reduction: Option<FamilyReduction>,
    /// Plafond de l'impôt exprimé en fraction de l'assiette (ex. 0.30), appliqué après la réduction (facultatif).
    #[serde(default)]
    pub max_rate_of_base: Option<Decimal>,
    /// Arrondi final de l'impôt au multiple indiqué (ex. 100), mode d'arrondi du jeu de règles (facultatif).
    #[serde(default)]
    pub round_to_multiple: Option<Decimal>,
}

fn one() -> u32 {
    1
}
fn yes() -> bool {
    true
}

/// Traitement des rappels de salaire dont la période d'origine appartient à un exercice fiscal antérieur.
/// Par défaut `block` : aucun calcul n'est fait tant que le jeu de règles (versionné, approuvé à deux)
/// ne précise pas le traitement applicable. MySuite n'en suppose aucun.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum PriorYearTreatment {
    /// Refuse le calcul : le traitement fiscal doit d'abord être défini et approuvé.
    #[default]
    Block,
    /// Même traitement que les rappels de l'exercice courant (assiette du mois de paiement).
    CurrentMonth,
    /// Impôt distinct au taux indiqué, hors barème progressif ; le rappel reste dans le brut.
    SeparateRate {
        rate: Decimal,
        /// Si faux, le rappel est exclu de l'assiette des cotisations.
        #[serde(default = "yes")]
        contributions_apply: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BackPayRule {
    /// Premier mois de l'exercice fiscal (1 = janvier).
    #[serde(default = "one")]
    pub fiscal_year_start_month: u32,
    #[serde(default)]
    pub prior_fiscal_year: PriorYearTreatment,
}

impl Default for BackPayRule {
    fn default() -> Self {
        Self {
            fiscal_year_start_month: 1,
            prior_fiscal_year: PriorYearTreatment::Block,
        }
    }
}

/// Taux de change versionnés avec le jeu de règles : `rates["USD"] = 2300` signifie
/// 1 USD = 2300 unités de la devise de paie (celle de la société). Aucun taux n'est supposé :
/// sans taux pour une devise, le calcul est refusé.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FxRule {
    #[serde(default)]
    pub rates: std::collections::BTreeMap<String, Decimal>,
}

/// Méthode de prorata pour les mois incomplets (entrée ou sortie en cours de mois).
/// Aucune méthode légale n'est supposée : elle est choisie dans le jeu de règles (versionné, approuvé).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProrationMode {
    /// Pas de prorata : le mois est payé en entier.
    #[default]
    None,
    /// Jours calendaires présents / jours du mois.
    CalendarDays,
    /// Jours calendaires présents / `fixed_days` (ex. 30), plafonné à 1.
    FixedDays,
}

fn thirty() -> u32 {
    30
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProrationRule {
    #[serde(default)]
    pub mode: ProrationMode,
    /// Diviseur du mode `fixed_days`.
    #[serde(default = "thirty")]
    pub fixed_days: u32,
    /// Si vrai (défaut), les indemnités récurrentes sont proratisées comme le salaire de base.
    #[serde(default = "yes")]
    pub prorate_allowances: bool,
}

impl Default for ProrationRule {
    fn default() -> Self {
        Self {
            mode: ProrationMode::None,
            fixed_days: 30,
            prorate_allowances: true,
        }
    }
}

/// Palier d'heures supplémentaires : code, libellé et coefficient de majoration (ex. 1,3 = +30 %).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OvertimeTier {
    pub code: String,
    pub label: String,
    /// Multiplicateur du taux horaire (strictement positif).
    pub multiplier: Decimal,
}

/// Heures supplémentaires : entièrement paramétrables, aucun palier ni coefficient n'est supposé.
/// Sans palier ni diviseur horaire, toute saisie d'heures supplémentaires est refusée au calcul.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct OvertimeRule {
    #[serde(default)]
    pub tiers: Vec<OvertimeTier>,
    /// Taux horaire = salaire de base mensuel complet / diviseur (ex. nombre d'heures mensuelles).
    #[serde(default)]
    pub monthly_hours_divisor: Option<Decimal>,
    /// Plafond d'heures supplémentaires par mois et par employé, tous paliers confondus (facultatif).
    #[serde(default)]
    pub max_hours_per_month: Option<Decimal>,
    /// Si vrai, les heures supplémentaires sont exclues de l'assiette des cotisations.
    #[serde(default)]
    pub excluded_from_contributions: bool,
    /// Si vrai, les heures supplémentaires sont exclues de l'assiette de l'impôt.
    #[serde(default)]
    pub excluded_from_tax: bool,
}

/// Avances et prêts : retenues sur salaire. Aucune limite n'est supposée.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LoanRule {
    /// Part maximale du net avant retenues (brut − cotisations salariales − impôt) que peuvent représenter
    /// ensemble les retenues d'avances et de prêts (codes `LOAN_*`), ex. 0,3 = 30 %. Sans valeur : pas de limite.
    #[serde(default)]
    pub max_share_of_net: Option<Decimal>,
}

/// Jeu de règles complet, versionné par date d'effet côté base de données.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RuleSet {
    pub rounding_scale: u32,
    pub rounding_mode: RoundingMode,
    #[serde(default)]
    pub employee_contributions: Vec<Contribution>,
    #[serde(default)]
    pub employer_contributions: Vec<Contribution>,
    /// Si vrai, l'assiette fiscale = brut − cotisations salariales ; sinon = brut.
    #[serde(default)]
    pub tax_base_after_employee_contributions: bool,
    #[serde(default)]
    pub tax: Option<TaxRule>,
    /// Rappels de salaire : exercice fiscal et traitement des exercices antérieurs.
    #[serde(default)]
    pub back_pay: BackPayRule,
    /// Taux de change vers la devise de paie.
    #[serde(default)]
    pub fx: FxRule,
    /// Prorata des mois incomplets.
    #[serde(default)]
    pub proration: ProrationRule,
    /// Heures supplémentaires (paliers, diviseur, plafond, assiettes).
    #[serde(default)]
    pub overtime: OvertimeRule,
    /// Avances et prêts (limite de retenue).
    #[serde(default)]
    pub loans: LoanRule,
}
