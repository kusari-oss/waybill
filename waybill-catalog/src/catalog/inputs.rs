//! What one cataloger reads from another (spec 1693, #1483).
//!
//! Contract: `specs/1693-cataloger-inputs/contracts/inputs.md`.
//!
//! A cataloger names each input as a producer and a fact
//! ([`Cataloger::inputs`]). Catalogers run in list order and are never
//! reordered: [`admit`] rejects one whose producer is not listed before it.
//! At finalize the dispatcher hands each cataloger exactly the inputs it
//! declared ([`Inputs`]), each in one of three states ([`Input`]).

use std::any::Any;
use std::collections::HashSet;

use super::facts::FactDecl;
use super::failures::CatalogFailure;
use super::{Cataloger, CatalogerId, ClaimKind, Phase, Reason};

/// One input: the fact `fact` as the cataloger `producer` returned it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputDecl {
    pub producer: CatalogerId,
    pub fact: &'static str,
}

/// A declared input, as its consumer finds it.
#[derive(Debug)]
pub enum Input<'a, T> {
    /// The producer returned the fact. An empty value is still present.
    Present(&'a T),
    /// The producer ran and returned no such fact, or the cataloger did not
    /// declare this input.
    NotProduced,
    /// The producer's results are not in the document (it failed, or was
    /// never run). The dispatcher records that this cataloger ran without
    /// the input.
    Unavailable,
}

pub enum State<'a> {
    Present(&'a (dyn Any + Send + Sync)),
    NotProduced,
    Unavailable,
}

/// The inputs one cataloger declared, for one `finalize` call.
pub struct Inputs<'a> {
    pub items: &'a [(&'static str, State<'a>)],
}

impl Inputs<'static> {
    /// No inputs: a context built outside the dispatcher.
    pub const NONE: Inputs<'static> = Inputs { items: &[] };
}

impl<'a> Inputs<'a> {
    /// The input declared with `decl`. A fact the cataloger did not declare
    /// as an input reads as [`Input::NotProduced`] (FR-007).
    pub fn get<T: 'static>(&self, decl: &FactDecl<T>) -> Input<'a, T> {
        match self.items.iter().find(|(id, _)| *id == decl.id) {
            Some((_, State::Present(value))) => match value.downcast_ref::<T>() {
                Some(value) => Input::Present(value),
                None => Input::NotProduced,
            },
            Some((_, State::Unavailable)) => Input::Unavailable,
            Some((_, State::NotProduced)) | None => Input::NotProduced,
        }
    }
}

/// What became of a cataloger by the end of its dispatch (spec 1717). The
/// dispatcher keeps one per cataloger it was given; it is what a consumer's
/// input, a cataloger's or a pass's, is decided from ([`input_state`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatalogerStatus {
    /// Finalized, and nothing it read was missing.
    Ran,
    /// Finalized, but without one of its inputs, or on a value produced so.
    Degraded,
    /// Its results are not in the document: refused, not registered, failed,
    /// or it returned something it did not declare.
    Lost,
    /// The operator deselected it (spec 1703).
    Deselected,
    /// Finalized, but without a deselected cataloger's output.
    DeselectedDegraded,
    /// Not run because an operator flag keeps it out (spec 1718,
    /// `FlagState::kept_out_by`). The operator asked for its absence, as
    /// when nothing is dispatched: its consumers read "not produced".
    KeptOut,
}

/// Whether a consumer can read a producer's output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Availability {
    /// Present if the producer returned the fact, else not produced.
    Readable,
    Unavailable,
}

/// What the consumer's run is recorded with, in C255.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputRecord {
    Nothing,
    /// `input-unavailable`: the producer was lost, or degraded.
    Unavailable,
    /// `input-deselected`: the operator's choice, not a loss.
    Deselected,
}

impl InputRecord {
    pub fn reason(self) -> Option<Reason> {
        match self {
            InputRecord::Nothing => None,
            InputRecord::Unavailable => Some(Reason::InputUnavailable),
            InputRecord::Deselected => Some(Reason::InputDeselected),
        }
    }
}

