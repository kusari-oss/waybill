//! Per-catalog-row extractor table (milestone 013 T004–T009).
//!
//! One entry per `CatalogRow` whose Classification has at least
//! one Present format. Each entry carries three extractor
//! closures (CDX, SPDX 2.3, SPDX 3) returning the normalized set
//! of "observable values" for that datum in the format's output,
//! plus a `Directionality` flag (SymmetricEqual vs.
//! CdxSubsetOfSpdx).
//!
//! When a new catalog row lands in `docs/reference/sbom-format-mapping.md`,
//! a corresponding entry MUST be added to [`EXTRACTORS`] —
//! `every_catalog_row_has_an_extractor` (in tests) fires
//! otherwise. Per spec FR-005a / clarification Q2: the catalog
//! is the source of truth; the extractor table is the executable
//! interpretation; mismatches surface at the pre-PR gate.
//!
//! ## Milestone 076 — `subject:` + per-component `--component-id`
//!
//! Both new identifier surfaces ride **standards-native carriers** per
//! Constitution Principle V (native-precedence) and therefore do NOT
//! introduce new catalog rows:
//!
//! - **`subject:` document-level identifier** (built-in scheme, fifth
//!   in the registry): emits via the same CDX
//!   `metadata.component.externalReferences[type:attestation]` carrier
//!   as milestone 073's `attestation:` identifiers, plus SPDX 2.3
//!   main-module `Package.externalRefs[PERSISTENT-ID]` (via existing
//!   milestone-073 logic) + redundant `creationInfo.creators[]` text
//!   line, plus SPDX 3 `SpdxDocument.externalIdentifier[]`. No
//!   `waybill:*` annotation introduced. The CDX externalReferences
//!   union with milestone 073's `attestation:` IRI emissions is
//!   distinguishable by `url` shape (digest vs IRI).
//!
//! - **Per-component user-defined identifiers** (via
//!   `--component-id <PURL>=<scheme>:<value>`): emit via CDX
//!   `components[].properties[]` (matching waybill's existing
//!   per-component property emission pattern), SPDX 2.3
//!   `Package.externalRefs[PERSISTENT-ID]`, and SPDX 3
//!   `Element.externalIdentifier[]`. These are NOT envelope-wrapped
//!   under `waybill:identifiers` (C47); they ride the native
//!   per-component identifier carriers directly. No catalog row
//!   needed — the surfaces are already type-checked at the format-
//!   shape level by each format's existing schema-validation tests.
//!
//! See `specs/076-subject-component-ids/contracts/{subject-identifier,
//! per-component-id}.md` for the per-format wire contracts.

mod cdx;
mod common;
mod crypto;
pub use common::derivation_parity_projection;
mod spdx2;
mod spdx3;

pub use common::{
    canonicalize_for_compare, extract_mikebom_annotation_values, walk_cdx_components,
    walk_spdx23_packages, walk_spdx3_packages, Directionality, ParityExtractor,
};

use cdx::{
    c10_cdx, c11_cdx, c12_cdx, c13_cdx, c14_cdx, c15_cdx, c16_cdx, c17_cdx, c18_cdx, c19_cdx,
    c1_cdx, c20_cdx, c21_cdx, c22_cdx, c23_cdx, c24_cdx, c25_cdx, c26_cdx, c27_cdx, c28_cdx,
    c29_cdx, c2_cdx, c30_cdx, c31_cdx, c32_cdx, c33_cdx, c34_cdx, c35_cdx, c36_cdx, c37_cdx,
    c38_cdx, c39_cdx, c3_cdx, c40_cdx, c41_cdx, c42_cdx, c45_cdx, c46_cdx, c47_cdx, c48_cdx, c49_cdx, c4_cdx, c50_cdx, c51_cdx, c52_cdx, c53_cdx, c54_cdx, c55_cdx, c56_cdx, c57_cdx, c58_cdx, c59_cdx, c5_cdx, c60_cdx, c61_cdx, c62_cdx, c63_cdx, c64_cdx, c65_cdx, c66_cdx, c67_cdx, c68_cdx, c69_cdx, c70_cdx, c71_cdx, c72_cdx, c73_cdx, c74_cdx, c75_cdx, c76_cdx, c77_cdx, c78_cdx, c79_cdx, c7_cdx, c80_cdx, c81_cdx, c82_cdx, c83_cdx, c84_cdx, c85_cdx, c86_cdx, c87_cdx, c88_cdx, c8_cdx, c91_cdx, c92_cdx, c93_cdx, c94_cdx, c95_cdx, c96_cdx, c97_cdx, c98_cdx, c99_cdx, c100_cdx, c101_cdx, c102_cdx, c103_cdx, c104_cdx, c105_cdx, c106_cdx, c107_cdx, c108_cdx, c109_cdx, c110_cdx, c111_cdx, c112_cdx, c113_cdx, c114_cdx, c115_cdx, c116_cdx, c117_cdx, c118_cdx, c119_cdx, c120_cdx, c121_cdx, c122_cdx, c123_cdx, c124_cdx, c130_cdx, c131_cdx, c132_cdx, c133_cdx, c134_cdx, c135_cdx, c136_cdx, c137_cdx, c138_cdx, c139_cdx, c140_cdx, c141_cdx, c142_cdx, c143_cdx, c144_cdx, c145_cdx, c146_cdx, c147_cdx, c148_cdx, c149_cdx, c150_cdx, c151_cdx, c152_cdx, c153_cdx, c154_cdx, c155_cdx, c156_cdx, c157_cdx, c158_cdx, c159_cdx, c160_cdx, c161_cdx, c162_cdx, c163_cdx, c164_cdx, c165_cdx, c166_cdx, c167_cdx, c168_cdx, c169_cdx, c170_cdx, c171_cdx, c172_cdx, c173_cdx, c174_cdx, c175_cdx, c176_cdx, c177_cdx, c178_cdx, c179_cdx, c180_cdx, c181_cdx, c182_cdx, c183_cdx, c184_cdx, c185_cdx, c186_cdx, c187_cdx, c188_cdx, c189_cdx, c190_cdx, c191_cdx, c192_cdx, c193_cdx, c194_cdx, c195_cdx, c196_cdx, c197_cdx, c198_cdx, c199_cdx, c200_cdx, c201_cdx, c202_cdx, c203_cdx, c204_cdx, c205_cdx, c206_cdx, c207_cdx, c208_cdx, c209_cdx, c210_cdx, c211_cdx, c212_cdx, c213_cdx, c214_cdx, c215_cdx, c216_cdx, c217_cdx, c218_cdx, c219_cdx, c220_cdx, c221_cdx, c222_cdx, c223_cdx, c224_cdx, c225_cdx, c226_cdx, c227_cdx, c228_cdx, c229_cdx, c230_cdx, c231_cdx, c232_cdx, c233_cdx, c234_cdx, c235_cdx, c236_cdx, c237_cdx, c238_cdx, c239_cdx, c240_cdx, c241_cdx, c242_cdx, c243_cdx, c244_cdx, c245_cdx, c246_cdx, c247_cdx, c248_cdx, c249_cdx, c250_cdx, c251_cdx, c252_cdx, c253_cdx, c254_cdx, c257_cdx, c258_cdx, c259_cdx, c260_cdx, c261_cdx, c255_cdx, c256_cdx, c262_cdx, c263_cdx, c264_cdx, c265_cdx, c266_cdx, c267_cdx, c268_cdx, c269_cdx, c270_cdx, c271_cdx, c272_cdx, c273_cdx, c274_cdx, c275_cdx, c276_cdx, c277_cdx, c278_cdx, c279_cdx, c280_cdx, c281_cdx, c282_cdx, c283_cdx, c284_cdx, c285_cdx, c286_cdx, c287_cdx, c288_cdx, c289_cdx, c290_cdx, c291_cdx, c292_cdx, c293_cdx, c294_cdx, c295_cdx, c296_cdx, c297_cdx, c298_cdx, c299_cdx, c300_cdx, c301_cdx, c302_cdx, c303_cdx, c304_cdx, c305_cdx, c306_cdx, c307_cdx, c308_cdx, c309_cdx, c310_cdx, c311_cdx, c312_cdx, c313_cdx, c314_cdx, c315_cdx, c316_cdx, c317_cdx, c318_cdx, c319_cdx, c320_cdx, c321_cdx, c322_cdx, c323_cdx, c324_cdx, c325_cdx, c326_cdx, c327_cdx, c328_cdx, c331_cdx, c332_cdx, c333_cdx, c335_cdx, c336_cdx, c337_cdx, c338_cdx, c339_cdx, c340_cdx, c341_cdx, c342_cdx, c343_cdx, c344_cdx, c345_cdx, c346_cdx, c347_cdx, c348_cdx, c349_cdx, c350_cdx, c9_cdx, cdx_containment, cdx_provides,
    cdx_attestation, cdx_binary_role, cdx_cpe, cdx_dev_deps, cdx_distribution, cdx_documentation, cdx_issue_tracker, cdx_hashes, cdx_homepage, cdx_licenses_concluded,
    cdx_first_author, cdx_licenses_declared, cdx_name, cdx_purl, cdx_root, cdx_runtime_deps, cdx_supplier, cdx_vcs,
    cdx_version, d1_cdx, d2_cdx, e1_cdx, f1_cdx, g1_cdx, g5_cdx,
};
use common::empty;
use spdx2::{
    c10_spdx23, c11_spdx23, c12_spdx23, c13_spdx23, c14_spdx23, c15_spdx23, c16_spdx23,
    c17_spdx23, c18_spdx23, c19_spdx23, c1_spdx23, c20_spdx23, c21_spdx23, c22_spdx23,
    c23_spdx23, c24_spdx23, c25_spdx23, c26_spdx23, c27_spdx23, c28_spdx23, c29_spdx23, c2_spdx23,
    c30_spdx23, c31_spdx23, c32_spdx23, c33_spdx23, c34_spdx23, c35_spdx23, c36_spdx23, c37_spdx23,
    c38_spdx23, c39_spdx23, c3_spdx23, c40_spdx23, c41_spdx23, c42_spdx23, c45_spdx23, c46_spdx23, c47_spdx23, c48_spdx23, c49_spdx23, c4_spdx23, c50_spdx23, c51_spdx23, c52_spdx23, c53_spdx23, c54_spdx23, c55_spdx23, c56_spdx23, c57_spdx23, c58_spdx23, c59_spdx23, c5_spdx23, c60_spdx23, c61_spdx23, c62_spdx23, c63_spdx23, c64_spdx23, c65_spdx23, c66_spdx23, c67_spdx23, c68_spdx23, c69_spdx23, c70_spdx23, c71_spdx23, c72_spdx23, c73_spdx23, c74_spdx23, c75_spdx23, c76_spdx23, c77_spdx23, c78_spdx23, c79_spdx23, c7_spdx23, c80_spdx23, c81_spdx23, c82_spdx23, c83_spdx23, c84_spdx23, c85_spdx23, c86_spdx23, c87_spdx23, c88_spdx23, c8_spdx23, c91_spdx23, c92_spdx23, c93_spdx23, c94_spdx23, c95_spdx23, c96_spdx23, c97_spdx23, c98_spdx23, c99_spdx23, c100_spdx23, c101_spdx23, c102_spdx23, c103_spdx23, c104_spdx23, c105_spdx23, c106_spdx23, c107_spdx23, c108_spdx23, c109_spdx23, c110_spdx23, c111_spdx23, c112_spdx23, c113_spdx23, c114_spdx23, c115_spdx23, c116_spdx23, c117_spdx23, c118_spdx23, c119_spdx23, c120_spdx23, c121_spdx23, c122_spdx23, c123_spdx23, c124_spdx23, c130_spdx23, c131_spdx23, c132_spdx23, c133_spdx23, c134_spdx23, c135_spdx23, c136_spdx23, c137_spdx23, c138_spdx23, c139_spdx23, c140_spdx23, c141_spdx23, c142_spdx23, c143_spdx23, c144_spdx23, c145_spdx23, c146_spdx23, c147_spdx23, c148_spdx23, c149_spdx23, c150_spdx23, c151_spdx23, c152_spdx23, c153_spdx23, c154_spdx23, c155_spdx23, c156_spdx23, c157_spdx23, c158_spdx23, c159_spdx23, c160_spdx23, c161_spdx23, c162_spdx23, c163_spdx23, c164_spdx23, c165_spdx23, c166_spdx23, c167_spdx23, c168_spdx23, c169_spdx23, c170_spdx23, c171_spdx23, c172_spdx23, c173_spdx23, c174_spdx23, c175_spdx23, c176_spdx23, c177_spdx23, c178_spdx23, c179_spdx23, c180_spdx23, c181_spdx23, c182_spdx23, c183_spdx23, c184_spdx23, c185_spdx23, c186_spdx23, c187_spdx23, c188_spdx23, c189_spdx23, c190_spdx23, c191_spdx23, c192_spdx23, c193_spdx23, c194_spdx23, c195_spdx23, c196_spdx23, c197_spdx23, c198_spdx23, c199_spdx23, c200_spdx23, c201_spdx23, c202_spdx23, c203_spdx23, c204_spdx23, c205_spdx23, c206_spdx23, c207_spdx23, c208_spdx23, c209_spdx23, c210_spdx23, c211_spdx23, c212_spdx23, c213_spdx23, c214_spdx23, c215_spdx23, c216_spdx23, c217_spdx23, c218_spdx23, c219_spdx23, c220_spdx23, c221_spdx23, c222_spdx23, c223_spdx23, c224_spdx23, c225_spdx23, c226_spdx23, c227_spdx23, c228_spdx23, c229_spdx23, c230_spdx23, c231_spdx23, c232_spdx23, c233_spdx23, c234_spdx23, c235_spdx23, c236_spdx23, c237_spdx23, c238_spdx23, c239_spdx23, c240_spdx23, c241_spdx23, c242_spdx23, c243_spdx23, c244_spdx23, c245_spdx23, c246_spdx23, c247_spdx23, c248_spdx23, c249_spdx23, c250_spdx23, c251_spdx23, c252_spdx23, c253_spdx23, c254_spdx23, c257_spdx23, c258_spdx23, c259_spdx23, c260_spdx23, c261_spdx23, c255_spdx23, c256_spdx23, c262_spdx23, c263_spdx23, c264_spdx23, c265_spdx23, c266_spdx23, c267_spdx23, c268_spdx23, c269_spdx23, c270_spdx23, c271_spdx23, c272_spdx23, c273_spdx23, c274_spdx23, c275_spdx23, c276_spdx23, c277_spdx23, c278_spdx23, c279_spdx23, c280_spdx23, c281_spdx23, c282_spdx23, c283_spdx23, c284_spdx23, c285_spdx23, c286_spdx23, c287_spdx23, c288_spdx23, c289_spdx23, c290_spdx23, c291_spdx23, c292_spdx23, c293_spdx23, c294_spdx23, c295_spdx23, c296_spdx23, c297_spdx23, c298_spdx23, c299_spdx23, c300_spdx23, c301_spdx23, c302_spdx23, c303_spdx23, c304_spdx23, c305_spdx23, c306_spdx23, c307_spdx23, c308_spdx23, c309_spdx23, c310_spdx23, c311_spdx23, c312_spdx23, c313_spdx23, c314_spdx23, c315_spdx23, c316_spdx23, c317_spdx23, c318_spdx23, c319_spdx23, c320_spdx23, c321_spdx23, c322_spdx23, c323_spdx23, c324_spdx23, c325_spdx23, c326_spdx23, c327_spdx23, c328_spdx23, c331_spdx23, c332_spdx23, c333_spdx23, c335_spdx23, c336_spdx23, c337_spdx23, c338_spdx23, c339_spdx23, c340_spdx23, c341_spdx23, c342_spdx23, c343_spdx23, c344_spdx23, c345_spdx23, c346_spdx23, c347_spdx23, c348_spdx23, c349_spdx23, c350_spdx23, spdx23_provides,
    c9_spdx23, d1_spdx23, d2_spdx23, e1_spdx23, f1_spdx23, g1_spdx23, g5_spdx23, spdx23_containment,
    spdx23_attestation, spdx23_binary_role, spdx23_cpe, spdx23_dev_deps, spdx23_distribution, spdx23_documentation, spdx23_issue_tracker, spdx23_hashes, spdx23_homepage,
    spdx23_licenses_concluded, spdx23_licenses_declared, spdx23_name, spdx23_purl, spdx23_root,
    spdx23_first_author, spdx23_runtime_deps, spdx23_supplier, spdx23_vcs, spdx23_version,
};
use spdx3::{
    c10_spdx3, c11_spdx3, c12_spdx3, c13_spdx3, c14_spdx3, c15_spdx3, c16_spdx3, c17_spdx3,
    c18_spdx3, c19_spdx3, c1_spdx3, c20_spdx3, c21_spdx3, c22_spdx3, c23_spdx3, c24_spdx3,
    c25_spdx3, c26_spdx3, c27_spdx3, c28_spdx3, c29_spdx3, c2_spdx3, c30_spdx3, c31_spdx3,
    c32_spdx3, c33_spdx3, c34_spdx3, c35_spdx3, c36_spdx3, c37_spdx3, c38_spdx3, c39_spdx3, c40_spdx3,
    c41_spdx3, c42_spdx3, c45_spdx3, c46_spdx3, c47_spdx3, c48_spdx3, c49_spdx3, c3_spdx3, c4_spdx3, c50_spdx3, c51_spdx3, c52_spdx3, c53_spdx3, c54_spdx3, c55_spdx3, c56_spdx3, c57_spdx3, c58_spdx3, c59_spdx3, c5_spdx3, c60_spdx3, c61_spdx3, c62_spdx3, c63_spdx3, c64_spdx3, c65_spdx3, c66_spdx3, c67_spdx3, c68_spdx3, c69_spdx3, c70_spdx3, c71_spdx3, c72_spdx3, c73_spdx3, c74_spdx3, c75_spdx3, c76_spdx3, c77_spdx3, c78_spdx3, c79_spdx3, c7_spdx3, c80_spdx3, c81_spdx3, c82_spdx3, c83_spdx3, c84_spdx3, c85_spdx3, c86_spdx3, c87_spdx3, c88_spdx3, c8_spdx3, c91_spdx3, c92_spdx3, c93_spdx3, c94_spdx3, c95_spdx3, c96_spdx3, c97_spdx3, c98_spdx3, c99_spdx3, c100_spdx3, c101_spdx3, c102_spdx3, c103_spdx3, c104_spdx3, c105_spdx3, c106_spdx3, c107_spdx3, c108_spdx3, c109_spdx3, c110_spdx3, c111_spdx3, c112_spdx3, c113_spdx3, c114_spdx3, c115_spdx3, c116_spdx3, c117_spdx3, c118_spdx3, c119_spdx3, c120_spdx3, c121_spdx3, c122_spdx3, c123_spdx3, c124_spdx3, c130_spdx3, c131_spdx3, c132_spdx3, c133_spdx3, c134_spdx3, c135_spdx3, c136_spdx3, c137_spdx3, c138_spdx3, c139_spdx3, c140_spdx3, c141_spdx3, c142_spdx3, c143_spdx3, c144_spdx3, c145_spdx3, c146_spdx3, c147_spdx3, c148_spdx3, c149_spdx3, c150_spdx3, c151_spdx3, c152_spdx3, c153_spdx3, c154_spdx3, c155_spdx3, c156_spdx3, c157_spdx3, c158_spdx3, c159_spdx3, c160_spdx3, c161_spdx3, c162_spdx3, c163_spdx3, c164_spdx3, c165_spdx3, c166_spdx3, c167_spdx3, c168_spdx3, c169_spdx3, c170_spdx3, c171_spdx3, c172_spdx3, c173_spdx3, c174_spdx3, c175_spdx3, c176_spdx3, c177_spdx3, c178_spdx3, c179_spdx3, c180_spdx3, c181_spdx3, c182_spdx3, c183_spdx3, c184_spdx3, c185_spdx3, c186_spdx3, c187_spdx3, c188_spdx3, c189_spdx3, c190_spdx3, c191_spdx3, c192_spdx3, c193_spdx3, c194_spdx3, c195_spdx3, c196_spdx3, c197_spdx3, c198_spdx3, c199_spdx3, c200_spdx3, c201_spdx3, c202_spdx3, c203_spdx3, c204_spdx3, c205_spdx3, c206_spdx3, c207_spdx3, c208_spdx3, c209_spdx3, c210_spdx3, c211_spdx3, c212_spdx3, c213_spdx3, c214_spdx3, c215_spdx3, c216_spdx3, c217_spdx3, c218_spdx3, c219_spdx3, c220_spdx3, c221_spdx3, c222_spdx3, c223_spdx3, c224_spdx3, c225_spdx3, c226_spdx3, c227_spdx3, c228_spdx3, c229_spdx3, c230_spdx3, c231_spdx3, c232_spdx3, c233_spdx3, c234_spdx3, c235_spdx3, c236_spdx3, c237_spdx3, c238_spdx3, c239_spdx3, c240_spdx3, c241_spdx3, c242_spdx3, c243_spdx3, c244_spdx3, c245_spdx3, c246_spdx3, c247_spdx3, c248_spdx3, c249_spdx3, c250_spdx3, c251_spdx3, c252_spdx3, c253_spdx3, c254_spdx3, c257_spdx3, c258_spdx3, c259_spdx3, c260_spdx3, c261_spdx3, c255_spdx3, c256_spdx3, c262_spdx3, c263_spdx3, c264_spdx3, c265_spdx3, c266_spdx3, c267_spdx3, c268_spdx3, c269_spdx3, c270_spdx3, c271_spdx3, c272_spdx3, c273_spdx3, c274_spdx3, c275_spdx3, c276_spdx3, c277_spdx3, c278_spdx3, c279_spdx3, c280_spdx3, c281_spdx3, c282_spdx3, c283_spdx3, c284_spdx3, c285_spdx3, c286_spdx3, c287_spdx3, c288_spdx3, c289_spdx3, c290_spdx3, c291_spdx3, c292_spdx3, c293_spdx3, c294_spdx3, c295_spdx3, c296_spdx3, c297_spdx3, c298_spdx3, c299_spdx3, c300_spdx3, c301_spdx3, c302_spdx3, c303_spdx3, c304_spdx3, c305_spdx3, c306_spdx3, c307_spdx3, c308_spdx3, c309_spdx3, c310_spdx3, c311_spdx3, c312_spdx3, c313_spdx3, c314_spdx3, c315_spdx3, c316_spdx3, c317_spdx3, c318_spdx3, c319_spdx3, c320_spdx3, c321_spdx3, c322_spdx3, c323_spdx3, c324_spdx3, c325_spdx3, c326_spdx3, c327_spdx3, c328_spdx3, c331_spdx3, c332_spdx3, c333_spdx3, c335_spdx3, c336_spdx3, c337_spdx3, c338_spdx3, c339_spdx3, c340_spdx3, c341_spdx3, c342_spdx3, c343_spdx3, c344_spdx3, c345_spdx3, c346_spdx3, c347_spdx3, c348_spdx3, c349_spdx3, c350_spdx3, spdx3_provides, c9_spdx3, d1_spdx3, d2_spdx3,
    e1_spdx3, f1_spdx3, g1_spdx3, g5_spdx3, spdx3_attestation, spdx3_binary_role, spdx3_documentation, spdx3_issue_tracker, spdx3_containment, spdx3_cpe, spdx3_dev_deps,
    spdx3_distribution, spdx3_hashes, spdx3_homepage, spdx3_licenses_concluded,
    spdx3_licenses_declared, spdx3_name, spdx3_purl, spdx3_root, spdx3_runtime_deps,
    spdx3_first_author, spdx3_supplier, spdx3_vcs, spdx3_version,
};

