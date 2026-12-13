# Contract: document facts (internal, spec 1690)

Extends `specs/1689-cataloger-trait/contracts/cataloger.md`. Internal; no stability promise.

## A cataloger may
- Return any number of facts with `with_fact(&DECL, value)`, at most one value per declaration.
- Return a fact and nothing else.

## A cataloger may not
- Return a fact whose identifier is not in `DECLARED_FACTS`. Its whole output is discarded with one warning, as for an error.
- Use a fact to pass something to another cataloger. A fact describes the document. (Inputs between catalogers are slice 2c.)

## The dispatcher guarantees
1. A fact is kept with the cataloger that produced it.
2. A failed cataloger contributes no fact.
3. Facts of one declaration are handed out in dispatch order.

## A consumer (today: `read_all`)
- Takes a fact by its declaration, and so by its type.
- Applies the declared rule through `resolve`, or takes every value with `take_fact`.
- Whatever it does not take is returned on `DbScanResult.catalog_facts` as serialised values.

## Declaring a fact
1. A `static` `FactDecl<T>` in the module that owns `T`: identifier, rule, `to_json`.
2. One line in `DECLARED_FACTS`.

## Not in this contract
How a fact becomes a row of an emitted document. In this feature each migrated fact is copied into the named field that carries it today (#1834 follows). Spec 1722 covers it: `specs/1722-document-facts-to-emitters/contracts/document-facts.md`.
