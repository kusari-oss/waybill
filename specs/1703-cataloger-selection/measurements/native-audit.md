# Native constructs for "which catalogers ran" (FR-004, Principle V)

Read from the schemas vendored at `waybill-cli/tests/fixtures/schemas/` and the specifications they implement.

| Format | Construct | What it says | Fits? |
|---|---|---|---|
| CycloneDX 1.6 | `metadata.tools.components` | "The tool(s) used in the creation, enrichment, and validation of the BOM." / "A list of software and hardware components used as tools." | **No.** A cataloger is a module of waybill, with no version or supplier of its own. Listing 43 modules as tool components claims 43 tools, and would change what every consumer that identifies the generator from `metadata.tools` reads. It also cannot say that a cataloger was left out. |
| CycloneDX 1.6 | `metadata.tools.services` | "services used as tools … microservices, function-as-a-service, … intra-process services" | No, for the same reasons. |
| CycloneDX 1.6 | `compositions[].aggregate` | completeness of an assembly or dependency set: `complete`, `incomplete`, `unknown`, … | **Yes, for the consequence**: a deselected cataloger's ecosystems become `incomplete` (spec FR-009a, existing machinery). It cannot name the catalogers. |
| SPDX 2.3 | `creationInfo.creators` (`Tool: <name>-<version>`) | "Identify who (or what, in the case of a tool) created the SPDX document" | No. Same objection as `metadata.tools`, and the field is a free string per creator. |
| SPDX 3.0.1 | `CreationInfo.createdUsing` → `Tool` elements | the tools used to create an element | No. `Tool` has only `Element` properties (no version semantics beyond name), and one `Tool` per cataloger would be 43 elements claiming to be tools. |

## Decision

- **No native construct records the set of catalogers, or a choice to leave one out.** The record is a new document-scope row, `waybill:catalogers-selected`, emitted the way C255 is (CycloneDX `metadata.properties`, SPDX 2.3 and SPDX 3 document annotations), with a mapping row and extractors.
- **The consequence uses native fields:** compositions (`incomplete`) through spec 1677's coverage decision, as research R2 planned.