// All extractor functions live in the per-format submodules
// (cdx.rs / spdx2.rs / spdx3.rs) as of milestone 022. mod.rs
// owns only the `EXTRACTORS` table that wires them together,
// the public re-exports (above), and the structural tests
// (below). The G/H rows that don't have format-specific business
// logic route through `common::empty` (was `g_empty` pre-022;
// collapsed since the two sentinels did the same thing).

// ============================================================
// EXTRACTORS table — keyed by row id, sorted alphabetically.
// ============================================================

/// F1's marker: the document carries VEX, natively or through the OpenVEX
/// sidecar it references (m1068).
pub(super) const VEX_PRESENT: &str = "__vex_present__";

use crate::parity::catalog::Scope;

pub static EXTRACTORS: &[ParityExtractor] = &[
    // Section A — Core identity
    ParityExtractor { row_id: "A1",  label: "PURL",                    cdx: cdx_purl,        spdx23: spdx23_purl,        spdx3: spdx3_purl,        directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "A2",  label: "name",                    cdx: cdx_name,        spdx23: spdx23_name,        spdx3: spdx3_name,        directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "A3",  label: "version",                 cdx: cdx_version,     spdx23: spdx23_version,     spdx3: spdx3_version,     directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "A4",  label: "supplier",                cdx: cdx_supplier,    spdx23: spdx23_supplier,    spdx3: spdx3_supplier,    directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // A5 author (spec 1988): the first author, which SPDX 2.3's one
    // `originator` carries; CycloneDX and SPDX 3 carry the whole list.
    ParityExtractor { row_id: "A5",  label: "author",                  cdx: cdx_first_author, spdx23: spdx23_first_author, spdx3: spdx3_first_author, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "A6",  label: "hashes",                  cdx: cdx_hashes,      spdx23: spdx23_hashes,      spdx3: spdx3_hashes,      directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "A7",  label: "license — declared",      cdx: cdx_licenses_declared,  spdx23: spdx23_licenses_declared,  spdx3: spdx3_licenses_declared,  directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "A8",  label: "license — concluded",     cdx: cdx_licenses_concluded, spdx23: spdx23_licenses_concluded, spdx3: spdx3_licenses_concluded, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "A9",  label: "external ref — homepage", cdx: cdx_homepage,    spdx23: spdx23_homepage,    spdx3: spdx3_homepage,    directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "A10", label: "external ref — VCS",      cdx: cdx_vcs,         spdx23: spdx23_vcs,         spdx3: spdx3_vcs,         directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "A11", label: "external ref — distribution", cdx: cdx_distribution, spdx23: spdx23_distribution, spdx3: spdx3_distribution, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "A12", label: "CPE",                     cdx: cdx_cpe,         spdx23: spdx23_cpe,         spdx3: spdx3_cpe,         directional: Directionality::CdxSubsetOfSpdx, order_sensitive: false, scope: Scope::Component },
    // Milestone 104: per-component role (Application / SharedLibrary
    // / Object / Other) emitted into each format's native
    // component-type field. SymmetricEqual: all three formats must
    // agree component-by-component per FR-008.
    ParityExtractor { row_id: "A13", label: "binary-reader role",     cdx: cdx_binary_role, spdx23: spdx23_binary_role, spdx3: spdx3_binary_role, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // #799: the m776 reference kinds with no scalar slot on an SPDX 3
    // package, carried in its externalRef[].
    ParityExtractor { row_id: "A14", label: "external ref — issue tracker", cdx: cdx_issue_tracker, spdx23: spdx23_issue_tracker, spdx3: spdx3_issue_tracker, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "A15", label: "external ref — documentation", cdx: cdx_documentation, spdx23: spdx23_documentation, spdx3: spdx3_documentation, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "A16", label: "external ref — attestation",   cdx: cdx_attestation,   spdx23: spdx23_attestation,   spdx3: spdx3_attestation,   directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Section B — Graph structure
    ParityExtractor { row_id: "B1",  label: "dependency edge (runtime)", cdx: cdx_runtime_deps, spdx23: spdx23_runtime_deps, spdx3: spdx3_runtime_deps, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Relationship },
    // Spec 1976 (#2020): a cargo edge is typed by the manifest section that
    // declares it, so SPDX can carry a dev edge into a component another
    // member ships (runtime). CycloneDX scopes components, not edges (#1701),
    // and states only edges into non-runtime targets: every one of those must
    // be in both SPDX documents.
    ParityExtractor { row_id: "B2",  label: "dependency edge (dev)",   cdx: cdx_dev_deps,    spdx23: spdx23_dev_deps,    spdx3: spdx3_dev_deps,    directional: Directionality::CdxSubsetOfSpdx, order_sensitive: false, scope: Scope::Relationship },
    ParityExtractor { row_id: "B3",  label: "nested containment",      cdx: cdx_containment, spdx23: spdx23_containment, spdx3: spdx3_containment, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Relationship },
    // B4 image/filesystem root: each format encodes the root
    // PURL with format-specific name-sanitization (CDX preserves
    // the raw image tag `waybill-perf:latest@0.0.0`; SPDX 2.3
    // substitutes `:` → `_` per SPDXID rules; SPDX 3 substitutes
    // `:` → `-` per the stricter Element-name rules). The root
    // concept is the same datum across formats — presence-only
    // enforcement.
    ParityExtractor { row_id: "B4",  label: "image / filesystem root", cdx: cdx_root,        spdx23: spdx23_root,        spdx3: spdx3_root,        directional: Directionality::PresenceOnly, order_sensitive: false, scope: Scope::Relationship },
    ParityExtractor { row_id: "B5",  label: "provides edge",           cdx: cdx_provides,    spdx23: spdx23_provides,    spdx3: spdx3_provides,    directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Relationship },
    ParityExtractor { row_id: "B6",  label: "crypto provides edge",    cdx: crypto::b6_cdx,  spdx23: crypto::b6_spdx,    spdx3: crypto::b6_spdx,    directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Relationship },
    // Section C — waybill-specific annotations
    ParityExtractor { row_id: "C1",  label: "waybill:source-type",     cdx: c1_cdx,  spdx23: c1_spdx23,  spdx3: c1_spdx3,  directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C2",  label: "waybill:source-connection-ids", cdx: c2_cdx,  spdx23: c2_spdx23,  spdx3: c2_spdx3,  directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C3",  label: "waybill:deps-dev-match",  cdx: c3_cdx,  spdx23: c3_spdx23,  spdx3: c3_spdx3,  directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C4",  label: "waybill:evidence-kind",   cdx: c4_cdx,  spdx23: c4_spdx23,  spdx3: c4_spdx3,  directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C5",  label: "waybill:sbom-tier",       cdx: c5_cdx,  spdx23: c5_spdx23,  spdx3: c5_spdx3,  directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C7",  label: "waybill:co-owned-by",     cdx: c7_cdx,  spdx23: c7_spdx23,  spdx3: c7_spdx3,  directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C8",  label: "waybill:shade-relocation", cdx: c8_cdx, spdx23: c8_spdx23, spdx3: c8_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C9",  label: "waybill:npm-role",        cdx: c9_cdx,  spdx23: c9_spdx23,  spdx3: c9_spdx3,  directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C10", label: "waybill:binary-class",    cdx: c10_cdx, spdx23: c10_spdx23, spdx3: c10_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C11", label: "waybill:binary-stripped", cdx: c11_cdx, spdx23: c11_spdx23, spdx3: c11_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C12", label: "waybill:linkage-kind",    cdx: c12_cdx, spdx23: c12_spdx23, spdx3: c12_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C13", label: "waybill:buildinfo-status", cdx: c13_cdx, spdx23: c13_spdx23, spdx3: c13_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C14", label: "waybill:detected-go",     cdx: c14_cdx, spdx23: c14_spdx23, spdx3: c14_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C15", label: "waybill:binary-packed",   cdx: c15_cdx, spdx23: c15_spdx23, spdx3: c15_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C16", label: "waybill:confidence",      cdx: c16_cdx, spdx23: c16_spdx23, spdx3: c16_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C17", label: "waybill:raw-version",     cdx: c17_cdx, spdx23: c17_spdx23, spdx3: c17_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C18", label: "waybill:source-files",    cdx: c18_cdx, spdx23: c18_spdx23, spdx3: c18_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // C19 cpe-candidates: CDX serializes the candidates as a
    // pipe-separated single-property string with single-backslash
    // PURL-escapes (`github.com\/foo`); SPDX serializes as an
    // array-valued envelope with double-backslash escapes
    // (`github.com\\\\/foo` in the wire form). The atomic CPEs
    // are the same datum but the per-format escape conventions
    // differ; presence-only enforcement keeps the parity check
    // honest about the shared emission across formats without
    // tripping on the cosmetic escaping difference.
    ParityExtractor { row_id: "C19", label: "waybill:cpe-candidates",  cdx: c19_cdx, spdx23: c19_spdx23, spdx3: c19_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C20", label: "waybill:requirement-ranges", cdx: c20_cdx, spdx23: c20_spdx23, spdx3: c20_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C21", label: "waybill:generation-context", cdx: c21_cdx, spdx23: c21_spdx23, spdx3: c21_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // C22: CDX serializes the missing-field set as a comma-joined
    // string property; SPDX serializes as an annotation with a
    // real JSON-array-valued envelope. The atomic atoms differ —
    // CDX cannot losslessly emit a JSON array via a property's
    // `value` (CDX 1.6 properties are stringly-typed). Both carry
    // the same datum; presence-only enforcement reflects the
    // shape gap.
    ParityExtractor { row_id: "C22", label: "waybill:os-release-missing-fields", cdx: c22_cdx, spdx23: c22_spdx23, spdx3: c22_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C23", label: "waybill:trace-integrity-*", cdx: c23_cdx, spdx23: c23_spdx23, spdx3: c23_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Section C continued — milestone 023 ELF identity (CDX/SPDX
    // emitted via the extra_annotations bag in entry.rs::make_file_level_component;
    // catalog rows defined in docs/reference/sbom-format-mapping.md C24-C26).
    ParityExtractor { row_id: "C24", label: "waybill:elf-build-id",      cdx: c24_cdx, spdx23: c24_spdx23, spdx3: c24_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C25", label: "waybill:elf-runpath",       cdx: c25_cdx, spdx23: c25_spdx23, spdx3: c25_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C26", label: "waybill:elf-debuglink",     cdx: c26_cdx, spdx23: c26_spdx23, spdx3: c26_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Section C continued — milestone 025 Go VCS metadata (CDX/SPDX
    // emitted via the extra_annotations bag in
    // go_binary.rs::build_vcs_annotations on the main-module entry
    // only; catalog rows in docs/reference/sbom-format-mapping.md C27-C29).
    ParityExtractor { row_id: "C27", label: "waybill:go-vcs-revision",   cdx: c27_cdx, spdx23: c27_spdx23, spdx3: c27_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C28", label: "waybill:go-vcs-time",       cdx: c28_cdx, spdx23: c28_spdx23, spdx3: c28_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C29", label: "waybill:go-vcs-modified",   cdx: c29_cdx, spdx23: c29_spdx23, spdx3: c29_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // C30-C32 — Mach-O binary identity (milestone 024). Emitted via
    // the extra_annotations bag in
    // binary/entry.rs::build_macho_identity_annotations on the
    // file-level Mach-O component; catalog rows in
    // docs/reference/sbom-format-mapping.md C30-C32).
    ParityExtractor { row_id: "C30", label: "waybill:macho-uuid",        cdx: c30_cdx, spdx23: c30_spdx23, spdx3: c30_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C31", label: "waybill:macho-rpath",       cdx: c31_cdx, spdx23: c31_spdx23, spdx3: c31_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C32", label: "waybill:macho-min-os",      cdx: c32_cdx, spdx23: c32_spdx23, spdx3: c32_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // C33-C35 — PE binary identity (milestone 028). Emitted via the
    // extra_annotations bag in
    // binary/entry.rs::build_pe_identity_annotations on the file-level
    // PE component; catalog rows in
    // docs/reference/sbom-format-mapping.md C33-C35.
    ParityExtractor { row_id: "C33", label: "waybill:pe-pdb-id",         cdx: c33_cdx, spdx23: c33_spdx23, spdx3: c33_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C34", label: "waybill:pe-machine",        cdx: c34_cdx, spdx23: c34_spdx23, spdx3: c34_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C35", label: "waybill:pe-subsystem",      cdx: c35_cdx, spdx23: c35_spdx23, spdx3: c35_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // C36 — cargo-auditable cross-link (milestone 029). Emitted via
    // the extra_annotations bag in
    // binary/entry.rs::build_cargo_auditable_cross_link on the
    // file-level Rust binary component (5th amortization-proof
    // consumer of the milestone-023 bag); catalog row in
    // docs/reference/sbom-format-mapping.md C36.
    ParityExtractor { row_id: "C36", label: "waybill:detected-cargo-auditable", cdx: c36_cdx, spdx23: c36_spdx23, spdx3: c36_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // C37-C39 — Mach-O codesign metadata (milestone 030). Emitted via
    // the extra_annotations bag in
    // binary/entry.rs::build_macho_identity_annotations on the
    // file-level Mach-O component (6th amortization-proof consumer
    // of the milestone-023 bag); catalog rows in
    // docs/reference/sbom-format-mapping.md C37-C39.
    ParityExtractor { row_id: "C37", label: "waybill:macho-codesign-identifier", cdx: c37_cdx, spdx23: c37_spdx23, spdx3: c37_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C38", label: "waybill:macho-codesign-flags",      cdx: c38_cdx, spdx23: c38_spdx23, spdx3: c38_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C39", label: "waybill:macho-codesign-team-id",    cdx: c39_cdx, spdx23: c39_spdx23, spdx3: c39_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // C40 — component-role classifier (milestone 048). Filesystem-
    // position-classified role: `build-tool`, `language-runtime`, or
    // (when no heuristic matches) absent. Emitted via the
    // extra_annotations bag in
    // resolve/deduplicator.rs::classify_component_roles after
    // dedup; catalog row in
    // docs/reference/sbom-format-mapping.md C40.
    ParityExtractor { row_id: "C40", label: "waybill:component-role",            cdx: c40_cdx, spdx23: c40_spdx23, spdx3: c40_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // C41 — not-linked classifier (milestone 050). Set on Go
    // source-tier components (from go.sum) when a Go binary is also
    // present in the rootfs AND the binary's BuildInfo does NOT
    // confirm the component as linked. Set in
    // package_db::mod::apply_go_linked_filter via the
    // extra_annotations bag, propagated to ResolvedComponent via
    // scan_fs::mod's PackageDbEntry → ResolvedComponent conversion,
    // then surfaced identically across CDX/SPDX 2.3/SPDX 3 by the
    // generic extra_annotations serializer paths. See
    // docs/reference/sbom-format-mapping.md C41.
    ParityExtractor { row_id: "C41", label: "waybill:not-linked",                cdx: c41_cdx, spdx23: c41_spdx23, spdx3: c41_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // C42 — `waybill:lifecycle-scope` (milestone 052/part-2). Was
    // `CdxOnly` on the reasoning that SPDX carries scope on its typed
    // edges (B2); that fails for a scoped component nothing depends on,
    // so since #1148 all three formats carry the annotation.
    ParityExtractor { row_id: "C42", label: "waybill:lifecycle-scope",           cdx: c42_cdx, spdx23: c42_spdx23, spdx3: c42_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // C44 removed in milestone 170 (closes #500-follow-up + #516). The
    // milestone-061 Go-scoped emission carried the same key as the
    // milestone-158 universal C104 emission; the duplicate caused
    // undefined consumer behavior. C104 is now the sole owner of
    // `waybill:graph-completeness`; Go-specific transitive-edge status
    // lives at C110 `waybill:go-transitive-coverage`.
    // C45 — per-component orphan-reason (milestone 061, closes #119).
    // SymmetricEqual: open-enum string on each orphan component;
    // absent on non-orphans (three-state semantics).
    ParityExtractor { row_id: "C45", label: "waybill:orphan-reason",             cdx: c45_cdx, spdx23: c45_spdx23, spdx3: c45_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // C46 — `waybill:source-document-binding` per-component cross-tier
    // binding (milestone 072 PR-A T008). The JSON-encoded
    // `SourceDocumentBinding` payload (algo, source_doc_id, hash,
    // strength, reason) MUST be byte-identical across CDX
    // `properties[].value` (string-encoded JSON) and SPDX 2.3 / SPDX 3
    // envelope `value` (real JSON object). The milestone-071
    // `canonicalize_atomic_values` helper handles the
    // string-encoded-JSON-vs-real-JSON-object equivalence so
    // SymmetricEqual is the correct directionality. Only emitted on
    // `waybill:sbom-tier: build` or `deployed` components — source-tier
    // SBOMs do NOT carry this row's signal (per
    // `contracts/source-document-binding-annotation.md` C-1).
    ParityExtractor { row_id: "C46", label: "waybill:source-document-binding",   cdx: c46_cdx, spdx23: c46_spdx23, spdx3: c46_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // C47 — `waybill:identifiers` document-level user-defined
    // identifiers (milestone 073). On CDX + SPDX 2.3 the
    // annotation envelope's `value` is a sorted-by-(scheme,value) JSON
    // array of `{scheme, value, source_label?}` objects (user-defined
    // schemes only — built-in schemes ride standards-native carriers
    // per FR-005 and never appear under this row). On SPDX 3 the
    // user-defined identifiers ride `Element.externalIdentifier[]`
    // natively per `contracts/identifiers-annotation.md` C-1
    // SPDX 3 — `c47_spdx3` reaches into the native carrier and
    // canonicalizes the same `{scheme, value}` payload shape, filtering
    // out the 4 built-in schemes so SymmetricEqual holds across
    // formats.
    ParityExtractor { row_id: "C47", label: "waybill:identifiers",               cdx: c47_cdx, spdx23: c47_spdx23, spdx3: c47_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // C48 — `waybill:resolver-step` per-component go-resolver-step
    // provenance discriminator (milestone 091, closes #174). Three-state
    // semantics: present with value `go-sum-fallback` on Go components
    // reached via step 5 of the resolver ladder; absent on components
    // reached via the higher-fidelity steps 1–3. SymmetricEqual across
    // formats — every Go component carrying the annotation appears in
    // all three carriers; the absent set is the same across formats too.
    ParityExtractor { row_id: "C48", label: "waybill:resolver-step",             cdx: c48_cdx, spdx23: c48_spdx23, spdx3: c48_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Milestone 098 — Build-tier provenance signals (compiler/linker
    // stamps from ELF `.comment`, Mach-O `LC_BUILD_VERSION`, PE
    // `IMAGE_OPTIONAL_HEADER.MajorLinkerVersion`/`MinorLinkerVersion`).
    // No native equivalent in CDX 1.6 / SPDX 2.3 / SPDX 3 (Constitution V
    // audit per milestone-098 research §1); `waybill:*` namespace
    // justified, mirroring the milestone-023/024/028 identity helpers.
    ParityExtractor { row_id: "C49", label: "waybill:elf-compiler-stamps",       cdx: c49_cdx, spdx23: c49_spdx23, spdx3: c49_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: true, scope: Scope::Component },
    ParityExtractor { row_id: "C50", label: "waybill:macho-build-version",       cdx: c50_cdx, spdx23: c50_spdx23, spdx3: c50_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C51", label: "waybill:macho-build-tools",         cdx: c51_cdx, spdx23: c51_spdx23, spdx3: c51_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: true, scope: Scope::Component },
    ParityExtractor { row_id: "C52", label: "waybill:pe-linker-version",         cdx: c52_cdx, spdx23: c52_spdx23, spdx3: c52_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C53", label: "waybill:download-url",              cdx: c53_cdx, spdx23: c53_spdx23, spdx3: c53_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C54", label: "waybill:bazel-archive-name",        cdx: c54_cdx, spdx23: c54_spdx23, spdx3: c54_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C55", label: "waybill:source-mechanism",          cdx: c55_cdx, spdx23: c55_spdx23, spdx3: c55_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C56", label: "waybill:also-detected-via",         cdx: c56_cdx, spdx23: c56_spdx23, spdx3: c56_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C57", label: "waybill:build-reference",           cdx: c57_cdx, spdx23: c57_spdx23, spdx3: c57_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C58", label: "waybill:fingerprint-corpus-sha",    cdx: c58_cdx, spdx23: c58_spdx23, spdx3: c58_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C59", label: "waybill:fingerprint-confidence",    cdx: c59_cdx, spdx23: c59_spdx23, spdx3: c59_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // C60 — `waybill:build-inclusion` (milestone 112). Open-enum
    // `unknown` / `not-needed` build-participation marker. Parity
    // bridge on the SPDX side (no native excluded-scope field in
    // SPDX 2.3; SPDX 3 `LifecycleScopeType` has no excluded/unknown
    // value). SymmetricEqual — every component carrying the marker
    // appears in all three carriers with the same value.
    ParityExtractor { row_id: "C60", label: "waybill:build-inclusion",            cdx: c60_cdx, spdx23: c60_spdx23, spdx3: c60_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // C61 — `waybill:build-inclusion-derivation` (milestone 112).
    // Provenance discriminator naming the evidence source for a C60
    // `not-needed` verdict (value: `go-mod-why`). Rides the
    // extra_annotations bag → property / annotation in all three
    // formats. SymmetricEqual.
    ParityExtractor { row_id: "C61", label: "waybill:build-inclusion-derivation", cdx: c61_cdx, spdx23: c61_spdx23, spdx3: c61_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // C62 — `waybill:lifecycle-scope-derivation` (test-closure
    // propagation fix + milestone 112). Open-enum
    // `test-only-closure` / `go-mod-why` on graph-derived
    // test-scoped components. Rides the extra_annotations bag in all
    // three formats (the scope itself is native on SPDX 3 but the
    // derivation is not). SymmetricEqual.
    ParityExtractor { row_id: "C62", label: "waybill:lifecycle-scope-derivation", cdx: c62_cdx, spdx23: c62_spdx23, spdx3: c62_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Milestone 113: envelope-level transparency annotation listing
    // user-supplied directory-exclusion entries. Absent when no
    // exclusions in effect (FR-003 byte-identity preserved).
    ParityExtractor { row_id: "C63", label: "waybill:exclude-path",              cdx: c63_cdx, spdx23: c63_spdx23, spdx3: c63_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Milestone 116: per-main-module-component declaration of produced
    // binary names. Consumed by the cross-tier `--bind-to-source` flow
    // for automatic `pkg:generic/<name>` ↔ ecosystem-PURL aliasing. The
    // value is a JSON-array string in CDX; the SPDX paths wrap it via
    // the same `MikebomAnnotationCommentV1` envelope as the milestone-
    // 072 binding envelope. SymmetricEqual — same component carries the
    // same value list across all three formats.
    ParityExtractor { row_id: "C64", label: "waybill:produces-binaries",         cdx: c64_cdx, spdx23: c64_spdx23, spdx3: c64_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Milestone 119 (#326): three new annotation keys for the
    // operator-supplied `--supplement-cdx` supplement merge.
    //
    // C65 — `waybill:source-tier = "declared"`: value-set extension on
    // the existing per-component key. Reuses the same property name;
    // value-agnostic extraction sees the new "declared" value
    // transparently.
    //
    // C66 — `waybill:supplement-cdx`: envelope-level provenance
    // recording the operator-supplied supplement file's verbatim path
    // + sha256. Pattern parallels C63 (exclude-path).
    //
    // C67 — `waybill:assertion-conflict`: per-component conflict-record
    // annotation; repeatable conflicts accumulate into a JSON-encoded
    // array under the same property key. Pattern parallels C64
    // (produces-binaries) in storage shape (JSON-array string value).
    //
    // All three are SymmetricEqual — the same value rides every
    // format's envelope.
    ParityExtractor { row_id: "C65", label: "waybill:source-tier (declared)",    cdx: c65_cdx, spdx23: c65_spdx23, spdx3: c65_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C66", label: "waybill:supplement-cdx",            cdx: c66_cdx, spdx23: c66_spdx23, spdx3: c66_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C67", label: "waybill:assertion-conflict",        cdx: c67_cdx, spdx23: c67_spdx23, spdx3: c67_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Milestone 122 (#???): C68 `waybill:kmp-source-set` — per-component
    // Kotlin Multiplatform source-set provenance. JSON-encoded array of
    // source-set names; SymmetricEqual across CDX + SPDX 2.3 + SPDX 3.
    ParityExtractor { row_id: "C68", label: "waybill:kmp-source-set",             cdx: c68_cdx, spdx23: c68_spdx23, spdx3: c68_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Milestone 127 (#366 + #367): C69 `waybill:root-selection-heuristic`
    // — envelope-level signal naming the heuristic + confidence that
    // elected the BOM subject. SymmetricEqual across CDX + SPDX 2.3 +
    // SPDX 3. Emitted only when the new ladder fired AND the auto-pick
    // fell through past at least one detected main-module.
    ParityExtractor { row_id: "C69", label: "waybill:root-selection-heuristic",   cdx: c69_cdx, spdx23: c69_spdx23, spdx3: c69_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Milestone 128 (yocto recipe enrich): C70..C86 — Yocto/OpenEmbedded
    // source-tier annotation family. All component-scope. SymmetricEqual
    // across CDX + SPDX 2.3 + SPDX 3 per FR-013 + plan.md §5.
    ParityExtractor { row_id: "C70", label: "waybill:srcrev",                     cdx: c70_cdx, spdx23: c70_spdx23, spdx3: c70_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C71", label: "waybill:src-uri",                    cdx: c71_cdx, spdx23: c71_spdx23, spdx3: c71_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C72", label: "waybill:srcrev-by-machine",          cdx: c72_cdx, spdx23: c72_spdx23, spdx3: c72_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C73", label: "waybill:yocto-layer",                cdx: c73_cdx, spdx23: c73_spdx23, spdx3: c73_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C74", label: "waybill:yocto-layer-version",        cdx: c74_cdx, spdx23: c74_spdx23, spdx3: c74_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C75", label: "waybill:yocto-layer-series",         cdx: c75_cdx, spdx23: c75_spdx23, spdx3: c75_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C76", label: "waybill:bbappend-applied",           cdx: c76_cdx, spdx23: c76_spdx23, spdx3: c76_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C77", label: "waybill:depends-unresolved",         cdx: c77_cdx, spdx23: c77_spdx23, spdx3: c77_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C78", label: "waybill:rdepends-unresolved",        cdx: c78_cdx, spdx23: c78_spdx23, spdx3: c78_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C79", label: "waybill:yocto-unexpanded-vars",      cdx: c79_cdx, spdx23: c79_spdx23, spdx3: c79_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C80", label: "waybill:yocto-license-closed",       cdx: c80_cdx, spdx23: c80_spdx23, spdx3: c80_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C81", label: "waybill:yocto-description",          cdx: c81_cdx, spdx23: c81_spdx23, spdx3: c81_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C82", label: "waybill:src-uri-local-only",         cdx: c82_cdx, spdx23: c82_spdx23, spdx3: c82_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C83", label: "waybill:yocto-class-extend",         cdx: c83_cdx, spdx23: c83_spdx23, spdx3: c83_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C84", label: "waybill:yocto-overrides-merged",     cdx: c84_cdx, spdx23: c84_spdx23, spdx3: c84_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C85", label: "waybill:yocto-recipe-name",          cdx: c85_cdx, spdx23: c85_spdx23, spdx3: c85_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C86", label: "waybill:yocto-recipe-version",       cdx: c86_cdx, spdx23: c86_spdx23, spdx3: c86_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C87", label: "waybill:assembly-version-informational-stripped", cdx: c87_cdx, spdx23: c87_spdx23, spdx3: c87_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C88", label: "waybill:layer-digest",                            cdx: c88_cdx, spdx23: c88_spdx23, spdx3: c88_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C91", label: "waybill:component-tier",                          cdx: c91_cdx, spdx23: c91_spdx23, spdx3: c91_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C92", label: "waybill:file-paths",                              cdx: c92_cdx, spdx23: c92_spdx23, spdx3: c92_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C93", label: "waybill:file-inventory-skipped-oversize",         cdx: c93_cdx, spdx23: c93_spdx23, spdx3: c93_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C94", label: "waybill:file-inventory-skipped-special-files",    cdx: c94_cdx, spdx23: c94_spdx23, spdx3: c94_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C95", label: "waybill:file-inventory-unreadable",               cdx: c95_cdx, spdx23: c95_spdx23, spdx3: c95_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C96", label: "waybill:file-paths-truncated",                    cdx: c96_cdx, spdx23: c96_spdx23, spdx3: c96_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C97", label: "waybill:file-inventory-mode",                     cdx: c97_cdx, spdx23: c97_spdx23, spdx3: c97_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C98", label: "waybill:license-concluded-source",                cdx: c98_cdx, spdx23: c98_spdx23, spdx3: c98_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Milestone 134 (closes #125): divergent-PURL detection.
    // C99 per-component property + C100 document-scope summary.
    // Both KEEP-NO-NATIVE per research.md R1 — no CDX 1.6 / SPDX 2.3
    // / SPDX 3.0.1 native field expresses "same identity, divergent
    // content" semantics. PresenceOnly directionality on C99 because
    // CDX stringifies the structured value (single property's
    // `value` field is stringly-typed in CDX 1.6) while SPDX 2.3/3
    // carry the value as a real JSON object inside the envelope;
    // the underlying datum is identical but the per-format
    // serialization shape differs in a way that the canonicalize
    // helper cannot bridge cleanly. Same shape mismatch on C100.
    ParityExtractor { row_id: "C99",  label: "waybill:duplicate-purl-divergent",  cdx: c99_cdx,  spdx23: c99_spdx23,  spdx3: c99_spdx3,  directional: Directionality::PresenceOnly, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C100", label: "waybill:purl-collisions-detected", cdx: c100_cdx, spdx23: c100_spdx23, spdx3: c100_spdx3, directional: Directionality::PresenceOnly, order_sensitive: false, scope: Scope::Document },
    // Milestone 147 (closes Trivy-comparison orphan gap): npm
    // peerDependencies emit as DEPENDS_ON edges; the
    // `waybill:peer-edge-targets` annotation lists the PURLs of
    // peer-driven edges so consumers can filter the install-vs-
    // functional distinction. SymmetricEqual directionality —
    // the JSON-array shape round-trips byte-equivalently across
    // all three formats because the BTreeSet collection yields
    // alphabetically-sorted PURL strings (research §A) and the
    // milestone-145 envelope shape carries arrays natively in
    // SPDX 2.3 / SPDX 3 envelopes.
    ParityExtractor { row_id: "C101", label: "waybill:peer-edge-targets",        cdx: c101_cdx, spdx23: c101_spdx23, spdx3: c101_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Milestone 149 (closes #151): the `waybill:demoted-from-main-module`
    // annotation marks library-typed components in `components[]` that
    // were preserved from the manifest-derived main-module after a
    // milestone-077 root-override + the new `--preserve-manifest-main-module`
    // opt-in flag fired. SymmetricEqual directionality — the boolean
    // string "true" round-trips byte-equivalently across CDX
    // `properties[]`, SPDX 2.3 envelope annotation, and SPDX 3 envelope
    // annotation. Constitution Principle V parity-bridging audit at
    // `docs/reference/sbom-format-mapping.md` C102 (6 rejected
    // native-field alternatives enumerated).
    ParityExtractor { row_id: "C102", label: "waybill:demoted-from-main-module", cdx: c102_cdx, spdx23: c102_spdx23, spdx3: c102_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Milestone 155: preserves original casing of a find_package() name
    // after PURL-lowercase normalization. Per-component property/annotation
    // in all three formats. See `docs/reference/sbom-format-mapping.md`
    // C103.
    ParityExtractor { row_id: "C103", label: "waybill:cmake-find-package-name", cdx: c103_cdx, spdx23: c103_spdx23, spdx3: c103_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Milestone 158 (closes #492): C104/C105 — document-scope graph-
    // completeness signal. C104 carries the three-value string
    // (`complete` | `partial` | `unknown`); C105 carries the
    // human-readable reason (present iff C104 != `complete`).
    // SymmetricEqual across CDX + SPDX 2.3 + SPDX 3 per FR-007.
    ParityExtractor { row_id: "C104", label: "waybill:graph-completeness",        cdx: c104_cdx, spdx23: c104_spdx23, spdx3: c104_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C105", label: "waybill:graph-completeness-reason", cdx: c105_cdx, spdx23: c105_spdx23, spdx3: c105_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Milestone 159 (closes #493): C106/C107 — per-component alias
    // provenance signal. C106 for pnpm-lock alias syntax, C107 for
    // yarn v1 npm-alias syntax. Bare-string local-name value per
    // FR-006/Q1; SymmetricEqual across CDX + SPDX 2.3 + SPDX 3 per
    // FR-009. See contracts/annotation-schema.md.
    ParityExtractor { row_id: "C106", label: "waybill:pnpm-alias",                 cdx: c106_cdx, spdx23: c106_spdx23, spdx3: c106_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C107", label: "waybill:yarn-alias",                 cdx: c107_cdx, spdx23: c107_spdx23, spdx3: c107_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Milestone 160 (closes #494): C108/C109 per-component + C110/C111
    // document-scope Go-transitive coverage signals. C108 names the
    // ladder step that resolved each module (universal per Q2); C109
    // conditionally names the reason class when C108 == "unresolved".
    // C110 is the doc-scope 3-value aggregate; C111 conditionally names
    // the reason string when C110 != "complete". All 4 SymmetricEqual
    // across CDX + SPDX 2.3 + SPDX 3 per FR-009.
    ParityExtractor { row_id: "C108", label: "waybill:go-transitive-source",             cdx: c108_cdx, spdx23: c108_spdx23, spdx3: c108_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C109", label: "waybill:go-transitive-unresolved-reason",  cdx: c109_cdx, spdx23: c109_spdx23, spdx3: c109_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C110", label: "waybill:go-transitive-coverage",           cdx: c110_cdx, spdx23: c110_spdx23, spdx3: c110_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C111", label: "waybill:go-transitive-coverage-reason",    cdx: c111_cdx, spdx23: c111_spdx23, spdx3: c111_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Milestone 161 (closes #495): C112 document-scope Go-workspace-mode
    // detection annotation. Value grammar: `detected: N use-modules` /
    // `absent` / `malformed: <reason>` per Q1-Q3 clarifications.
    ParityExtractor { row_id: "C112", label: "waybill:go-workspace-mode",                cdx: c112_cdx, spdx23: c112_spdx23, spdx3: c112_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Milestone 162 (closes #496): C113/C114 per-component Ruby built-in
    // gem synthetic-component annotations. C113 names the language
    // runtime (closed 1-value vocab: "ruby"); C114 conditionally carries
    // the original Gemfile.lock version-constraint clause (single-source
    // → bare string; multi-source → JSON array of sorted, deduplicated
    // constraints per R4).
    ParityExtractor { row_id: "C113", label: "waybill:synthetic-built-in",               cdx: c113_cdx, spdx23: c113_spdx23, spdx3: c113_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C114", label: "waybill:built-in-requirement",             cdx: c114_cdx, spdx23: c114_spdx23, spdx3: c114_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Milestone 163 (closes #498): C115 per-component npm workspace-peer
    // unresolved-declared-dep annotation. Carries the name(s) of deps
    // declared in a workspace-peer's `package.json` that couldn't be
    // cross-resolved against the union of Tier A lockfile entries in the
    // scan. Single dep → bare string; multiple → JSON array
    // sorted+deduplicated per contracts/annotations.md.
    ParityExtractor { row_id: "C115", label: "waybill:unresolved-declared-dep",          cdx: c115_cdx, spdx23: c115_spdx23, spdx3: c115_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Milestone 169 (closes #500): C116 per-source-component
    // `waybill:dep-alternative-alternates` annotation records fallback
    // members of a Debian/opkg `Depends: pkg-a | pkg-b | pkg-c`
    // alternative list. Q2 semantic: the reader picks the first
    // alternative as the graph edge; C116 preserves the fallback
    // set so operators auditing runtime-resolution ambiguity aren't
    // blind to it. Emitted by BOTH `ipk_file` (US1) and `opkg` (US2)
    // via `control_file::parse_depends_field_with_alternatives`.
    ParityExtractor { row_id: "C116", label: "waybill:dep-alternative-alternates",       cdx: c116_cdx, spdx23: c116_spdx23, spdx3: c116_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Milestone 172: C117 document-scope
    // `waybill:go-transitive-fallback-count` annotation. Non-negative
    // integer count of Go modules whose FINAL resolution step was
    // `ResolutionStep::GoSumFallback` (step 5 of the m091 ladder).
    // Companion to C108 (per-component) and C110 (doc-scope coverage
    // verdict). Emitted with value "0" on healthy Go scans per Q1
    // clarification; absent when no Go scan happened. SymmetricEqual
    // per FR-005 — all 3 formats must emit byte-identical scalar value.
    ParityExtractor { row_id: "C117", label: "waybill:go-transitive-fallback-count",     cdx: c117_cdx, spdx23: c117_spdx23, spdx3: c117_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Milestone 173: C118 document-scope
    // `waybill:go-cache-warming-mode` annotation. Value is one of
    // `"off"` / `"per-workspace"` / `"offline-inhibited"`. Emitted
    // unconditionally when the scan has ≥1 Go component (mirrors the
    // C110/C117 Go-presence gate).
    ParityExtractor { row_id: "C118", label: "waybill:go-cache-warming-mode",            cdx: c118_cdx, spdx23: c118_spdx23, spdx3: c118_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Milestone 173: C119 document-scope
    // `waybill:go-cache-warming-failed` annotation. Value is a JSON-
    // encoded array of `{reason, workspace}` records (sorted
    // alphabetically by `workspace`). Emitted iff the warmer failed
    // for at least one workspace.
    ParityExtractor { row_id: "C119", label: "waybill:go-cache-warming-failed",          cdx: c119_cdx, spdx23: c119_spdx23, spdx3: c119_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Milestone 176: C120 per-component
    // `waybill:workspace-member` annotation. Value is a JSON-encoded
    // array of workspace root-relative paths (forward-slash separator)
    // the component belongs to, alphabetically sorted, deduplicated.
    // Emitted for every component whose evidence.source_file_paths
    // yields at least one derivable workspace root via
    // `scan_fs::workspace_root::derive_workspace_root` (FR-001).
    // File-tier and other unattributed components omit the annotation
    // entirely per FR-002 / Q1. Cross-format `SymmetricEqual` per
    // FR-011.
    ParityExtractor { row_id: "C120", label: "waybill:workspace-member",                 cdx: c120_cdx, spdx23: c120_spdx23, spdx3: c120_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Milestone 176: C121 document-scope
    // `waybill:workspaces-detected` aggregate. Value is a JSON-encoded
    // array equaling the sorted-deduplicated union of every per-
    // component C120 value (FR-003 + FR-012 cross-annotation
    // invariant). Absent when zero workspaces are detected per FR-003
    // (non-empty otherwise, including single-workspace 1-element
    // arrays). Cross-format `SymmetricEqual` per FR-011.
    ParityExtractor { row_id: "C121", label: "waybill:workspaces-detected",              cdx: c121_cdx, spdx23: c121_spdx23, spdx3: c121_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // C122 — `waybill:optional-derivation` (milestone 179). Records
    // which ecosystem-reader mechanism populated the
    // `LifecycleScope::Optional` classification. KEEP-BOTH polarity:
    // native SPDX 2.3 `OPTIONAL_DEPENDENCY_OF` is the primary signal;
    // annotation carries derivation source (Cargo/npm/pip/Maven/Gradle
    // /Erlang) that the standard doesn't natively express. Cross-
    // format `SymmetricEqual` per SC-008 (byte-identical value across
    // CDX 1.6, SPDX 2.3, SPDX 3.0.1).
    ParityExtractor { row_id: "C122", label: "waybill:optional-derivation",              cdx: c122_cdx, spdx23: c122_spdx23, spdx3: c122_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Milestone 204 (closes #554): C123 document-scope helm
    // image-extraction-completeness annotation. Wire values:
    // `"partial"` (m188 unrendered) / `"full"` (m203 rendered).
    // Non-Helm scans emit no annotation (byte-identity FR-004).
    ParityExtractor { row_id: "C123", label: "waybill:image-extraction-completeness",    cdx: c123_cdx, spdx23: c123_spdx23, spdx3: c123_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Milestone 206 (closes #440): C124 document-scope image-source
    // annotation. Conditional emission (podman-only in MVP). Wire
    // value: closed enum `"podman"` today; extensible to docker /
    // registry values if operators surface a need in a future milestone.
    ParityExtractor { row_id: "C124", label: "waybill:image-source",                    cdx: c124_cdx, spdx23: c124_spdx23, spdx3: c124_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Milestone 210: per-component compiler-pipeline attribution.
    // C130 carries the merged `read_set` payload (as a JSON string
    // in the annotation `value`) for components matched by
    // write-set intersection; C131 carries the closed-enum source
    // label (`traced` | `unknown`). Cross-format `SymmetricEqual`
    // per contracts/annotations.md A-1/A-2 — byte-identical values
    // across CDX 1.6, SPDX 2.3, SPDX 3.0.1.
    ParityExtractor { row_id: "C130", label: "waybill:source-read-set",                 cdx: c130_cdx, spdx23: c130_spdx23, spdx3: c130_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C131", label: "waybill:read-set-source",                 cdx: c131_cdx, spdx23: c131_spdx23, spdx3: c131_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Milestone 210 Phase 6: doc-scope compiler-pipeline transparency
    // + per-component attach-late marker. Cross-format
    // `SymmetricEqual` per contracts/annotations.md A-3/A-4/A-5 —
    // byte-identical values across CDX 1.6, SPDX 2.3, SPDX 3.0.1.
    ParityExtractor { row_id: "C132", label: "waybill:compiler-pipeline-completeness",  cdx: c132_cdx, spdx23: c132_spdx23, spdx3: c132_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C133", label: "waybill:secrets-read-filtered",           cdx: c133_cdx, spdx23: c133_spdx23, spdx3: c133_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C134", label: "waybill:trace-attach-late",               cdx: c134_cdx, spdx23: c134_spdx23, spdx3: c134_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C135", label: "waybill:package-shape",                   cdx: c135_cdx, spdx23: c135_spdx23, spdx3: c135_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C136", label: "waybill:go-toolchain-detected",           cdx: c136_cdx, spdx23: c136_spdx23, spdx3: c136_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C137", label: "waybill:cross-ecosystem-inference",            cdx: c137_cdx, spdx23: c137_spdx23, spdx3: c137_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C138", label: "waybill:cross-ecosystem-inference-ambiguous",  cdx: c138_cdx, spdx23: c138_spdx23, spdx3: c138_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C139", label: "waybill:cross-ecosystem-inference-unresolved", cdx: c139_cdx, spdx23: c139_spdx23, spdx3: c139_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Milestone 220: C140 doc-scope project-discovery-mode annotation.
    ParityExtractor { row_id: "C140", label: "waybill:project-discovery-mode",              cdx: c140_cdx, spdx23: c140_spdx23, spdx3: c140_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Milestone 221 US3 (FR-010/011/012): C141 doc-scope CISA 2026 lifecycle-vocabulary alias.
    ParityExtractor { row_id: "C141", label: "waybill:cisa-2026-lifecycle",                 cdx: c141_cdx, spdx23: c141_spdx23, spdx3: c141_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Milestone 221 US4 (FR-013): C142 doc-scope SBOM document version (opt-in via `--sbom-version`).
    ParityExtractor { row_id: "C142", label: "waybill:sbom-version",                        cdx: c142_cdx, spdx23: c142_spdx23, spdx3: c142_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Milestone 223 US1 (feature 223-pants-pex-reader): C143 per-component pants-resolve name.
    ParityExtractor { row_id: "C143", label: "waybill:pants-resolve",                       cdx: c143_cdx, spdx23: c143_spdx23, spdx3: c143_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Milestone 223 US1 (Q2 A): C144 per-component source URL for non-PyPI Pex entries.
    ParityExtractor { row_id: "C144", label: "waybill:source-url",                          cdx: c144_cdx, spdx23: c144_spdx23, spdx3: c144_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Milestone 225 US1 (feature 225-pants-shell-reader): C145 per-component pants target address (BUILD-file-tier).
    ParityExtractor { row_id: "C145", label: "waybill:pants-target",                        cdx: c145_cdx, spdx23: c145_spdx23, spdx3: c145_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Milestone 235 US4 (feature 235-gradle-transitive-ladder): C146 document-scope Gradle-resolution tier.
    // Wire values: `subprocess` / `cache` / `static` / `lockfile-only` / `mixed`.
    // Non-Gradle scans emit no annotation (byte-identity FR-006).
    ParityExtractor { row_id: "C146", label: "waybill:gradle-resolution-tier",              cdx: c146_cdx, spdx23: c146_spdx23, spdx3: c146_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Milestone 235 US4 (feature 235-gradle-transitive-ladder): C147 document-scope Gradle fallback-reason.
    // Sorted comma-joined `<tier>:<reason>` pairs. Absent when no failed attempts (default no-flag path).
    ParityExtractor { row_id: "C147", label: "waybill:gradle-fallback-reason",              cdx: c147_cdx, spdx23: c147_spdx23, spdx3: c147_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Milestone 235 US4 follow-on: C148 per-component Gradle subproject-tier.
    // Value: `subprocess` / `cache` / `static` / `lockfile-only`. Complementary to C146 doc-scope.
    ParityExtractor { row_id: "C148", label: "waybill:gradle-subproject-tier",              cdx: c148_cdx, spdx23: c148_spdx23, spdx3: c148_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Milestone 235 US4 follow-on: C149 per-component cache-freshness on US2 cache-tier components.
    // Value: `fresh` / `stale`. Absent on non-cache-tier components.
    ParityExtractor { row_id: "C149", label: "waybill:cache-freshness",                     cdx: c149_cdx, spdx23: c149_spdx23, spdx3: c149_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Milestone 235 US4 follow-on: C150 per-component Gradle platform-import (BOM coord list).
    // Value: sorted, comma-joined `g:a:v` list of `platform(...)` BOM imports declared in the enclosing project's build.gradle.
    ParityExtractor { row_id: "C150", label: "waybill:gradle-platform-import",              cdx: c150_cdx, spdx23: c150_spdx23, spdx3: c150_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Milestone 236 (closes #659): C151 per-component unresolved-reason.
    // Emitted on every design-tier component; value = reader-specific human-readable resolution boundary. Display-only per Q1.
    ParityExtractor { row_id: "C151", label: "waybill:unresolved-reason",                   cdx: c151_cdx, spdx23: c151_spdx23, spdx3: c151_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Milestone 663 (closes #605): C152 per-component resolver-tier annotation.
    // Value: closed enum matching ResolutionTechnique wire form. MVP scope: cache-probe-emitted components only; universal emission is a follow-on.
    ParityExtractor { row_id: "C152", label: "waybill:resolver-tier",                       cdx: c152_cdx, spdx23: c152_spdx23, spdx3: c152_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Milestone 665 (feature 665-no-binary-scan-flag): C153 document-scope binary-scan-suppressed annotation.
    // Value: closed-enum string naming the operator's `--no-binary-scan=<MODE>` choice (v1: `go`). Absent on the default path per FR-003.
    ParityExtractor { row_id: "C153", label: "waybill:binary-scan-suppressed",              cdx: c153_cdx, spdx23: c153_spdx23, spdx3: c153_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Milestone 670 T012 PR-3 (feature 670-pip-under-detection-fix): C154 per-component PEP 508 direct-URL source metadata.
    // Value: JSON-stringified `{url, kind, resolved_rev}` object matching pip's PEP 610 `direct_url.json` shape.
    ParityExtractor { row_id: "C154", label: "waybill:direct-url-source",                   cdx: c154_cdx, spdx23: c154_spdx23, spdx3: c154_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Milestone 670 T013 PR-3 (feature 670-pip-under-detection-fix): C155 per-component requirements-file scope classification.
    // Value: closed-enum string (`dev` / `test` / `docs` / `ci`) from `classify_requirements_scope()`. Absent on Main-scope files.
    ParityExtractor { row_id: "C155", label: "waybill:python-req-file-scope",               cdx: c155_cdx, spdx23: c155_spdx23, spdx3: c155_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Milestone 671 T010/T011 (feature 671-file-tier-cpython): C156 document-scope file-inventory-source-shapes-active annotation.
    // Value: JSON-stringified `{mode: "source-tree", restriction: <sorted-lex-array-or-null>}` object per data-model.md §"C156".
    // Emitted iff `--file-inventory=source-tree` is active. Absent on the default (`orphan`) path — preserves FR-007 byte-identity.
    ParityExtractor { row_id: "C156", label: "waybill:file-inventory-source-shapes-active",  cdx: c156_cdx, spdx23: c156_spdx23, spdx3: c156_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Milestone 674 (feature 674-uv-lock-reader): C157 per-component
    // python-lockfile-format annotation. Closed-enum string value; v1
    // emits "uv" on every component sourced from a uv.lock. Future
    // milestones may add sibling values ("pex" for m223 back-attribution,
    // "poetry" for future poetry-explicit tagging).
    ParityExtractor { row_id: "C157", label: "waybill:python-lockfile-format",              cdx: c157_cdx, spdx23: c157_spdx23, spdx3: c157_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C158", label: "waybill:enrichment-degraded",             cdx: c158_cdx, spdx23: c158_spdx23, spdx3: c158_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Milestone 867 (#886) — doc-scope count of declared dependency names
    // that resolved to no component. Always emitted, including zero, so the
    // three-state distinction in FR-005a survives into the document.
    ParityExtractor { row_id: "C159", label: "waybill:unresolved-declared-dep-count", cdx: c159_cdx, spdx23: c159_spdx23, spdx3: c159_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Milestone 868 (#887): C160 per-component resolve-nature marker. A
    // `pkg:generic/` PURL cannot distinguish a declared resolve from a real
    // fetchable artifact, so the kind is carried explicitly (research R4).
    ParityExtractor { row_id: "C160", label: "waybill:component-kind", cdx: c160_cdx, spdx23: c160_spdx23, spdx3: c160_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Milestone 868 (#887): C161 doc-scope resolve-ownership counts. The
    // unanchored half is not derivable from the component set — an
    // unanchored lockfile emits no component to count.
    ParityExtractor { row_id: "C161", label: "waybill:resolve-ownership", cdx: c161_cdx, spdx23: c161_spdx23, spdx3: c161_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Milestone 895 (#891): C162 doc-scope count of `.cabal` dependency
    // entries that were not valid package names. Always present when a
    // `.cabal` file was read, including zero.
    ParityExtractor { row_id: "C162", label: "waybill:cabal-entries-skipped", cdx: c162_cdx, spdx23: c162_spdx23, spdx3: c162_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Issue #914 (m912): C163 doc-scope resolve identity — WHICH RESOLVE
    // THIS DOCUMENT IS. Present only on a per-resolve split document, so it
    // is absent from every unsplit document and from `--split=workspace` /
    // `--split=directory` (FR-008). Not order-sensitive: the value is
    // lexically sorted at derivation, and is plural only in the #919
    // collision case (C-6).
    ParityExtractor { row_id: "C163", label: "waybill:document-resolve", cdx: c163_cdx, spdx23: c163_spdx23, spdx3: c163_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Issue #919 (m922): C164 per-component Pants language namespace. Scalar
    // and always present alongside resolve membership, so a consumer can tell
    // a Python `default` from a JVM `default`. Distinct from C163, which is
    // document-scope and says which resolve a SPLIT DOCUMENT is.
    ParityExtractor { row_id: "C164", label: "waybill:pants-resolve-namespace", cdx: c164_cdx, spdx23: c164_spdx23, spdx3: c164_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C165", label: "waybill:nix-nar-hash", cdx: c165_cdx, spdx23: c165_spdx23, spdx3: c165_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C166", label: "waybill:nix-original-ref", cdx: c166_cdx, spdx23: c166_spdx23, spdx3: c166_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C167", label: "waybill:nix-original-pin-state", cdx: c167_cdx, spdx23: c167_spdx23, spdx3: c167_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C168", label: "waybill:file-inventory-skipped-build-dirs", cdx: c168_cdx, spdx23: c168_spdx23, spdx3: c168_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C169", label: "waybill:nixpkgs-resolved-via", cdx: c169_cdx, spdx23: c169_spdx23, spdx3: c169_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C170", label: "waybill:haskell-version-unresolved-reason", cdx: c170_cdx, spdx23: c170_spdx23, spdx3: c170_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C171", label: "waybill:nixpkgs-candidate-compilers", cdx: c171_cdx, spdx23: c171_spdx23, spdx3: c171_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C172", label: "waybill:nixpkgs-version-disagreement", cdx: c172_cdx, spdx23: c172_spdx23, spdx3: c172_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C173", label: "waybill:nixpkgs-haskell-degraded", cdx: c173_cdx, spdx23: c173_spdx23, spdx3: c173_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C174", label: "waybill:nixpkgs-haskell-resolution", cdx: c174_cdx, spdx23: c174_spdx23, spdx3: c174_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C175", label: "waybill:nixpkgs-component-origin", cdx: c175_cdx, spdx23: c175_spdx23, spdx3: c175_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C176", label: "waybill:nixpkgs-haskell-closure", cdx: c176_cdx, spdx23: c176_spdx23, spdx3: c176_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C177", label: "waybill:nix-eval-superseded-version", cdx: c177_cdx, spdx23: c177_spdx23, spdx3: c177_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C178", label: "waybill:nix-eval-tier", cdx: c178_cdx, spdx23: c178_spdx23, spdx3: c178_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C179", label: "waybill:nix-eval-system", cdx: c179_cdx, spdx23: c179_spdx23, spdx3: c179_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C180", label: "waybill:nix-eval-degraded", cdx: c180_cdx, spdx23: c180_spdx23, spdx3: c180_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C181", label: "waybill:nix-eval-origin", cdx: c181_cdx, spdx23: c181_spdx23, spdx3: c181_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C182", label: "waybill:closure-role", cdx: c182_cdx, spdx23: c182_spdx23, spdx3: c182_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C183", label: "waybill:patch-evidence-grade", cdx: c183_cdx, spdx23: c183_spdx23, spdx3: c183_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C184", label: "waybill:nix-closure", cdx: c184_cdx, spdx23: c184_spdx23, spdx3: c184_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C185", label: "waybill:closure-patches", cdx: c185_cdx, spdx23: c185_spdx23, spdx3: c185_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C186", label: "waybill:nixpkgs-declaration", cdx: c186_cdx, spdx23: c186_spdx23, spdx3: c186_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C187", label: "waybill:nixpkgs-accepted-insecure", cdx: c187_cdx, spdx23: c187_spdx23, spdx3: c187_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C188", label: "waybill:nixpkgs-security", cdx: c188_cdx, spdx23: c188_spdx23, spdx3: c188_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C189", label: "waybill:nixpkgs-declaration-grade", cdx: c189_cdx, spdx23: c189_spdx23, spdx3: c189_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C190", label: "waybill:nix-closure-degraded", cdx: c190_cdx, spdx23: c190_spdx23, spdx3: c190_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C191", label: "waybill:deps-dev-outcome", cdx: c191_cdx, spdx23: c191_spdx23, spdx3: c191_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C192", label: "waybill:deps-dev-outcomes", cdx: c192_cdx, spdx23: c192_spdx23, spdx3: c192_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C193", label: "waybill:vex-claims-omitted", cdx: c193_cdx, spdx23: c193_spdx23, spdx3: c193_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C194", label: "waybill:derivation", cdx: c194_cdx, spdx23: c194_spdx23, spdx3: c194_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C195", label: "waybill:go-mod-why", cdx: c195_cdx, spdx23: c195_spdx23, spdx3: c195_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C196", label: "waybill:go-mod-why-reason", cdx: c196_cdx, spdx23: c196_spdx23, spdx3: c196_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Milestone 1156 (#1216 population 1): C197 per-component version-absence marker.
    ParityExtractor { row_id: "C197", label: "waybill:version-absence", cdx: c197_cdx, spdx23: c197_spdx23, spdx3: c197_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // #1248: C198 the source package an OS binary package was built
    // from. The one row whose SPDX sides are native identifier slots
    // while CycloneDX keeps the property — the mirror of C185, which
    // is native on CDX and annotated on both SPDX sides. Stays
    // `SymmetricEqual` because all three extractors normalise to the
    // same PURL string.
    ParityExtractor { row_id: "C198", label: "waybill:source-package", cdx: c198_cdx, spdx23: c198_spdx23, spdx3: c198_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C199", label: "waybill:cargo-activation-evidence", cdx: c199_cdx, spdx23: c199_spdx23, spdx3: c199_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Milestone 1273 (#1278): C200 doc-scope account of what the hpack
    // reader did — manifests seen, read, unread (with the reason), partial
    // (with the unmodelled construct), and generated `*.cabal` files
    // suppressed. FR-019 permits a new row only if its extractor ships in
    // the same change; this is that extractor.
    ParityExtractor { row_id: "C200", label: "waybill:hpack-read-outcome", cdx: c200_cdx, spdx23: c200_spdx23, spdx3: c200_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Milestone 1275 (#1282): C201 — what the closure-identity pass concluded
    // about a closure-appended member. A closed enum, so SymmetricEqual over
    // a set of strings is the whole comparison.
    ParityExtractor { row_id: "C201", label: "waybill:closure-identity", cdx: c201_cdx, spdx23: c201_spdx23, spdx3: c201_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Milestone 1276 (#1340): C202 — how many components a scope rule
    // exempted. Document-scope, so SymmetricEqual over a one-element set.
    ParityExtractor { row_id: "C202", label: "waybill:scope-exemptions", cdx: c202_cdx, spdx23: c202_spdx23, spdx3: c202_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Milestone 1277 (#1342): C203 — which analysis concluded a component is
    // not in the artifact. Per-component, and emitted only where the closure
    // role concluded it, so absence is a claim about this feature rather than
    // about the component.
    ParityExtractor { row_id: "C203", label: "waybill:scope-classification-source", cdx: c203_cdx, spdx23: c203_spdx23, spdx3: c203_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Milestone 1278 (#1348): C204 — what the closure reader saw and did not
    // consult. `SymmetricEqual` deliberately: the payload is the same
    // canonical string in all three formats, including SPDX 2.3, where the
    // annotation's *presence* carries the incompleteness fact that the other
    // two formats carry natively. Giving SPDX 2.3 an extra field would have
    // forced `PresenceOnly` and traded this equal-content check for a
    // redundancy.
    ParityExtractor { row_id: "C204", label: "waybill:nix-closure-read", cdx: c204_cdx, spdx23: c204_spdx23, spdx3: c204_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Milestone 1279 (#1346): C205 — which unclassified dependency attributes
    // name this member. Per-component, and `order_sensitive: false` because
    // the value is one canonical sorted array encoded as a string in all
    // three formats: the sort happens in the reader, so there is no per-format
    // ordering for the comparison to be sensitive to.
    ParityExtractor { row_id: "C205", label: "waybill:closure-unclassified-refs", cdx: c205_cdx, spdx23: c205_spdx23, spdx3: c205_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C206", label: "waybill:closure-member-role", cdx: c206_cdx, spdx23: c206_spdx23, spdx3: c206_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Milestone 1366 (#1365): C207 — the per-component disclosure that an
    // identifier was DERIVED and on what evidence. Hybrid emission on the C56
    // template: CDX natively in `evidence.identity[].methods[]`, SPDX 2.3 and
    // SPDX 3 as a parity-bridging annotation. SymmetricEqual because the
    // three extractors normalise to one value set.
    ParityExtractor { row_id: "C207", label: "waybill:closure-ecosystem-identity", cdx: c207_cdx, spdx23: c207_spdx23, spdx3: c207_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // C208 — the document-scope record of what the pass did. Carries the
    // counts that let a reader tell a closure with no Python packages from a
    // confirmation step that silently did nothing.
    ParityExtractor { row_id: "C208", label: "waybill:closure-ecosystem-identity-outcome", cdx: c208_cdx, spdx23: c208_spdx23, spdx3: c208_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Milestone 1367 (#1371): C209 — what CPE synthesis did. Two counts, so
    // that "nothing to work with" and "the pass did not run" are different
    // documents; they were the same one for a whole milestone.
    ParityExtractor { row_id: "C209", label: "waybill:cpe-coverage", cdx: c209_cdx, spdx23: c209_spdx23, spdx3: c209_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Milestone 1372 (#1366): C210 — what the build-graph admission signal
    // did, in DERIVATIONS. C211 — per-component, which signal admitted it.
    ParityExtractor { row_id: "C210", label: "waybill:closure-graph-admission", cdx: c210_cdx, spdx23: c210_spdx23, spdx3: c210_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C211", label: "waybill:closure-admission", cdx: c211_cdx, spdx23: c211_spdx23, spdx3: c211_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Milestone 1377 (#1394): C212 — for a nixpkgs-declared CPE, how it was
    // joined and the curated CPE it overrode. The source itself is native.
    ParityExtractor { row_id: "C212", label: "waybill:cpe-provenance", cdx: c212_cdx, spdx23: c212_spdx23, spdx3: c212_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Milestone 1378 (#1396): C213 — how many closure members had their
    // outputs read for embedded build information; C214 — the per-member
    // state; C215 — the identity a member's binary reports for itself.
    ParityExtractor { row_id: "C213", label: "waybill:nix-closure-contents", cdx: c213_cdx, spdx23: c213_spdx23, spdx3: c213_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C214", label: "waybill:closure-contents", cdx: c214_cdx, spdx23: c214_spdx23, spdx3: c214_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C215", label: "waybill:closure-binary-identity", cdx: c215_cdx, spdx23: c215_spdx23, spdx3: c215_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Milestone 1423 (#1423): C216 — how the document's closure scope marks
    // were decided (runtime closure, walk, or role) and on what evidence.
    ParityExtractor { row_id: "C216", label: "waybill:closure-scope-method", cdx: c216_cdx, spdx23: c216_spdx23, spdx3: c216_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Milestone 1283 (#1283): C217 — the import-from-derivation policy the
    // scan's Nix evaluations ran under, whether it was verified, and nix's
    // sandbox setting.
    ParityExtractor { row_id: "C217", label: "waybill:nix-evaluation-policy", cdx: c217_cdx, spdx23: c217_spdx23, spdx3: c217_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Milestone 966 (#966): C218 — the GHC release whose shipped version a
    // boot library carries.
    ParityExtractor { row_id: "C218", label: "waybill:boot-library-compiler", cdx: c218_cdx, spdx23: c218_spdx23, spdx3: c218_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Milestone 966 (#966): C219 — which GHCs the closure named, whether the
    // boot-library table has each, and the table's date.
    ParityExtractor { row_id: "C219", label: "waybill:ghc-boot-libraries", cdx: c219_cdx, spdx23: c219_spdx23, spdx3: c219_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Milestone 1436 (#1436): C220 — backport claims left without a VEX
    // statement because not every build variant resolves the CVE.
    ParityExtractor { row_id: "C220", label: "waybill:vex-claims-unscoped", cdx: c220_cdx, spdx23: c220_spdx23, spdx3: c220_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Milestone 1046 (#1046): C221 — a merged design/build twin whose built
    // version every declared range rejects.
    ParityExtractor { row_id: "C221", label: "waybill:requirement-unsatisfied", cdx: c221_cdx, spdx23: c221_spdx23, spdx3: c221_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Spec 1530 (#1515): C222 — what the git-submodule reader pinned and
    // skipped, by reason. Present only when a `.gitmodules` file was seen.
    ParityExtractor { row_id: "C222", label: "waybill:git-submodule-coverage", cdx: c222_cdx, spdx23: c222_spdx23, spdx3: c222_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // #1524: C223 — binaries a directory scan did not read because they sit
    // under a test-input directory. Absent at zero and on image scans.
    ParityExtractor { row_id: "C223", label: "waybill:binary-scan-skipped-test-inputs", cdx: c223_cdx, spdx23: c223_spdx23, spdx3: c223_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Spec 1531 (#1531): C224 — a pkg-config component's private-only
    // `Requires.private` targets; C225 — what the installed-library reader
    // read and skipped, by reason. C225 is present only when such a file
    // was matched.
    ParityExtractor { row_id: "C224", label: "waybill:pkg-config-private-requires", cdx: c224_cdx, spdx23: c224_spdx23, spdx3: c224_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C225", label: "waybill:installed-library-coverage", cdx: c225_cdx, spdx23: c225_spdx23, spdx3: c225_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Spec 1533 (#1564): C226 — what the installed-tree test-scope pass read
    // and scoped. Present only when a test declaration was read or a
    // component was scoped.
    ParityExtractor { row_id: "C226", label: "waybill:test-scope-coverage", cdx: c226_cdx, spdx23: c226_spdx23, spdx3: c226_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Spec 1534 (#1532): C227 — on an installed-library component, the
    // evidence files attributed through their embedded source paths.
    ParityExtractor { row_id: "C227", label: "waybill:embedded-path-binaries", cdx: c227_cdx, spdx23: c227_spdx23, spdx3: c227_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Spec 1534 (#1532): C228 — the bundled-tree count. Present on any scan
    // in which a binary names a bundled tree.
    ParityExtractor { row_id: "C228", label: "waybill:bundled-source-trees", cdx: c228_cdx, spdx23: c228_spdx23, spdx3: c228_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Spec 1535 (#1565): C229 — the CMake reader's declared-download counts.
    ParityExtractor { row_id: "C229", label: "waybill:declared-downloads", cdx: c229_cdx, spdx23: c229_spdx23, spdx3: c229_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Spec 1536 (#1567): C230 — binaries a Python package's `RECORD` owns,
    // analysed and identified.
    ParityExtractor { row_id: "C230", label: "waybill:python-owned-binaries", cdx: c230_cdx, spdx23: c230_spdx23, spdx3: c230_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Spec 1538 (#1516, #1519): C231 — CMake fetch-declaration accounting;
    // C232 — a conditional fetch's enclosing conditions; C233 — declarations
    // recorded on a component instead of emitted (first declaration wins,
    // or a fallback for a repository another component stands for).
    ParityExtractor { row_id: "C231", label: "waybill:cmake-fetch-coverage", cdx: c231_cdx, spdx23: c231_spdx23, spdx3: c231_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C232", label: "waybill:cmake-fetch-conditions", cdx: c232_cdx, spdx23: c232_spdx23, spdx3: c232_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C233", label: "waybill:superseded-declarations", cdx: c233_cdx, spdx23: c233_spdx23, spdx3: c233_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C234", label: "waybill:cmake-fetch-wrapper", cdx: c234_cdx, spdx23: c234_spdx23, spdx3: c234_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Spec 1543 (#1602): C235 — a vendored library linked only under conditions.
    ParityExtractor { row_id: "C235", label: "waybill:cmake-link-conditions", cdx: c235_cdx, spdx23: c235_spdx23, spdx3: c235_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Spec 1614 (#1591, #1605): C236 — a package search's conditions; C237 —
    // package-search accounting.
    ParityExtractor { row_id: "C236", label: "waybill:cmake-find-conditions", cdx: c236_cdx, spdx23: c236_spdx23, spdx3: c236_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C237", label: "waybill:cmake-find-coverage", cdx: c237_cdx, spdx23: c237_spdx23, spdx3: c237_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Spec 1618 (#1616): C238–C241 — an in-tree CMake project's unresolved
    // version expression, unreached-by-the-root-build marker, vendored
    // verdict and vendored signals.
    ParityExtractor { row_id: "C238", label: "waybill:declared-version-expression", cdx: c238_cdx, spdx23: c238_spdx23, spdx3: c238_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C239", label: "waybill:cmake-build-reach", cdx: c239_cdx, spdx23: c239_spdx23, spdx3: c239_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C240", label: "waybill:vendored", cdx: c240_cdx, spdx23: c240_spdx23, spdx3: c240_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C241", label: "waybill:vendored-signals", cdx: c241_cdx, spdx23: c241_spdx23, spdx3: c241_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Spec 1639 (#1558): C242 — the symbol-fingerprint collision, moved off C56.
    ParityExtractor { row_id: "C242", label: "waybill:fingerprint-also-matched", cdx: c242_cdx, spdx23: c242_spdx23, spdx3: c242_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Spec 1651: C243 — a relabelled component's tier before `sbom edit --retier`.
    ParityExtractor { row_id: "C243", label: "waybill:retiered-from", cdx: c243_cdx, spdx23: c243_spdx23, spdx3: c243_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Spec 1652: C244 — what `--project-discovery` dropped (count, reason, main modules).
    ParityExtractor { row_id: "C244", label: "waybill:project-discovery-dropped", cdx: c244_cdx, spdx23: c244_spdx23, spdx3: c244_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C245", label: "waybill:cmake-build-settlement", cdx: c245_cdx, spdx23: c245_spdx23, spdx3: c245_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C246", label: "waybill:cmake-build-tree-coverage", cdx: c246_cdx, spdx23: c246_spdx23, spdx3: c246_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Spec 1653: C247 — where a boot library's dependency edges came from.
    ParityExtractor { row_id: "C247", label: "waybill:boot-library-dependencies", cdx: c247_cdx, spdx23: c247_spdx23, spdx3: c247_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Spec 1664: C248 — a Haskell package Nix admitted as a project member.
    ParityExtractor { row_id: "C248", label: "waybill:membership-source", cdx: c248_cdx, spdx23: c248_spdx23, spdx3: c248_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Spec 1670 (#1707): C249 — the compilers whose advisories no identity in
    // the document reaches.
    ParityExtractor { row_id: "C249", label: "waybill:compiler-advisory-identity", cdx: c249_cdx, spdx23: c249_spdx23, spdx3: c249_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Spec 1682 (#1533): C250 — GPU device code and its targets; C251 —
    // device code in a host binary's `.hip_fatbin` section.
    ParityExtractor { row_id: "C250", label: "waybill:device-code", cdx: c250_cdx, spdx23: c250_spdx23, spdx3: c250_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C251", label: "waybill:embedded-device-code", cdx: c251_cdx, spdx23: c251_spdx23, spdx3: c251_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Spec 1683 (#1530): C252 — archives not descended into, with their
    // reasons. Present only when one was not opened.
    ParityExtractor { row_id: "C252", label: "waybill:archives-not-opened", cdx: c252_cdx, spdx23: c252_spdx23, spdx3: c252_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Spec 1685 (#1527): C253 — a renamed record's declared name (FR-013).
    ParityExtractor { row_id: "C253", label: "waybill:record-declared-name", cdx: c253_cdx, spdx23: c253_spdx23, spdx3: c253_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Spec 1687 (#1819): C254 — a bundled tree's directory name, when an alias renamed it.
    ParityExtractor { row_id: "C254", label: "waybill:bundled-tree-directory", cdx: c254_cdx, spdx23: c254_spdx23, spdx3: c254_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Spec 1692 (#1483 slice 2b): C255 — catalogers whose results are
    // missing from the document.
    ParityExtractor { row_id: "C255", label: "waybill:cataloger-failures", cdx: c255_cdx, spdx23: c255_spdx23, spdx3: c255_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Spec 1703 (#1484): C256 — which catalogers ran, when not the default set.
    ParityExtractor { row_id: "C256", label: "waybill:catalogers-selected", cdx: c256_cdx, spdx23: c256_spdx23, spdx3: c256_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Spec 1705 (#1541): C257 — a TheRock submodule's path, patches and repository.
    ParityExtractor { row_id: "C257", label: "waybill:therock-submodule", cdx: c257_cdx, spdx23: c257_spdx23, spdx3: c257_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Spec 1705 (#1541): C258 — the ROCm release, on TheRock's component.
    ParityExtractor { row_id: "C258", label: "waybill:therock-release", cdx: c258_cdx, spdx23: c258_spdx23, spdx3: c258_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Spec 1705 (#1820): C259 — why a bundled tree was not joined to a same-named record.
    ParityExtractor { row_id: "C259", label: "waybill:bundled-candidate", cdx: c259_cdx, spdx23: c259_spdx23, spdx3: c259_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Spec 1709 (#1915): C260 — a soname several different shipped contents declare.
    ParityExtractor { row_id: "C260", label: "waybill:soname-resolution", cdx: c260_cdx, spdx23: c260_spdx23, spdx3: c260_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Spec 1711 (#1919): C261 — a version file a config include()s, which CMake's version selection does not read.
    ParityExtractor { row_id: "C261", label: "waybill:cmake-version-included-by", cdx: c261_cdx, spdx23: c261_spdx23, spdx3: c261_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Spec 1712 (#1906): C262 — the profile requested, when one was; claims no conformance.
    ParityExtractor { row_id: "C262", label: "waybill:profile", cdx: c262_cdx, spdx23: c262_spdx23, spdx3: c262_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Spec 1713 (#1900): C263 — the licence files that gave a component its
    // declared licences (CycloneDX: native licence `url`); C264 — licence files
    // not attached, and Homebrew's formula-licence counts.
    ParityExtractor { row_id: "C263", label: "waybill:licence-files", cdx: c263_cdx, spdx23: c263_spdx23, spdx3: c263_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C264", label: "waybill:licence-coverage", cdx: c264_cdx, spdx23: c264_spdx23, spdx3: c264_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Spec 1955 (#1835): component keys emitted before they had a row.
    ParityExtractor { row_id: "C265", label: "waybill:arch-source", cdx: c265_cdx, spdx23: c265_spdx23, spdx3: c265_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C266", label: "waybill:assembly-cultures", cdx: c266_cdx, spdx23: c266_spdx23, spdx3: c266_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C267", label: "waybill:assembly-version-file", cdx: c267_cdx, spdx23: c267_spdx23, spdx3: c267_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C268", label: "waybill:assembly-version-informational", cdx: c268_cdx, spdx23: c268_spdx23, spdx3: c268_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C269", label: "waybill:assembly-version-runtime", cdx: c269_cdx, spdx23: c269_spdx23, spdx3: c269_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C270", label: "waybill:cabal-build-tool-executable", cdx: c270_cdx, spdx23: c270_spdx23, spdx3: c270_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C271", label: "waybill:cargo-auditable-kind", cdx: c271_cdx, spdx23: c271_spdx23, spdx3: c271_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C272", label: "waybill:cargo-auditable-source", cdx: c272_cdx, spdx23: c272_spdx23, spdx3: c272_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C273", label: "waybill:cargo-vcs-source-url", cdx: c273_cdx, spdx23: c273_spdx23, spdx3: c273_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C274", label: "waybill:composer-type", cdx: c274_cdx, spdx23: c274_spdx23, spdx3: c274_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C275", label: "waybill:copyright", cdx: c275_cdx, spdx23: c275_spdx23, spdx3: c275_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C276", label: "waybill:declared-as", cdx: c276_cdx, spdx23: c276_spdx23, spdx3: c276_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C277", label: "waybill:declared-hashes", cdx: c277_cdx, spdx23: c277_spdx23, spdx3: c277_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C278", label: "waybill:declared-version", cdx: c278_cdx, spdx23: c278_spdx23, spdx3: c278_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C279", label: "waybill:description", cdx: c279_cdx, spdx23: c279_spdx23, spdx3: c279_spdx3, directional: Directionality::CdxSubsetOfSpdx, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C280", label: "waybill:dotnet-runtime-target", cdx: c280_cdx, spdx23: c280_spdx23, spdx3: c280_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C281", label: "waybill:elixir-extraction-mode", cdx: c281_cdx, spdx23: c281_spdx23, spdx3: c281_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C282", label: "waybill:erlang-app-dep-kind", cdx: c282_cdx, spdx23: c282_spdx23, spdx3: c282_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C283", label: "waybill:fingerprint-symbols-matched", cdx: c283_cdx, spdx23: c283_spdx23, spdx3: c283_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C284", label: "waybill:ghc-stdlib", cdx: c284_cdx, spdx23: c284_spdx23, spdx3: c284_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C285", label: "waybill:gradle-configurations", cdx: c285_cdx, spdx23: c285_spdx23, spdx3: c285_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C286", label: "waybill:helm-lock-authoritative", cdx: c286_cdx, spdx23: c286_spdx23, spdx3: c286_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C287", label: "waybill:image-name", cdx: c287_cdx, spdx23: c287_spdx23, spdx3: c287_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C288", label: "waybill:image-presence", cdx: c288_cdx, spdx23: c288_spdx23, spdx3: c288_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C289", label: "waybill:image-ref-raw", cdx: c289_cdx, spdx23: c289_spdx23, spdx3: c289_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C290", label: "waybill:image-ref-unresolved", cdx: c290_cdx, spdx23: c290_spdx23, spdx3: c290_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C291", label: "waybill:in-umbrella", cdx: c291_cdx, spdx23: c291_spdx23, spdx3: c291_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C292", label: "waybill:ipk-file-list", cdx: c292_cdx, spdx23: c292_spdx23, spdx3: c292_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C293", label: "waybill:layer-name", cdx: c293_cdx, spdx23: c293_spdx23, spdx3: c293_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C294", label: "waybill:license-source", cdx: c294_cdx, spdx23: c294_spdx23, spdx3: c294_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C295", label: "waybill:license-text-sha256", cdx: c295_cdx, spdx23: c295_spdx23, spdx3: c295_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C296", label: "waybill:lockfile-orphan", cdx: c296_cdx, spdx23: c296_spdx23, spdx3: c296_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C297", label: "waybill:opkg-status-fallback", cdx: c297_cdx, spdx23: c297_spdx23, spdx3: c297_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C298", label: "waybill:otp-stdlib", cdx: c298_cdx, spdx23: c298_spdx23, spdx3: c298_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C299", label: "waybill:path", cdx: c299_cdx, spdx23: c299_spdx23, spdx3: c299_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C300", label: "waybill:pypi-source-url", cdx: c300_cdx, spdx23: c300_spdx23, spdx3: c300_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C301", label: "waybill:requires-python", cdx: c301_cdx, spdx23: c301_spdx23, spdx3: c301_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C302", label: "waybill:resolve-classification-source", cdx: c302_cdx, spdx23: c302_spdx23, spdx3: c302_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C303", label: "waybill:scala-version-source", cdx: c303_cdx, spdx23: c303_spdx23, spdx3: c303_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C304", label: "waybill:scanner-discovered-copyright", cdx: c304_cdx, spdx23: c304_spdx23, spdx3: c304_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C305", label: "waybill:scanner-discovered-description", cdx: c305_cdx, spdx23: c305_spdx23, spdx3: c305_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C306", label: "waybill:scanner-discovered-licenses", cdx: c306_cdx, spdx23: c306_spdx23, spdx3: c306_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C307", label: "waybill:scanner-discovered-name", cdx: c307_cdx, spdx23: c307_spdx23, spdx3: c307_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C308", label: "waybill:scanner-discovered-supplier", cdx: c308_cdx, spdx23: c308_spdx23, spdx3: c308_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C309", label: "waybill:sdk-name", cdx: c309_cdx, spdx23: c309_spdx23, spdx3: c309_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C310", label: "waybill:service-endpoints", cdx: c310_cdx, spdx23: c310_spdx23, spdx3: c310_spdx3, directional: Directionality::CdxSubsetOfSpdx, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C311", label: "waybill:source-file", cdx: c311_cdx, spdx23: c311_spdx23, spdx3: c311_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C312", label: "waybill:source-files-nested-url", cdx: c312_cdx, spdx23: c312_spdx23, spdx3: c312_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C313", label: "waybill:source-manifests", cdx: c313_cdx, spdx23: c313_spdx23, spdx3: c313_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C314", label: "waybill:source-revision", cdx: c314_cdx, spdx23: c314_spdx23, spdx3: c314_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C315", label: "waybill:stackage-resolver", cdx: c315_cdx, spdx23: c315_spdx23, spdx3: c315_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C316", label: "waybill:subspec", cdx: c316_cdx, spdx23: c316_spdx23, spdx3: c316_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C317", label: "waybill:supplement-licenses", cdx: c317_cdx, spdx23: c317_spdx23, spdx3: c317_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C318", label: "waybill:synthesized-from", cdx: c318_cdx, spdx23: c318_spdx23, spdx3: c318_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C319", label: "waybill:umbrella-root", cdx: c319_cdx, spdx23: c319_spdx23, spdx3: c319_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C320", label: "waybill:vcs-declared-ref", cdx: c320_cdx, spdx23: c320_spdx23, spdx3: c320_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C321", label: "waybill:vcs-ref", cdx: c321_cdx, spdx23: c321_spdx23, spdx3: c321_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C322", label: "waybill:version-constraint", cdx: c322_cdx, spdx23: c322_spdx23, spdx3: c322_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C323", label: "waybill:version-status", cdx: c323_cdx, spdx23: c323_spdx23, spdx3: c323_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C324", label: "waybill:yocto-layer-version-missing", cdx: c324_cdx, spdx23: c324_spdx23, spdx3: c324_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Spec 1958 (#1836): what an imported cataloger document contributed.
    ParityExtractor { row_id: "C325", label: "waybill:imported-by", cdx: c325_cdx, spdx23: c325_spdx23, spdx3: c325_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C326", label: "waybill:imported-documents", cdx: c326_cdx, spdx23: c326_spdx23, spdx3: c326_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C327", label: "waybill:imported-relationships", cdx: c327_cdx, spdx23: c327_spdx23, spdx3: c327_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C328", label: "waybill:imported-relationships-dropped", cdx: c328_cdx, spdx23: c328_spdx23, spdx3: c328_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C329", label: "waybill:crypto-asset", cdx: crypto::c329_cdx, spdx23: crypto::c329_spdx, spdx3: crypto::c329_spdx, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C330", label: "waybill:crypto-evidence", cdx: crypto::c330_cdx, spdx23: crypto::c330_spdx, spdx3: crypto::c330_spdx, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C331", label: "waybill:crypto-coverage", cdx: c331_cdx, spdx23: c331_spdx23, spdx3: c331_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Spec 1962 (#1667): the identity data a scan used, and the local
    // source behind an identification.
    ParityExtractor { row_id: "C332", label: "waybill:identity-corpus", cdx: c332_cdx, spdx23: c332_spdx23, spdx3: c332_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C333", label: "waybill:identity-source", cdx: c333_cdx, spdx23: c333_spdx23, spdx3: c333_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C335", label: "waybill:version-range", cdx: c335_cdx, spdx23: c335_spdx23, spdx3: c335_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C336", label: "waybill:pkg-config-name", cdx: c336_cdx, spdx23: c336_spdx23, spdx3: c336_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Spec 1975 (#2035): what a recorded writer (a plugin, Gradle's build outputs) changed under the scan root.
    ParityExtractor { row_id: "C337", label: "waybill:scan-root-writes", cdx: c337_cdx, spdx23: c337_spdx23, spdx3: c337_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C338", label: "waybill:cargo-build-configurations", cdx: c338_cdx, spdx23: c338_spdx23, spdx3: c338_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C339", label: "waybill:source-checkout", cdx: c339_cdx, spdx23: c339_spdx23, spdx3: c339_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C340", label: "waybill:host-cache-facts", cdx: c340_cdx, spdx23: c340_spdx23, spdx3: c340_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C341", label: "waybill:unnamed-declarations", cdx: c341_cdx, spdx23: c341_spdx23, spdx3: c341_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C342", label: "waybill:template-manifests", cdx: c342_cdx, spdx23: c342_spdx23, spdx3: c342_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C343", label: "waybill:licence-disagreement", cdx: c343_cdx, spdx23: c343_spdx23, spdx3: c343_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C344", label: "waybill:vcpkg-port-version", cdx: c344_cdx, spdx23: c344_spdx23, spdx3: c344_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C345", label: "waybill:management-source", cdx: c345_cdx, spdx23: c345_spdx23, spdx3: c345_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Spec 1993 (#1211): the platforms of one gem name and version.
    ParityExtractor { row_id: "C346", label: "waybill:gem-platforms", cdx: c346_cdx, spdx23: c346_spdx23, spdx3: c346_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Spec 1994 (#1978): the opkg reader's scan ambiguity.
    ParityExtractor { row_id: "C347", label: "waybill:scan-ambiguity", cdx: c347_cdx, spdx23: c347_spdx23, spdx3: c347_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "C348", label: "waybill:inputs-without-reader", cdx: c348_cdx, spdx23: c348_spdx23, spdx3: c348_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Spec 2006 (#2157): marker-gated requirements the resolution excluded.
    ParityExtractor { row_id: "C349", label: "waybill:marker-excluded-deps", cdx: c349_cdx, spdx23: c349_spdx23, spdx3: c349_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "C350", label: "waybill:version-derivation", cdx: c350_cdx, spdx23: c350_spdx23, spdx3: c350_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Section D — Evidence
    // D1 evidence shape diverges — CDX `evidence.identity[].{field,
    // confidence, methods[]}` is the full CDX evidence model;
    // SPDX condenses to flat `{technique, confidence}`. The
    // `technique` strings can even differ (CDX names the concrete
    // method; SPDX uses the higher-level evidence type).
    // Presence-only.
    ParityExtractor { row_id: "D1",  label: "evidence — identity",     cdx: d1_cdx, spdx23: d1_spdx23, spdx3: d1_spdx3, directional: Directionality::PresenceOnly, order_sensitive: false, scope: Scope::Component },
    ParityExtractor { row_id: "D2",  label: "evidence — occurrences",  cdx: d2_cdx, spdx23: d2_spdx23, spdx3: d2_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
    // Section E — Compositions
    // E1 compositions: CDX preserves the full CDX-native
    // compositions[] array verbatim; SPDX uses a condensed
    // `{complete_ecosystems: [...]}` annotation per the catalog
    // doc. The shapes irreconcilably diverge; presence-only.
    ParityExtractor { row_id: "E1",  label: "ecosystem completeness",  cdx: e1_cdx, spdx23: e1_spdx23, spdx3: e1_spdx3, directional: Directionality::PresenceOnly, order_sensitive: false, scope: Scope::Document },
    // Section F — VEX
    ParityExtractor { row_id: "F1",  label: "vulnerabilities (VEX)",   cdx: f1_cdx, spdx23: f1_spdx23, spdx3: f1_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Section G — Document envelope (mostly format-shape)
    ParityExtractor { row_id: "G1",  label: "tool name + version",     cdx: g1_cdx, spdx23: g1_spdx23, spdx3: g1_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "G2",  label: "created timestamp",       cdx: empty, spdx23: empty, spdx3: empty, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "G3",  label: "data license",            cdx: empty, spdx23: empty, spdx3: empty, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "G4",  label: "document namespace",      cdx: empty, spdx23: empty, spdx3: empty, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    ParityExtractor { row_id: "G5",  label: "operator-supplied creator", cdx: g5_cdx, spdx23: g5_spdx23, spdx3: g5_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },
    // Section H — Structural-difference meta-rows
    ParityExtractor { row_id: "H1",  label: "nested vs. flat",         cdx: empty, spdx23: empty, spdx3: empty, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },
];

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    /// Milestone 1035 (#1034, #1040) — the four closure rows read the
    /// places the emitters actually write.
    ///
    /// `every_catalog_row_has_an_extractor` checks that a row and an
    /// extractor both exist; it says nothing about whether the extractor
    /// looks in the right place. An extractor pointed at a field nobody
    /// writes returns an empty set from all three formats and passes
    /// holistic parity trivially — a check that did not run, indistinguishable
    /// from one that passed. These documents are shaped like the real ones.
    #[test]
    fn the_closure_rows_extract_equal_sets_from_all_three_formats() {
        // Serialized the way the emitter serializes it, not hand-written:
        // `serde_json` orders object keys, so a hand-written literal differs
        // from what both emitters actually store and the test would be
        // asserting against a shape neither side produces.
        let patches_value = serde_json::json!([
            {"type": "backport", "resolves": [{"type": "security", "id": "CVE-2019-13232"}]},
            {"type": "backport"},
        ]);
        let patches = patches_value.to_string();
        let patches = patches.as_str();
        let cdx = serde_json::json!({
            "metadata": {"properties": [
                {"name": "waybill:nix-closure", "value": "{\"attribute\":\"default\"}"},
                {"name": "waybill:patch-evidence-grade", "value": "filename-derived"},
                {"name": "waybill:nixpkgs-security", "value": "{\"members-checked\":1}"},
                {"name": "waybill:nixpkgs-accepted-insecure", "value": "this build contains 1"},
                {"name": "waybill:nixpkgs-declaration-grade", "value": "nixpkgs-declared"},
            ]},
            "components": [{
                "name": "unzip", "version": "6.0", "purl": "pkg:generic/unzip@6.0",
                "properties": [
                    {"name": "waybill:closure-role", "value": "build-tooling"},
                    {"name": "waybill:nixpkgs-declaration", "value": "[\"vendors an EOL thing\"]"},
                ],
                // Native, not a property — the whole point of C185.
                "pedigree": {"patches": patches_value},
            }],
        });
        let envelope = |field: &str, value: &str| {
            serde_json::json!({"schema": "waybill-annotation/v1", "field": field, "value": value})
                .to_string()
        };
        let spdx23 = serde_json::json!({
            "annotations": [
                {"comment": envelope("waybill:nix-closure", "{\"attribute\":\"default\"}")},
                {"comment": envelope("waybill:patch-evidence-grade", "filename-derived")},
                {"comment": envelope("waybill:nixpkgs-security", "{\"members-checked\":1}")},
                {"comment": envelope("waybill:nixpkgs-accepted-insecure", "this build contains 1")},
                {"comment": envelope("waybill:nixpkgs-declaration-grade", "nixpkgs-declared")},
            ],
            "packages": [{
                "name": "unzip", "versionInfo": "6.0",
                "annotations": [
                    {"comment": envelope("waybill:closure-role", "build-tooling")},
                    {"comment": envelope("waybill:closure-patches", patches)},
                    {"comment": envelope("waybill:nixpkgs-declaration", "[\"vendors an EOL thing\"]")},
                ],
            }],
        });
        let spdx3 = serde_json::json!({"@graph": [
            // The document element is required: the extractor resolves
            // document scope by matching an annotation's subject against the
            // `SpdxDocument`'s own IRI, so without it every document-scope
            // row reads empty.
            {"type": "SpdxDocument", "spdxId": "SPDXRef-DOCUMENT"},
            {"type": "Annotation", "subject": "SPDXRef-DOCUMENT",
             "statement": envelope("waybill:nix-closure", "{\"attribute\":\"default\"}")},
            {"type": "Annotation", "subject": "SPDXRef-DOCUMENT",
             "statement": envelope("waybill:patch-evidence-grade", "filename-derived")},
            {"type": "Annotation", "subject": "SPDXRef-unzip",
             "statement": envelope("waybill:closure-role", "build-tooling")},
            {"type": "Annotation", "subject": "SPDXRef-unzip",
             "statement": envelope("waybill:closure-patches", patches)},
            {"type": "Annotation", "subject": "SPDXRef-DOCUMENT",
             "statement": envelope("waybill:nixpkgs-security", "{\"members-checked\":1}")},
            {"type": "Annotation", "subject": "SPDXRef-DOCUMENT",
             "statement": envelope("waybill:nixpkgs-accepted-insecure", "this build contains 1")},
            {"type": "Annotation", "subject": "SPDXRef-DOCUMENT",
             "statement": envelope("waybill:nixpkgs-declaration-grade", "nixpkgs-declared")},
            {"type": "Annotation", "subject": "SPDXRef-unzip",
             "statement": envelope("waybill:nixpkgs-declaration", "[\"vendors an EOL thing\"]")},
        ]});

        for row in ["C182", "C183", "C184", "C185", "C186", "C187", "C188", "C189"] {
            let e = EXTRACTORS
                .iter()
                .find(|e| e.row_id == row)
                .unwrap_or_else(|| panic!("{row} is registered"));
            let a = (e.cdx)(&cdx);
            let b = (e.spdx23)(&spdx23);
            let c = (e.spdx3)(&spdx3);
            // CONTROL: each side found something. Without this the equality
            // below is satisfied by three empty sets.
            assert!(!a.is_empty(), "{row}: CDX extractor found nothing");
            assert!(!b.is_empty(), "{row}: SPDX 2.3 extractor found nothing");
            assert!(!c.is_empty(), "{row}: SPDX 3 extractor found nothing");
            assert_eq!(a, b, "{row}: CDX and SPDX 2.3 disagree");
            assert_eq!(a, c, "{row}: CDX and SPDX 3 disagree");
        }
    }

    /// Spec 1651 — C243 reads the places `sbom edit --retier` writes, and
    /// agrees across the three formats. Each side must find something, or
    /// three empty sets would pass.
    #[test]
    fn s1651_c243_extracts_equal_sets_from_all_three_formats() {
        let envelope = |field: &str, value: &str| {
            serde_json::json!({"schema": "waybill-annotation/v1", "field": field, "value": value}).to_string()
        };
        let cdx = serde_json::json!({"components": [{
            "name": "waybill-fixture-r", "version": "1.0.0", "purl": "pkg:npm/waybill-fixture-r@1.0.0",
            "properties": [{"name": "waybill:retiered-from", "value": "design"}],
        }]});
        let spdx23 = serde_json::json!({"packages": [{
            "name": "waybill-fixture-r", "versionInfo": "1.0.0",
            "annotations": [{"comment": envelope("waybill:retiered-from", "design")}],
        }]});
        let spdx3 = serde_json::json!({"@graph": [
            {"type": "SpdxDocument", "spdxId": "SPDXRef-DOCUMENT"},
            {"type": "Annotation", "subject": "SPDXRef-waybill-fixture-r",
             "statement": envelope("waybill:retiered-from", "design")},
        ]});
        let e = EXTRACTORS.iter().find(|e| e.row_id == "C243").unwrap_or_else(|| panic!("C243 is registered"));
        let (a, b, c) = ((e.cdx)(&cdx), (e.spdx23)(&spdx23), (e.spdx3)(&spdx3));
        assert!(!a.is_empty() && !b.is_empty() && !c.is_empty(), "{a:?} {b:?} {c:?}");
        assert_eq!(a, b);
        assert_eq!(a, c);
    }

    /// Milestone 966 — C218 (per component) and C219 (document) read the
    /// places the emitters write, and agree across the three formats. Each
    /// side must find something, or three empty sets would pass.
    #[test]
    fn the_boot_library_rows_extract_equal_sets_from_all_three_formats() {
        let c219 = r#"{"compilers":{"ghc-9.10.3":"in-table"},"project":"ghc-9.10.3","schema":1,"system":"x86_64-linux","table":"2026-11-12"}"#;
        let c249 = r#"{"compilers":["ghc-9.10.3"],"ecosystem":"GHC","reason":"no-purl-type","schema":1}"#;
        let envelope = |field: &str, value: &str| {
            serde_json::json!({"schema": "waybill-annotation/v1", "field": field, "value": value})
                .to_string()
        };
        let cdx = serde_json::json!({
            "metadata": {"properties": [
                {"name": "waybill:ghc-boot-libraries", "value": c219},
                {"name": "waybill:compiler-advisory-identity", "value": c249},
            ]},
            "components": [{
                "name": "waybill-fixture-boot", "version": "1.0.0",
                "purl": "pkg:hackage/waybill-fixture-boot@1.0.0",
                "properties": [{"name": "waybill:boot-library-compiler", "value": "ghc-9.10.3"}],
            }],
        });
        let spdx23 = serde_json::json!({
            "annotations": [
                {"comment": envelope("waybill:ghc-boot-libraries", c219)},
                {"comment": envelope("waybill:compiler-advisory-identity", c249)},
            ],
            "packages": [{
                "name": "waybill-fixture-boot", "versionInfo": "1.0.0",
                "annotations": [{"comment": envelope("waybill:boot-library-compiler", "ghc-9.10.3")}],
            }],
        });
        let spdx3 = serde_json::json!({"@graph": [
            {"type": "SpdxDocument", "spdxId": "SPDXRef-DOCUMENT"},
            {"type": "Annotation", "subject": "SPDXRef-DOCUMENT",
             "statement": envelope("waybill:ghc-boot-libraries", c219)},
            {"type": "Annotation", "subject": "SPDXRef-DOCUMENT",
             "statement": envelope("waybill:compiler-advisory-identity", c249)},
            {"type": "Annotation", "subject": "SPDXRef-waybill-fixture-boot",
             "statement": envelope("waybill:boot-library-compiler", "ghc-9.10.3")},
        ]});
        for row in ["C218", "C219", "C249"] {
            let e = EXTRACTORS
                .iter()
                .find(|e| e.row_id == row)
                .unwrap_or_else(|| panic!("{row} is registered"));
            let (a, b, c) = ((e.cdx)(&cdx), (e.spdx23)(&spdx23), (e.spdx3)(&spdx3));
            assert!(!a.is_empty(), "{row}: CDX extractor found nothing");
            assert!(!b.is_empty(), "{row}: SPDX 2.3 extractor found nothing");
            assert!(!c.is_empty(), "{row}: SPDX 3 extractor found nothing");
            assert_eq!(a, b, "{row}: CDX and SPDX 2.3 disagree");
            assert_eq!(a, c, "{row}: CDX and SPDX 3 disagree");
        }
    }

    /// Milestone 1436 — C220 reads the document-scope slot each emitter
    /// writes, and agrees across the three formats; absent everywhere when
    /// nothing is unscoped. Each side must find something, or three empty
    /// sets would pass.
    #[test]
    fn the_c220_row_extracts_equal_sets_from_all_three_formats() {
        let envelope = |field: &str, value: &str| {
            serde_json::json!({"schema": "waybill-annotation/v1", "field": field, "value": value})
                .to_string()
        };
        let cdx = serde_json::json!({
            "metadata": {"properties": [{"name": "waybill:vex-claims-unscoped", "value": "2"}]},
            "components": [],
        });
        let spdx23 = serde_json::json!({
            "annotations": [{"comment": envelope("waybill:vex-claims-unscoped", "2")}],
            "packages": [],
        });
        let spdx3 = serde_json::json!({"@graph": [
            {"type": "SpdxDocument", "spdxId": "SPDXRef-DOCUMENT"},
            {"type": "Annotation", "subject": "SPDXRef-DOCUMENT",
             "statement": envelope("waybill:vex-claims-unscoped", "2")},
        ]});
        let e = EXTRACTORS.iter().find(|e| e.row_id == "C220").expect("C220 is registered");
        assert_eq!(e.label, "waybill:vex-claims-unscoped");
        let (a, b, c) = ((e.cdx)(&cdx), (e.spdx23)(&spdx23), (e.spdx3)(&spdx3));
        assert!(!a.is_empty(), "C220: CDX extractor found nothing");
        assert!(!b.is_empty(), "C220: SPDX 2.3 extractor found nothing");
        assert!(!c.is_empty(), "C220: SPDX 3 extractor found nothing");
        assert_eq!(a, b, "C220: CDX and SPDX 2.3 disagree");
        assert_eq!(a, c, "C220: CDX and SPDX 3 disagree");

        let empty = serde_json::json!({"metadata": {"properties": []}, "components": []});
        assert!((e.cdx)(&empty).is_empty(), "absent means absent");
    }

    /// Run the four closure rows over documents emitted by a real scan.
    ///
    /// Opt-in: set `WAYBILL_TEST_CLOSURE_DOCS` to a directory holding
    /// `t36.cdx.json`, `t36.spdx23.json` and `t36.spdx3.json`. The synthetic
    /// fixture above pins the shapes; this pins that the shapes are the ones
    /// waybill actually writes, which is the half a fixture cannot prove.
    #[test]
    fn closure_rows_agree_on_documents_from_a_real_scan() {
        let Ok(dir) = std::env::var("WAYBILL_TEST_CLOSURE_DOCS") else {
            return;
        };
        let load = |n: &str| -> serde_json::Value {
            serde_json::from_slice(
                &std::fs::read(std::path::Path::new(&dir).join(n)).expect("document present"),
            )
            .expect("document parses")
        };
        let (cdx, spdx23, spdx3) =
            (load("t36.cdx.json"), load("t36.spdx23.json"), load("t36.spdx3.json"));
        for row in ["C182", "C183", "C184", "C185", "C186", "C187", "C188", "C189"] {
            let e = EXTRACTORS.iter().find(|e| e.row_id == row).unwrap();
            let (a, b, c) = ((e.cdx)(&cdx), (e.spdx23)(&spdx23), (e.spdx3)(&spdx3));
            println!("{row}: cdx={} spdx23={} spdx3={}", a.len(), b.len(), c.len());
            assert!(!a.is_empty(), "{row}: CDX empty on a real closure scan");
            assert_eq!(a, b, "{row}: CDX vs SPDX 2.3");
            assert_eq!(a, c, "{row}: CDX vs SPDX 3");
        }
    }

    #[test]
    fn extractors_table_is_sorted_by_row_id() {
        let mut last: Option<&str> = None;
        for e in EXTRACTORS {
            if let Some(prev) = last {
                assert!(
                    natural_compare(prev, e.row_id),
                    "EXTRACTORS not sorted: {prev} >= {}",
                    e.row_id
                );
            }
            last = Some(e.row_id);
        }
    }

    /// Milestone 170 US3: every ParityExtractor.label MUST be unique
    /// across the EXTRACTORS table. Would have caught the C44/C104
    /// collision on `waybill:graph-completeness` at PR time.
    ///
    /// If this test fails: two rows share a `label` value. The right
    /// fix is almost always to retire one row (see the m170 handling
    /// of C44 for the canonical precedent) — not to add an allowlist
    /// entry here. The parity-catalog's whole point is that each
    /// annotation name has ONE canonical extractor triple.
    #[test]
    fn extractors_have_unique_labels() {
        let mut by_label: std::collections::HashMap<&str, Vec<&str>> =
            std::collections::HashMap::new();
        for e in EXTRACTORS {
            by_label.entry(e.label).or_default().push(e.row_id);
        }
        let collisions: Vec<(&&str, &Vec<&str>)> = by_label
            .iter()
            .filter(|(_, ids)| ids.len() > 1)
            .collect();
        assert!(
            collisions.is_empty(),
            "duplicate label(s) in EXTRACTORS: {:?}",
            collisions
        );
    }

    /// Compare row IDs naturally — A1 < A2 < ... < A12 < B1.
    fn natural_compare(a: &str, b: &str) -> bool {
        let (a_section, a_num) = split_id(a);
        let (b_section, b_num) = split_id(b);
        match a_section.cmp(&b_section) {
            std::cmp::Ordering::Less => true,
            std::cmp::Ordering::Greater => false,
            std::cmp::Ordering::Equal => a_num < b_num,
        }
    }
    fn split_id(id: &str) -> (char, u32) {
        let section = id.chars().next().unwrap();
        let num: u32 = id[1..]
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect::<String>()
            .parse()
            .unwrap_or(0);
        (section, num)
    }

    // ---- Spec 1723 (US3): each catalog row's scope ----

    fn catalog_rows() -> Vec<super::super::catalog::CatalogRow> {
        let mapping_path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("docs/reference/sbom-format-mapping.md");
        super::super::catalog::parse_mapping_doc(&mapping_path)
    }

    /// SC-004: every catalog row states exactly one scope.
    #[test]
    fn s1723_every_catalog_row_has_a_scope() {
        let rows = catalog_rows();
        let missing: Vec<&str> = rows.iter().filter(|r| r.scope.is_none()).map(|r| r.id.as_str()).collect();
        assert!(missing.is_empty(), "catalog rows without a valid scope: {missing:?}");
        assert_eq!(rows.len(), EXTRACTORS.len());
    }

    /// The parse's control: a row whose last cell is not a scope has none.
    #[test]
    fn s1723_a_row_without_a_valid_scope_has_none() {
        use super::super::catalog::{parse_mapping_doc_str, Scope};
        let rows = parse_mapping_doc_str(
            "| C1 | `waybill:a` | x | y | z | why | component |\n| C2 | `waybill:b` | x | y | z | why |\n| C3 | `waybill:c` | x | y | z | why | everywhere |\n",
        );
        let scopes: Vec<Option<Scope>> = rows.iter().map(|r| r.scope).collect();
        assert_eq!(scopes, [Some(Scope::Component), None, None]);
    }

    /// FR-005: the catalog's scope for each row equals its extractor's.
    #[test]
    fn s1723_the_catalog_scope_equals_the_extractors() {
        let rows = catalog_rows();
        let by_id: std::collections::BTreeMap<&str, _> = rows.iter().map(|r| (r.id.as_str(), r.scope)).collect();
        let differ: Vec<String> = EXTRACTORS
            .iter()
            .filter(|e| by_id.get(e.row_id).copied().flatten() != Some(e.scope))
            .map(|e| format!("{}: catalog {:?}, extractor {:?}", e.row_id, by_id.get(e.row_id), e.scope))
            .collect();
        assert!(differ.is_empty(), "scopes differ: {differ:#?}");
    }

    /// FR-005: an extractor that reads one `waybill:` property reads it only
    /// at its declared scope. Each key is put once in `metadata.properties`
    /// and once on a component, with values of the shapes rows carry. C23's
    /// label is a prefix (`waybill:trace-integrity-*`), so it is not probed
    /// (`measurements/scope.tsv`).
    #[test]
    fn s1723_each_property_extractor_reads_its_key_at_its_scope() {
        use super::super::catalog::Scope;
        let key_re = regex::Regex::new(r"^waybill:[a-z0-9:-]+$").unwrap();
        let values = ["x", "1", "true", r#"["x"]"#, r#"{"x":1}"#, r#"[{"x":1}]"#];
        let reads = |e: &ParityExtractor, doc_level: bool| {
            values.iter().any(|v| {
                let prop = serde_json::json!([{ "name": e.label, "value": v }]);
                let doc = if doc_level {
                    serde_json::json!({ "metadata": { "properties": prop }, "components": [] })
                } else {
                    serde_json::json!({ "metadata": {}, "components": [{ "bom-ref": "a", "name": "a", "properties": prop }] })
                };
                !(e.cdx)(&doc).is_empty()
            })
        };
        let mut probed = 0;
        let mut wrong = Vec::new();
        for e in EXTRACTORS.iter().filter(|e| key_re.is_match(e.label)) {
            let (at_doc, at_comp) = (reads(e, true), reads(e, false));
            if !at_doc && !at_comp {
                continue;
            }
            probed += 1;
            let found = match (at_doc, at_comp) {
                (true, false) => Some(Scope::Document),
                (false, true) => Some(Scope::Component),
                _ => None,
            };
            if found != Some(e.scope) {
                wrong.push(format!("{} ({}): declared {:?}, reads document={at_doc} component={at_comp}", e.row_id, e.label, e.scope));
            }
        }
        assert!(wrong.is_empty(), "extractors reading at another scope: {wrong:#?}");
        assert!(probed >= 200, "the probe read only {probed} rows");
    }

    #[test]
    fn every_catalog_row_has_an_extractor() {
        let mapping_path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("docs/reference/sbom-format-mapping.md");
        let rows = super::super::catalog::parse_mapping_doc(&mapping_path);
        let extractor_ids: std::collections::BTreeSet<&str> =
            EXTRACTORS.iter().map(|e| e.row_id).collect();
        let missing: Vec<&str> = rows
            .iter()
            .map(|r| r.id.as_str())
            .filter(|id| !extractor_ids.contains(id))
            .collect();
        assert!(
            missing.is_empty(),
            "catalog rows without extractors: {missing:?}"
        );
        let row_ids: std::collections::BTreeSet<&str> =
            rows.iter().map(|r| r.id.as_str()).collect();
        let orphans: Vec<&str> = EXTRACTORS
            .iter()
            .map(|e| e.row_id)
            .filter(|id| !row_ids.contains(id))
            .collect();
        assert!(
            orphans.is_empty(),
            "EXTRACTORS entries without catalog rows: {orphans:?}"
        );
    }

    /// Spec 1533 (research R8): a test-scoped binary moves its role to
    /// `software_additionalPurpose`; A13 still reads it.
    #[test]
    fn a13_reads_the_role_of_a_test_scoped_binary() {
        let doc = serde_json::json!({"@graph": [
            {"type": "software_Package", "spdxId": "p1", "software_packageUrl": "pkg:generic/t?file-sha256=1",
             "software_primaryPurpose": "test", "software_additionalPurpose": ["application"]},
            {"type": "software_Package", "spdxId": "p2", "software_packageUrl": "pkg:generic/u?file-sha256=2",
             "software_primaryPurpose": "test"},
            {"type": "Annotation", "subject": "p1", "statement": "{\"field\":\"waybill:binary-class\"}"},
            {"type": "Annotation", "subject": "p2", "statement": "{\"field\":\"waybill:binary-class\"}"}
        ]});
        let got = spdx3_binary_role(&doc);
        assert_eq!(got.into_iter().collect::<Vec<_>>(), vec!["pkg:generic/t?file-sha256=1=application".to_string()]);
    }
}
