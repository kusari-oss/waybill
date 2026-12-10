use std::path::PathBuf;

use clap::{Args, ValueEnum};

use crate::attestation::serializer;
use crate::enrich::lockfile_source::LockfileSource;
use crate::enrich::pipeline::EnrichmentPipeline;
use crate::generate::cyclonedx::builder::{CycloneDxBuilder, CycloneDxConfig};
use crate::generate::cyclonedx::serializer::write_cyclonedx_json;
use crate::resolve::pipeline::{ResolutionConfig, ResolutionPipeline};

/// What to include in the SBOM component list.
#[derive(Clone, Debug, Default, ValueEnum)]
pub enum SbomScope {
    /// Only resolved packages with PURLs (default)
    #[default]
    Packages,
    /// Packages plus source files observed during the build, with hashes
    Source,
}

#[derive(Args)]
pub struct GenerateArgs {
    /// Path to attestation JSON file
    pub attestation_file: PathBuf,

    /// Output format
    #[arg(long, default_value = "cyclonedx-json")]
    pub format: String,

    /// SBOM output path
    #[arg(long, default_value = "waybill.cdx.json")]
    pub output: PathBuf,

    /// Spec 1708: the CycloneDX specification version written, `1.6` (the
    /// default) or `1.7`. Only `specVersion` differs between the two; every
    /// document waybill writes is valid as either. SPDX output ignores it.
    #[arg(
        long = "cyclonedx-version",
        value_name = "VERSION",
        value_enum,
        env = "WAYBILL_CYCLONEDX_VERSION",
        default_value = "1.6"
    )]
    pub cyclonedx_version: crate::generate::cyclonedx::CycloneDxVersion,

    /// What to include: packages (default) or source (packages + source files)
    #[arg(long, value_enum, default_value = "packages")]
    pub scope: SbomScope,

    /// Omit per-component hashes from output
    #[arg(long)]
    pub no_hashes: bool,

    /// Also run enrichment (license, VEX, supplier)
    #[arg(long)]
    pub enrich: bool,

    /// Path to a lockfile for dependency relationship enrichment
    #[arg(long)]
    pub lockfile: Option<PathBuf>,

    /// Timeout per deps.dev API call in milliseconds
    #[arg(long, default_value = "5000")]
    pub deps_dev_timeout: u64,

    /// Skip online PURL existence validation
    #[arg(long)]
    pub skip_purl_validation: bool,

    /// VEX override file for manual triage states
    #[arg(long)]
    pub vex_overrides: Option<PathBuf>,

    /// Output generation summary as JSON to stdout
    #[arg(long)]
    pub json: bool,

    /// Milestone 073: identifiers to attach to the emitted
    /// build-tier SBOM. Forwarded from the `waybill trace run`
    /// dedicated identifier flags (`--repo`, `--git-ref`, `--image-id`,
    /// `--attestation`, `--id <scheme>=<value>`). The list is
    /// pre-assembled by `cli/run.rs::execute` before calling
    /// `generate::execute`. Default empty.
    #[arg(skip)]
    pub identifiers: Vec<waybill::binding::identifiers::Identifier>,

    /// Milestone 076: per-component user-defined identifiers from
    /// `--component-id <PURL>=<scheme>:<value>` flags on
    /// `waybill trace run`. Threaded through to the CycloneDX builder
    /// so per-component matching can fire on the emitted build-tier
    /// SBOM.
    #[arg(skip)]
    pub component_identifiers:
        Vec<waybill::binding::identifiers::component_id::ComponentIdentifierFlag>,

    /// Milestone 077: operator-supplied overrides for the root
    /// component's name + version, threaded from `waybill trace run`'s
    /// `--root-name` / `--root-version` flags. Per research §6 this
    /// field is `#[arg(skip)]` because the `waybill sbom generate`
    /// subcommand itself does NOT receive new flags — overriding the
    /// root component on a re-emit-from-attestation flow has ambiguous
    /// semantics. The override only takes effect when populated by
    /// `cli/run.rs::execute` from the trace-run flags.
    #[arg(skip)]
    pub root_override: crate::generate::RootComponentOverride,

    /// Milestone 080: user-provided SBOM metadata aggregated from
    /// `waybill trace run`'s new flags (`--creator` / `--annotator` /
    /// `--annotation-comment` / `--metadata-comment` /
    /// `--scan-target-name` / `--metadata-file`). `#[arg(skip)]` for
    /// the same reason as `root_override`: `waybill sbom generate`
    /// itself does NOT receive these flags; the field is populated
    /// only via `cli/run.rs::execute`.
    #[arg(skip)]
    pub user_metadata: waybill::binding::user_metadata::UserMetadata,

    /// Milestone 081: operator-asserted CISA SBOM Type override
    /// threaded from `waybill trace run`'s `--sbom-type <type>`
    /// flag. Same `#[arg(skip)]` rationale as `root_override` and
    /// `user_metadata` — the standalone `waybill sbom generate`
    /// subcommand does not receive new flags. Populated only by
    /// `cli/run.rs::execute` from the trace-run flag.
    #[arg(skip)]
    pub sbom_type_override:
        Option<crate::generate::lifecycle_phases::SbomType>,
}