/// The one input rule (spec 1717, `measurements/input-rule.md`): how a
/// consumer finds a producer of `status`, and what it is recorded with. No
/// status means nothing was dispatched (`--no-package-db`): not produced,
/// and nothing recorded.
pub fn input_state(status: Option<CatalogerStatus>) -> (Availability, InputRecord) {
    match status {
        None | Some(CatalogerStatus::Ran) => (Availability::Readable, InputRecord::Nothing),
        Some(CatalogerStatus::Degraded) => (Availability::Readable, InputRecord::Unavailable),
        Some(CatalogerStatus::DeselectedDegraded) => (Availability::Readable, InputRecord::Deselected),
        Some(CatalogerStatus::Lost) => (Availability::Unavailable, InputRecord::Unavailable),
        Some(CatalogerStatus::Deselected) => (Availability::Unavailable, InputRecord::Deselected),
        Some(CatalogerStatus::KeptOut) => (Availability::Readable, InputRecord::Nothing),
    }
}

/// [`admit_in`] for the tree phase: every list the scan's outer function
/// runs.
pub fn admit<'c>(catalogers: &[&'c dyn Cataloger]) -> (Vec<&'c dyn Cataloger>, Vec<CatalogFailure>) {
    admit_in(Phase::Tree, catalogers)
}

