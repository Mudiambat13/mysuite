//! Moteur de paie MySuite : déterministe, pur (sans E/S), testable.
//!
//! Aucun taux ni seuil légal n'est codé ici : tout vient d'un [`RuleSet`]
//! versionné fourni par l'appelant. Tous les montants sont des `Decimal`.

mod engine;
mod rules;

pub use engine::{
    Allowance, BackPay, Conversion, Deduction, LineKind, OvertimeHours, PayLine, PayrollError,
    PayrollInput, PayrollResult, compute, convert_amount,
};
pub use rules::{
    BackPayRule, Bracket, Contribution, ContributionBase, FamilyReduction, FxRule, LoanRule,
    OvertimeRule, OvertimeTier, PriorYearTreatment, ProrationMode, ProrationRule, RoundingMode,
    RuleSet, TaxRule,
};