pub async fn execute(args: GenerateArgs, offline: bool) -> anyhow::Result<()> {
    let _ = offline; // TODO: gate deps.dev enrichment when wired into generate flow.
    tracing::info!(
        attestation = %args.attestation_file.display(),
        "Loading attestation"
    );

    // Load the attestation
    let statement = serializer::read_attestation(&args.attestation_file)?;

    // Resolve components from attestation data
    let resolve_config = ResolutionConfig {
        deps_dev_timeout: std::time::Duration::from_millis(args.deps_dev_timeout),
        skip_online_validation: args.skip_purl_validation,
    };
    let pipeline = ResolutionPipeline::new(resolve_config);
    let mut components = pipeline.resolve(&statement).await?;

    tracing::info!(count = components.len(), "Components resolved");

    if components.is_empty() {
        anyhow::bail!("resolution produced zero components from attestation");
    }

    // Run enrichment sources
    let mut enrichment = EnrichmentPipeline::new();

    // Add lockfile source if specified
    if let Some(ref lockfile_path) = args.lockfile {
        if let Some(lockfile_type) = LockfileSource::detect(lockfile_path) {
            tracing::info!(
                path = %lockfile_path.display(),
                kind = ?lockfile_type,
                "Adding lockfile enrichment source"
            );
            let source = LockfileSource::new(lockfile_path.clone(), lockfile_type);
            enrichment.add_source(Box::new(source));
        } else {
            tracing::warn!(
                path = %lockfile_path.display(),
                "Unrecognized lockfile format, skipping relationship enrichment"
            );
        }
    }

    let relationships = enrichment.enrich(&mut components)?;
    tracing::info!(
        relationships = relationships.len(),
        "Enrichment complete"
    );

    // Determine target name from attestation subject
    let target_name = statement
        .subject
        .first()
        .map(|s| s.name.as_str())
        .unwrap_or("unknown");

    // Build CycloneDX SBOM. generate is only invoked from a trace-sourced
    // attestation, so the context is always a build-time trace here; the
    // scan subcommand carries its own context through its own orchestrator.
    let cdx_config = CycloneDxConfig {
        // #1170: `sbom generate` reads an attestation, not an --image
        // target, so main-module detection is the right subject rule.
        scan_target_kind: crate::generate::root_selector::ScanTargetKind::Path,
        include_hashes: !args.no_hashes,
        include_source_files: matches!(args.scope, SbomScope::Source),
        scan_roots: Vec::new(),
        generation_context: waybill_common::attestation::metadata::GenerationContext::BuildTimeTrace,
        // Trace-mode doesn't distinguish dev/prod at capture time.
        include_dev: false,
        // Milestone 221 US4 — `waybill sbom generate` doesn't
        // receive `--sbom-version` (it takes an attestation as input,
        // not a scan target). Leave as `None` to preserve byte-identity
        // per FR-009. If a future spec adds an equivalent flag on this
        // subcommand, thread it through here.
        sbom_version: None,
        enrichment_degraded: None,
        version: args.cyclonedx_version,
        // Spec 1712: `sbom generate` takes no `--profile`.
        bsi: false,
    };
    let builder = CycloneDxBuilder::new(cdx_config)
        // Milestone 073 — propagate manual identifier flags to the
        // builder. Build-tier scans don't auto-detect; manual only.
        .with_identifiers(args.identifiers.clone())
        // Milestone 076 — propagate per-component user-defined
        // identifiers so build-tier `waybill trace run` honors
        // `--component-id` matches against the emitted CDX
        // `components[]`.
        .with_component_identifiers(args.component_identifiers.clone())
        // Milestone 077 — propagate the operator-supplied root-
        // component override from the trace-run flags
        // (`--root-name` / `--root-version`). Empty by default for
        // the standalone `waybill sbom generate` invocation per
        // research §6.
        .with_root_override(args.root_override.clone())
        // Milestone 080 — propagate user-supplied SBOM metadata from
        // the trace-run flags. Empty by default for the standalone
        // `waybill sbom generate` invocation.
        .with_user_metadata(args.user_metadata.clone())
        // Milestone 081 — propagate the operator-asserted CISA
        // SBOM Type override from `waybill trace run --sbom-type
        // <type>`. None by default for the standalone
        // `waybill sbom generate` invocation.
        .with_sbom_type_override(args.sbom_type_override)
        // #1197 — the compiler pipeline captured by `waybill trace` lands in
        // `BuildTracePredicate.compiler_pipeline`, and until now nothing read
        // it back out. The comment at `scan_cmd.rs:5207` asserted that it
        // reached the emitter "via the `sbom generate --attestation` code
        // path"; this is that path, and it mentioned the field zero times. So
        // C130 `waybill:source-read-set` and C131 `waybill:read-set-source`
        // were unreachable from every entry point, not just from `sbom scan`.
        //
        // This is the seam rather than `scan_cmd.rs:5207` because `sbom scan`
        // does not trace: feeding it eBPF-captured data is #1142's larger
        // problem. Here the parsed statement is already in hand, and
        // `trace_integrity` is already read off the same predicate below.
        //
        // `None` for any attestation whose trace captured no compiler
        // invocations, which keeps output byte-identical for every existing
        // attestation (the producer elides the field in that case --
        // `cli/scan.rs:851`).
        .with_compiler_pipeline(statement.predicate.compiler_pipeline.clone());
    let bom = builder.build(
        &components,
        &relationships,
        &statement.predicate.trace_integrity,
        target_name,
        // Trace-sourced SBOMs never read installed-package databases; no
        // ecosystem can claim `aggregate: complete` here.
        &[],
        // Trace-sourced SBOMs don't walk JARs, so no Maven scan-target
        // coord is available. `metadata.component` stays on the
        // generic `pkg:generic/<target>@0.0.0` placeholder.
        None,
    )?;

    // Write output
    write_cyclonedx_json(&bom, &args.output)?;

    let component_count = components.len();
    tracing::info!(
        output = %args.output.display(),
        components = component_count,
        relationships = relationships.len(),
        "SBOM generated"
    );

    if args.json {
        let summary = serde_json::json!({
            "output_file": args.output.to_string_lossy(),
            "format": args.format,
            "components": component_count,
            "relationships": relationships.len(),
            "scope": format!("{:?}", args.scope),
            "hashes_included": !args.no_hashes,
        });
        println!("{}", serde_json::to_string_pretty(&summary)?);
    }

    Ok(())
}