/// The catalogers that can run in `phase`, in list order, and a
/// `registration-failed` record for each that cannot: one declared for the
/// other phase (spec 1700), one that names a producer which is not listed
/// before it (not listed at all, itself, or later), or names one fact
/// twice. A producer that was itself rejected does not reject its
/// consumers; they run without the input.
pub fn admit_in<'c>(
    phase: Phase,
    catalogers: &[&'c dyn Cataloger],
) -> (Vec<&'c dyn Cataloger>, Vec<CatalogFailure>) {
    let mut admitted = Vec::with_capacity(catalogers.len());
    let mut rejected = Vec::new();
    let (in_phase, other): (Vec<&'c dyn Cataloger>, Vec<&'c dyn Cataloger>) =
        catalogers.iter().partition(|c| c.phase() == phase);
    for cataloger in other {
        tracing::warn!(target: "waybill::scan_fs::catalog::inputs",
            cataloger = cataloger.id().as_str(),
            listed_for = ?phase,
            declared = ?cataloger.phase(),
            "cataloger is listed for a phase it does not declare; its results are not in the document",
        );
        rejected.push(CatalogFailure {
            cataloger: cataloger.id().as_str(),
            reason: Reason::RegistrationFailed,
            file: None,
            input: None,
            ecosystems: cataloger.covers().to_vec(),
        });
    }
    let catalogers: &[&'c dyn Cataloger] = &in_phase;
    for (position, cataloger) in catalogers.iter().enumerate() {
        let mut facts = HashSet::new();
        let unmet = cataloger.inputs().iter().find(|input| {
            let earlier = catalogers[..position].iter().any(|c| c.id() == input.producer);
            !earlier || !facts.insert(input.fact)
        });
        // Spec 1696: a claims reader sees the claims of the catalogers
        // before it, so every cataloger that claims is listed before it.
        let late_claimer = cataloger
            .reads_claims()
            .then(|| catalogers[position + 1..].iter().find(|c| c.claims() != ClaimKind::None))
            .flatten();
        if let (None, Some(producer)) = (unmet, late_claimer) {
            tracing::warn!(target: "waybill::scan_fs::catalog::inputs",
                cataloger = cataloger.id().as_str(),
                producer = producer.id().as_str(),
                "cataloger reads path claims and a cataloger that claims is listed after it; its results are not in the document",
            );
            rejected.push(CatalogFailure {
                cataloger: cataloger.id().as_str(),
                reason: Reason::RegistrationFailed,
                file: None,
                input: None,
                ecosystems: cataloger.covers().to_vec(),
            });
            continue;
        }
        let Some(input) = unmet else {
            admitted.push(*cataloger);
            continue;
        };
        tracing::warn!(target: "waybill::scan_fs::catalog::inputs",
            cataloger = cataloger.id().as_str(),
            producer = input.producer.as_str(),
            fact = input.fact,
            "cataloger reads an input whose producer is not listed before it; its results are not in the document",
        );
        rejected.push(CatalogFailure {
            cataloger: cataloger.id().as_str(),
            reason: Reason::RegistrationFailed,
            file: None,
            input: None,
            ecosystems: cataloger.covers().to_vec(),
        });
    }
    (admitted, rejected)
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use crate::catalog::testing::{reads, Behaviour, Synthetic, ID_A, ID_B, ID_C};

    fn ids(list: &[&dyn Cataloger]) -> Vec<CatalogerId> {
        list.iter().map(|c| c.id()).collect()
    }

    fn rejected(failures: &[CatalogFailure]) -> Vec<&str> {
        for f in failures {
            assert_eq!(f.reason, Reason::RegistrationFailed);
            assert_eq!(f.input, None);
        }
        failures.iter().map(|f| f.cataloger).collect()
    }

    #[test]
    fn a_list_with_no_inputs_is_unchanged() {
        let a = Synthetic::new(ID_A, Behaviour::Entries);
        let b = Synthetic::new(ID_B, Behaviour::Entries);
        let (admitted, failures) = admit(&[&b, &a]);
        assert_eq!(ids(&admitted), [ID_B, ID_A]);
        assert!(failures.is_empty());
    }

    /// Spec 1717: the table in `data-model.md` and `input-rule.md`, row by
    /// row. The dispatcher's behaviour for each row is pinned by
    /// `dispatch::tests::inputs`.
    #[test]
    fn s1717_the_input_rule_table() {
        use Availability::{Readable, Unavailable};
        use CatalogerStatus::*;
        let table = [
            (None, Readable, InputRecord::Nothing),
            (Some(Ran), Readable, InputRecord::Nothing),
            (Some(Degraded), Readable, InputRecord::Unavailable),
            (Some(DeselectedDegraded), Readable, InputRecord::Deselected),
            (Some(Lost), Unavailable, InputRecord::Unavailable),
            (Some(Deselected), Unavailable, InputRecord::Deselected),
            // Spec 1718: kept out by a flag, as if nothing were dispatched.
            (Some(KeptOut), Readable, InputRecord::Nothing),
        ];
        for (status, availability, record) in table {
            assert_eq!(input_state(status), (availability, record), "{status:?}");
        }
        assert_eq!(InputRecord::Unavailable.reason(), Some(Reason::InputUnavailable));
        assert_eq!(InputRecord::Deselected.reason(), Some(Reason::InputDeselected));
        assert_eq!(InputRecord::Nothing.reason(), None);
    }

    #[test]
    fn a_producer_listed_first_admits_its_consumer() {
        let a = Synthetic::new(ID_A, Behaviour::Entries).producing("v");
        let b = Synthetic::new(ID_B, Behaviour::Entries).reading(reads(ID_A));
        let (admitted, failures) = admit(&[&a, &b]);
        assert_eq!(ids(&admitted), [ID_A, ID_B]);
        assert!(failures.is_empty());
    }

    #[test]
    fn a_consumer_listed_first_is_rejected_and_its_producer_runs() {
        let a = Synthetic::new(ID_A, Behaviour::Entries).producing("v");
        let b = Synthetic::new(ID_B, Behaviour::Entries).reading(reads(ID_A)).covering(&["npm"]);
        let (admitted, failures) = admit(&[&b, &a]);
        assert_eq!(ids(&admitted), [ID_A]);
        assert_eq!(rejected(&failures), [ID_B.as_str()]);
        assert_eq!(failures[0].ecosystems, ["npm"], "the claim is withheld for what it covers");
    }

    #[test]
    fn a_producer_that_is_not_listed_rejects_its_consumer() {
        let b = Synthetic::new(ID_B, Behaviour::Entries).reading(reads(ID_A));
        let c = Synthetic::new(ID_C, Behaviour::Entries);
        let (admitted, failures) = admit(&[&b, &c]);
        assert_eq!(ids(&admitted), [ID_C]);
        assert_eq!(rejected(&failures), [ID_B.as_str()]);
    }

    #[test]
    fn a_cataloger_cannot_read_its_own_output() {
        let a = Synthetic::new(ID_A, Behaviour::Entries).producing("v").reading(reads(ID_A));
        let (admitted, failures) = admit(&[&a]);
        assert!(admitted.is_empty());
        assert_eq!(rejected(&failures), [ID_A.as_str()]);
    }

    /// Clarification 2: no cycle check is needed. The first of a mutual
    /// pair is rejected; the second is admitted and runs without its input.
    #[test]
    fn a_mutual_pair_rejects_only_the_first() {
        let a = Synthetic::new(ID_A, Behaviour::Entries).producing("a").reading(reads(ID_B));
        let b = Synthetic::new(ID_B, Behaviour::Entries).producing("b").reading(reads(ID_A));
        let (admitted, failures) = admit(&[&a, &b]);
        assert_eq!(ids(&admitted), [ID_B]);
        assert_eq!(rejected(&failures), [ID_A.as_str()]);
    }

    #[test]
    fn a_chain_in_order_is_admitted_and_reversed_keeps_only_its_head() {
        let a = Synthetic::new(ID_A, Behaviour::Entries).producing("a");
        let b = Synthetic::new(ID_B, Behaviour::Entries).producing("b").reading(reads(ID_A));
        let c = Synthetic::new(ID_C, Behaviour::Entries).reading(reads(ID_B));
        let (admitted, failures) = admit(&[&a, &b, &c]);
        assert_eq!(ids(&admitted), [ID_A, ID_B, ID_C]);
        assert!(failures.is_empty());

        let (admitted, failures) = admit(&[&c, &b, &a]);
        assert_eq!(ids(&admitted), [ID_A]);
        assert_eq!(rejected(&failures), [ID_C.as_str(), ID_B.as_str()]);
    }

    #[test]
    fn one_fact_named_twice_is_rejected() {
        let twice: &'static [InputDecl] = Box::leak(Box::new([reads(ID_A)[0], reads(ID_A)[0]]));
        let a = Synthetic::new(ID_A, Behaviour::Entries).producing("v");
        let b = Synthetic::new(ID_B, Behaviour::Entries).reading(twice);
        let (admitted, failures) = admit(&[&a, &b]);
        assert_eq!(ids(&admitted), [ID_A]);
        assert_eq!(rejected(&failures), [ID_B.as_str()]);
    }

    // ---- Spec 1696: claims (contracts/claims.md item 9) ----

    #[test]
    fn a_claims_reader_after_every_producer_is_admitted() {
        let a = Synthetic::new(ID_A, Behaviour::OsClaims);
        let b = Synthetic::new(ID_B, Behaviour::EveryKind);
        let c = Synthetic::new(ID_C, Behaviour::Entries).reading_claims();
        let (admitted, failures) = admit(&[&a, &b, &c]);
        assert_eq!(ids(&admitted), [ID_A, ID_B, ID_C]);
        assert!(failures.is_empty());
    }

    #[test]
    fn a_claims_reader_with_one_producer_after_it_is_rejected() {
        let a = Synthetic::new(ID_A, Behaviour::OsClaims);
        let b = Synthetic::new(ID_B, Behaviour::Entries).reading_claims();
        let c = Synthetic::new(ID_C, Behaviour::EveryKind);
        let (admitted, failures) = admit(&[&a, &b, &c]);
        assert_eq!(ids(&admitted), [ID_A, ID_C]);
        assert_eq!(rejected(&failures), [ID_B.as_str()]);
    }

    #[test]
    fn a_claims_reader_with_no_producer_listed_is_admitted() {
        let a = Synthetic::new(ID_A, Behaviour::Entries);
        let b = Synthetic::new(ID_B, Behaviour::Entries).reading_claims();
        let (admitted, failures) = admit(&[&b, &a]);
        assert_eq!(ids(&admitted), [ID_B, ID_A]);
        assert!(failures.is_empty());
    }

    /// Two claims readers do not reject each other.
    #[test]
    fn two_claims_readers_in_a_row_are_admitted() {
        let a = Synthetic::new(ID_A, Behaviour::OsClaims);
        let b = Synthetic::new(ID_B, Behaviour::Entries).reading_claims();
        let c = Synthetic::new(ID_C, Behaviour::Entries).reading_claims();
        let (admitted, failures) = admit(&[&a, &b, &c]);
        assert_eq!(ids(&admitted), [ID_A, ID_B, ID_C]);
        assert!(failures.is_empty());
    }
}
