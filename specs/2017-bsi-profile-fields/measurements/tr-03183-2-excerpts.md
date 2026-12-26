# BSI TR-03183-2 v2.1.0 (20 August 2025): the clauses this spec implements

Source: https://www.bsi.bund.de/SharedDocs/Downloads/EN/BSI/Publications/TechGuidelines/TR03183/BSI-TR-03183-2_v2_1_0.pdf (fetched 2026-12-26, 37 pages). Transcribed from the pages named; quotes are verbatim.

## §5.2.2, Table 3 (page 13–14): required for each component

- **Component version:** "Identifier used by the creator to specify changes in the component to a previously created version. The following points apply to determine a version in this order:
  1. Existing identifiers MUST NOT be changed for this purpose.
  2. Identifiers according to Semantic Versioning or alternatively Calendar Versioning SHOULD be used if one determines the versioning scheme; this is often the component creator.
  3. If no version is assigned this MUST be the modification date of the file expressed as date-time according to RFC 3339 section 5.6. To determine the creation time the file metadata MUST be consulted."
- **Executable property:** "Describes whether the component is executable; possible values are "executable" and "non-executable"; see also Appendix, section 8.1.4"
- **Archive property:** "Describes whether the component is an archive; possible values are "archive" and "no archive"; see also Appendix, section 8.1.5"
- **Structured property:** "Describes whether the component is a structured file, i.e. metadata of the contents is still present (see section 3.2.1); possible values are "structured" and "unstructured"; see also Appendix, section 8.1.6. If a component contains both structured and unstructured parts the value "structured" MUST be used."

## §8.1 (pages 18–19): explanations

- **§8.1.2 Component:** "In this Technical Guideline a "component" is typically a single executable file or an archive file; however, also logical components can be used as an abstraction level, which is recommended for linking to other SBOMs." Notes: "An archive can be an executable file, too."
- **§8.1.4 Executable property:** "Examples for executable files include compiled binaries ("executables"), interpreted code (e.g. Python, Shell, Java) and shared libraries. Not covered by the term are, e.g. configuration files, graphic files, documentation."
- **§8.1.5 Archive property:** "An archive is a combination of multiple components." Notes: "Compression of an archive does not change this property."
- **§8.1.6 Structured property:** "Structured archives contain metadata so that the original components can still be determined afterwards. Examples include containers, packages, ISO images, and archives as .zip, .tar, .tar.gz, .7z. Unstructured archives do not contain such metadata, i.e. information about their structure is not embedded in the file. Examples for unstructured archives include firmware images or other archives that are not decomposable into their original components." Notes: "Binaries containing statically linked libraries are unstructured, executable files, with the exception of self-extracting archives which are structured archives while they are executable files and potentially contain a statically linked decompression algorithm."
- **§8.1.7, Table 7, examples** (Executable / Archive / Structured):

  | Example | Executable | Archive | Structured | Comment |
  |---|---|---|---|---|
  | Configuration file | – | – | – / ✓ | Not required to be listed in an SBOM. |
  | rpm package | – | ✓ | ✓ | |
  | Python script | ✓ | – | – | |
  | Binary with integrated SBOM | ✓ | – | ✓ | |
  | Firmware image | ✓ | – / ✓ | – | |
  | Self-extracting archive | ✓ | ✓ | ✓ | |

## §8.2 (pages 24, 27–28): mapping

- **Component version:** SPDX 3.0.1 `software_Package.software_packageVersion`; CycloneDX 1.6 `components[].version` (or `metadata.component.version`).
- **Executable / archive / structured:** CycloneDX 1.6 `components[].properties` named `bsi:component:executable`, `bsi:component:archive`, `bsi:component:structured`, value the property's value. SPDX 3.0.1: a `software_File` linked from the package by `hasDistributionArtifact` (`completeness: complete`), with `software_additionalPurpose` and the comment "software_additionalPurpose field is used to indicate the properties of BSI TR-03183-2". Notes:
  - "Add "executable" to the "software_additionalPurpose" list if the component is executable; otherwise, do not add it."
  - "Add "archive" to the "software_additionalPurpose" list if the component is an archive; otherwise, do not add it."
  - "Add "container" to the "software_additionalPurpose" list if the component is a structured file; otherwise, do not add it."
  - "Add "firmware" to the "software_additionalPurpose" list if the component is not a structured file; otherwise, do not add it."
