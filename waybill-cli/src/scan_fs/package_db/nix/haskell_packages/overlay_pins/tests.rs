//! Spec 1675 (T010). Each case writes a small tree and reads it.

use super::*;

const SHA_B32: &str = "1zym9yia0is8wxfd6d1ldwvvghwxg4ww3y4lrxnyb2nk60ig29ly";
const SHA_HEX: &str = "9e26f12230d38ae56dcf94f8c139799dc3b7376f3434d35ce74847a0a24fd5ff";
const REV: &str = "0123456789abcdef0123456789abcdef01234567";

fn tree(files: &[(&str, &str)]) -> (tempfile::TempDir, OverlayPins) {
    let d = tempfile::tempdir().unwrap();
    let mut nix = Vec::new();
    for (path, body) in files {
        let p = d.path().join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, body).unwrap();
        if path.ends_with(".nix") {
            nix.push(p);
        }
    }
    nix.sort();
    let pins = read(d.path(), &nix);
    (d, pins)
}

fn cabal2nix(name: &str, version: &str, src: &str) -> String {
    format!(
        "{{ mkDerivation, base, lib, fetchgit, waybill-fixture-dep }}:\nmkDerivation {{\n  pname = \"{name}\";\n  version = {version};\n  {src}\n  libraryHaskellDepends = [ base waybill-fixture-dep ];\n  license = lib.licenses.bsd3;\n}}\n"
    )
}

fn applied<'a>(pins: &'a OverlayPins, name: &str) -> &'a OverlayPin {
    match pins.get(name) {
        Some(PinVerdict::Apply(p)) => p,
        other => panic!("{name}: {other:?}"),
    }
}

#[test]
fn s1675_call_package_in_an_overlay_is_a_pin_with_the_tarball_hash() {
    let (_d, pins) = tree(&[
        ("flake.nix", "{ outputs = _: { overlay = final: prev: { haskellPackages = prev.haskellPackages.override { overrides = hfinal: hprev: { waybill-fixture-a = hfinal.callPackage ./nix/a.nix { }; }; }; }; }; }"),
        ("nix/a.nix", &cabal2nix("waybill-fixture-a", "\"1.5.0\"", &format!("sha256 = \"{SHA_B32}\";"))),
    ]);
    let p = applied(&pins, "waybill-fixture-a");
    assert_eq!(p.form, PinForm::Cabal2nixFile);
    assert_eq!(p.file, "nix/a.nix");
    assert_eq!(p.version, PinVersion::Literal("1.5.0".into()));
    assert_eq!(p.src, PinSrc::Hackage);
    assert_eq!(p.source_hash.as_deref(), Some(SHA_HEX));
    assert_eq!(p.relations.as_deref(), Some(&["base".to_string(), "waybill-fixture-dep".to_string()][..]));
}

#[test]
fn s1675_packages_from_directory_in_compose_extensions_pins_each_file_git_without_hash() {
    // The public shape (research R0), with synthetic names.
    let (_d, pins) = tree(&[
        ("flake.nix", "{ outputs = _: { overlays.default = self: super: { haskell = super.haskell // { packages = super.haskell.packages // { ghc96 = super.haskell.packages.ghc96.override (oldArgs: { overrides = self.lib.foldr super.lib.composeExtensions (oldArgs.overrides or (_: _: { })) [ (packagesFromDirectory { directory = ./nix/deps; }) ]; }); }; }; }; }; }"),
        ("nix/deps/waybill-fixture-b.nix", &cabal2nix("waybill-fixture-b", "\"2.3.0.0\"", &format!("src = fetchgit {{ url = \"https://user:secret@example.invalid/b\"; rev = \"{REV}\"; sha256 = \"{SHA_B32}\"; }};"))),
    ]);
    let p = applied(&pins, "waybill-fixture-b");
    assert_eq!(p.form, PinForm::PackagesFromDirectory);
    assert_eq!(p.src, PinSrc::Git { url: "https://example.invalid/b".into(), rev: REV.into() });
    assert_eq!(p.source_hash, None, "a git checkout's sha256 is not the release's");
}

#[test]
fn s1675_compose_many_extensions_is_an_overlay() {
    let (_d, pins) = tree(&[
        ("flake.nix", "{ outputs = _: { overlays.default = self: super: { hp = self.haskellPackages.override (old: { overrides = self.lib.composeManyExtensions [ (hlib.packagesFromDirectory { directory = ./deps; }) ]; }); }; }; }"),
        ("deps/waybill-fixture-c.nix", &cabal2nix("waybill-fixture-c", "\"0.1\"", "")),
    ]);
    assert!(matches!(pins.get("waybill-fixture-c"), Some(PinVerdict::Apply(_))), "{pins:?}");
}

#[test]
fn s1675_a_let_in_overlay_body_keeps_its_pins() {
    // `hfinal: hprev: let … in { … }`: `;` at the lambda's depth inside `let`.
    let (_d, pins) = tree(&[(
        "nix/overlays/deps.nix",
        "{ haskell, ... }:\nhfinal: hprev:\nlet\n  inherit (haskell.lib.compose) dontCheck;\nin\n{\n  waybill-fixture-d = hfinal.callHackageDirect {\n    pkg = \"waybill-fixture-d\";\n    ver = \"0.4.1.0\";\n    sha256 = \"sha256-nibTRzDFS/cXUsplF4RFObzzsTXhKOK3hUGrn5Xoc+8=\";\n  } { };\n  waybill-fixture-e = hprev.callHackage \"waybill-fixture-e\" \"1.2.3\" { };\n}\n",
    )]);
    let d = applied(&pins, "waybill-fixture-d");
    assert_eq!(d.form, PinForm::CallHackageDirect);
    assert_eq!(d.version, PinVersion::Literal("0.4.1.0".into()));
    assert_eq!(d.source_hash.as_deref(), Some("9e26d34730c54bf71752ca6517844539bcf3b135e128e2b78541ab9f95e873ef"));
    assert_eq!(d.relations, None);
    let e = applied(&pins, "waybill-fixture-e");
    assert_eq!(e.form, PinForm::CallHackage);
    assert_eq!(e.source_hash, None);
}

#[test]
fn s1675_package_source_overrides_reads_strings_not_paths() {
    let (_d, pins) = tree(&[(
        "flake.nix",
        "{ outputs = _: { o = final: prev: { hp = prev.haskellPackages.extend (hlib.packageSourceOverrides { waybill-fixture-app = ./.; waybill-fixture-f = \"3.0.1\"; }); }; }; }",
    )]);
    assert_eq!(applied(&pins, "waybill-fixture-f").version, PinVersion::Literal("3.0.1".into()));
    assert!(!pins.contains_key("waybill-fixture-app"), "a path is the project, not a pin");
}

#[test]
fn s1675_the_projects_own_call_package_outside_an_overlay_is_not_a_pin() {
    // moat's shape: building the project, not replacing a dependency.
    let (_d, pins) = tree(&[
        ("flake.nix", "{ outputs = { self, nixpkgs }: { packages = eachHaskell (haskell: haskellPackages.${haskell}.callPackage ./waybill-fixture-app.nix { }); }; }"),
        ("waybill-fixture-app.nix", &cabal2nix("waybill-fixture-app", "\"0.1\"", "src = ./.;")),
    ]);
    assert!(pins.is_empty(), "{pins:?}");
}

#[test]
fn s1675_an_inline_pin_outside_an_overlay_is_not_a_pin() {
    let (_d, pins) = tree(&[("default.nix", "let x = pkgs.haskellPackages.callHackage \"waybill-fixture-g\" \"9.9\" { }; in x")]);
    assert!(pins.is_empty(), "{pins:?}");
}

#[test]
fn s1675_an_unreferenced_cabal2nix_file_is_not_a_pin() {
    let (_d, pins) = tree(&[
        ("flake.nix", "{ outputs = _: { o = final: prev: { hp = prev.haskellPackages.override { overrides = hf: hp: { }; }; }; }; }"),
        ("nix/orphan.nix", &cabal2nix("waybill-fixture-h", "\"1.0\"", "")),
    ]);
    assert!(pins.is_empty(), "{pins:?}");
}

#[test]
fn s1675_a_builder_other_than_cabal2nix_is_not_a_pin() {
    // `stdenvNoCC.mkDerivation` (measured: two such Go packages in the corpus).
    let (_d, pins) = tree(&[
        ("flake.nix", "{ outputs = _: { o = final: prev: { hp = prev.haskellPackages.override { overrides = hf: hp: { waybill-fixture-cli = final.callPackage ./cli.nix { }; }; }; }; }; }"),
        ("cli.nix", "{ stdenvNoCC, lib }:\nstdenvNoCC.mkDerivation { pname = \"waybill-fixture-cli\"; version = \"1.0\"; }\n"),
    ]);
    assert!(pins.is_empty(), "{pins:?}");
}

#[test]
fn s1675_comments_hide_a_pin_but_a_hash_in_a_string_does_not() {
    let (_d, pins) = tree(&[(
        "flake.nix",
        "{ o = final: prev: { hp = prev.haskellPackages.override { overrides = hf: hp: {\n  # waybill-fixture-i = hp.callHackage \"waybill-fixture-i\" \"1.0\" { };\n  /* waybill-fixture-j = hp.callHackage \"waybill-fixture-j\" \"1.0\" { }; */\n  waybill-fixture-k = hp.callHackage \"waybill-fixture-k\" \"2.0#x\" { };\n}; }; }; }",
    )]);
    assert_eq!(pins.keys().collect::<Vec<_>>(), vec!["waybill-fixture-k"]);
}

#[test]
fn s1675_a_non_literal_version_is_unread() {
    let (_d, pins) = tree(&[
        ("flake.nix", "{ o = final: prev: { hp = prev.haskellPackages.override { overrides = hf: hp: { waybill-fixture-l = hf.callPackage ./l.nix { }; }; }; }; }"),
        ("l.nix", &cabal2nix("waybill-fixture-l", "\"1.${minor}.0\"", "")),
    ]);
    assert_eq!(
        pins.get("waybill-fixture-l"),
        Some(&PinVerdict::Unread { reason: UnreadReason::NonLiteralVersion, files: vec!["l.nix".into()] })
    );
}

#[test]
fn s1675_two_pins_for_one_name_are_unread() {
    let (_d, pins) = tree(&[
        ("flake.nix", "{ o = final: prev: { a = prev.haskellPackages.override { overrides = hf: hp: { waybill-fixture-m = hf.callPackage ./m1.nix { }; }; }; b = prev.haskellPackages.override { overrides = hf: hp: { waybill-fixture-m = hf.callPackage ./m2.nix { }; }; }; }; }"),
        ("m1.nix", &cabal2nix("waybill-fixture-m", "\"1.0\"", "")),
        ("m2.nix", &cabal2nix("waybill-fixture-m", "\"2.0\"", "")),
    ]);
    assert_eq!(
        pins.get("waybill-fixture-m"),
        Some(&PinVerdict::Unread { reason: UnreadReason::SeveralPins, files: vec!["m1.nix".into(), "m2.nix".into()] })
    );
}

#[test]
fn s1675_fetch_from_github_is_a_git_source() {
    let (_d, pins) = tree(&[
        ("flake.nix", "{ o = final: prev: { hp = prev.haskellPackages.override { overrides = hf: hp: { waybill-fixture-n = hf.callPackage ./n.nix { }; }; }; }; }"),
        ("n.nix", &cabal2nix("waybill-fixture-n", "\"1.0\"", &format!("src = fetchFromGitHub {{ owner = \"waybill-fixture\"; repo = \"n\"; rev = \"{REV}\"; sha256 = \"{SHA_B32}\"; }};"))),
    ]);
    assert_eq!(
        applied(&pins, "waybill-fixture-n").src,
        PinSrc::Git { url: "https://github.com/waybill-fixture/n".into(), rev: REV.into() }
    );
}

#[test]
fn s1675_a_path_outside_the_root_is_refused() {
    let (_d, pins) = tree(&[(
        "flake.nix",
        "{ o = final: prev: { hp = prev.haskellPackages.override { overrides = hf: hp: { waybill-fixture-o = hf.callPackage ../../outside.nix { }; }; }; }; }",
    )]);
    assert!(pins.is_empty(), "{pins:?}");
}

#[test]
fn s1675_a_named_call_package_outside_an_overlay_is_not_a_pin() {
    // Bound to a name, so only the overlay-context rule can refuse it (the
    // moat-shape case above never forms a binding at all).
    let (_d, pins) = tree(&[
        ("default.nix", "{ pkgs }:\nlet\n  waybill-fixture-app = pkgs.haskellPackages.callPackage ./waybill-fixture-app.nix { };\nin waybill-fixture-app\n"),
        ("waybill-fixture-app.nix", &cabal2nix("waybill-fixture-app", "\"0.1\"", "")),
    ]);
    assert!(pins.is_empty(), "{pins:?}");
}

#[test]
fn s1675_the_first_binding_after_let_in_an_overlay_is_a_pin() {
    let (_d, pins) = tree(&[
        ("overlay.nix", "final: prev: {\n  hp = prev.haskellPackages.override { overrides = hf: hp:\n    let\n      waybill-fixture-p = hf.callPackage ./p.nix { };\n    in { inherit waybill-fixture-p; };\n  };\n}\n"),
        ("p.nix", &cabal2nix("waybill-fixture-p", "\"1.0\"", "")),
    ]);
    assert!(matches!(pins.get("waybill-fixture-p"), Some(PinVerdict::Apply(_))), "{pins:?}");
}

#[test]
fn s1675_non_ascii_text_in_an_overlay_does_not_panic() {
    // Multi-byte characters at the lambda's depth, inside strings and
    // comments, before and after the pin.
    let (_d, pins) = tree(&[(
        "overlay.nix",
        "final: prev: let note = \"⚠ pinned — see ✓\"; in {\n  # ⚠ légère\n  hp = prev.haskellPackages.override { overrides = hf: hp: { waybill-fixture-q = hp.callHackage \"waybill-fixture-q\" \"1.0\" { }; desc = \"ünïcödé ⚠\"; }; };\n}\n",
    )]);
    assert!(matches!(pins.get("waybill-fixture-q"), Some(PinVerdict::Apply(_))), "{pins:?}");
}

#[test]
fn s1675_a_filtered_single_directory_is_read_and_a_string_directory_is_not() {
    // `lib.sourceFilesBySuffices ./d [ ".nix" ]` selects the same files as
    // `./d`; a quoted `"../d"` is a string, not a path literal.
    let (_d, pins) = tree(&[
        (
            "nix/overlays/haskell.nix",
            "final: prev: let\n  vendored = final.haskell.lib.packagesFromDirectory {\n    directory = lib.sourceFilesBySuffices ../deps [ \".nix\" ];\n  };\n  other = prev.lib.packagesFromDirectory { directory = \"../strs\"; };\nin { hp = prev.haskellPackages.override { overrides = vendored; }; }\n",
        ),
        ("nix/deps/waybill-fixture-r.nix", &cabal2nix("waybill-fixture-r", "\"2.0\"", "")),
        ("nix/strs/waybill-fixture-s.nix", &cabal2nix("waybill-fixture-s", "\"3.0\"", "")),
    ]);
    assert!(matches!(pins.get("waybill-fixture-r"), Some(PinVerdict::Apply(_))), "{pins:?}");
    assert!(!pins.contains_key("waybill-fixture-s"), "{pins:?}");
}

/// #1779 — a shared overlay and the project's own pin at one version are one
/// answer. The cabal2nix file speaks for both; the inline pin's file is listed.
#[test]
fn i1779_pins_that_agree_on_a_version_apply() {
    let (_d, pins) = tree(&[
        ("flake.nix", "{ o = final: prev: { hp = prev.haskellPackages.override { overrides = prev.lib.composeExtensions (hf: hp: { waybill-fixture-p = hf.callHackage \"waybill-fixture-p\" \"0.3.2\" { }; }) (hf: hp: { waybill-fixture-p = hf.callPackage ./p.nix { }; }); }; }; }"),
        ("p.nix", &cabal2nix("waybill-fixture-p", "\"0.3.2\"", &format!("sha256 = \"{SHA_B32}\";"))),
    ]);
    let p = applied(&pins, "waybill-fixture-p");
    assert_eq!(p.version, PinVersion::Literal("0.3.2".into()));
    assert_eq!((p.form, p.file.as_str()), (PinForm::Cabal2nixFile, "p.nix"));
    assert_eq!(p.agreeing, vec!["flake.nix".to_string()]);
    assert_eq!(p.source_hash.as_deref(), Some(SHA_HEX), "only the file names a hash, so nothing contradicts it");
    assert!(p.relations.is_some() && p.license.is_some(), "the file's relations and license are kept");
}

/// #1779 — agreeing versions with contradicting hashes keep the version and
/// drop the hash: one of them does not describe the tarball.
#[test]
fn i1779_agreeing_pins_with_different_hashes_carry_no_hash() {
    let zero = "0".repeat(52);
    let (_d, pins) = tree(&[
        ("flake.nix", &format!("{{ o = final: prev: {{ hp = prev.haskellPackages.override {{ overrides = prev.lib.composeExtensions (hf: hp: {{ waybill-fixture-q = hf.callHackageDirect {{ pkg = \"waybill-fixture-q\"; ver = \"0.3.2\"; sha256 = \"{zero}\"; }} {{ }}; }}) (hf: hp: {{ waybill-fixture-q = hf.callPackage ./q.nix {{ }}; }}); }}; }}; }}")),
        ("q.nix", &cabal2nix("waybill-fixture-q", "\"0.3.2\"", &format!("sha256 = \"{SHA_B32}\";"))),
    ]);
    let p = applied(&pins, "waybill-fixture-q");
    assert_eq!(p.version, PinVersion::Literal("0.3.2".into()));
    assert_eq!(p.source_hash, None);
}

/// #1779 — one version from two sources is two identities: still ambiguous.
#[test]
fn i1779_one_version_from_two_sources_is_still_several_pins() {
    let (_d, pins) = tree(&[
        ("flake.nix", "{ o = final: prev: { a = prev.haskellPackages.override { overrides = hf: hp: { waybill-fixture-r = hf.callPackage ./r1.nix { }; }; }; b = prev.haskellPackages.override { overrides = hf: hp: { waybill-fixture-r = hf.callPackage ./r2.nix { }; }; }; }; }"),
        ("r1.nix", &cabal2nix("waybill-fixture-r", "\"1.0\"", "")),
        ("r2.nix", &cabal2nix("waybill-fixture-r", "\"1.0\"", &format!("src = fetchgit {{ url = \"https://example.invalid/r\"; rev = \"{REV}\"; sha256 = \"{SHA_B32}\"; }};"))),
    ]);
    assert_eq!(
        pins.get("waybill-fixture-r"),
        Some(&PinVerdict::Unread { reason: UnreadReason::SeveralPins, files: vec!["r1.nix".into(), "r2.nix".into()] })
    );
}

/// #1780 — a vendored `<name>_<A>_<B>_<C>.nix` selected by a rebind in the
/// overlay: the name gets the vendored file's pin.
#[test]
fn i1780_a_rebind_to_a_versioned_alias_takes_its_pin() {
    let (_d, pins) = tree(&[
        ("flake.nix", "{ o = final: prev: { hp = prev.haskellPackages.override { overrides = prev.lib.composeManyExtensions [ (prev.haskell.lib.packagesFromDirectory { directory = ./deps; }) (hfinal: hprev: { waybill-fixture-s = hfinal.waybill-fixture-s_0_3_2; }) ]; }; }; }"),
        ("deps/waybill-fixture-s_0_3_2.nix", &cabal2nix("waybill-fixture-s", "\"0.3.2\"", &format!("sha256 = \"{SHA_B32}\";"))),
    ]);
    let p = applied(&pins, "waybill-fixture-s");
    assert_eq!(p.version, PinVersion::Literal("0.3.2".into()));
    assert_eq!((p.form, p.file.as_str()), (PinForm::PackagesFromDirectory, "deps/waybill-fixture-s_0_3_2.nix"));
    assert_eq!(p.rebound_from.as_deref(), Some("waybill-fixture-s_0_3_2"));
    assert_eq!(p.source_hash.as_deref(), Some(SHA_HEX));
    assert_eq!(applied(&pins, "waybill-fixture-s_0_3_2").rebound_from, None, "the alias keeps its own pin");
}

/// #1780 — only a versioned alias of the same package is a pin; another name
/// is an aliasing decision, and a rebind outside an overlay binds nothing.
#[test]
fn i1780_other_rebinds_are_not_followed() {
    let (_d, pins) = tree(&[
        ("flake.nix", "{ o = final: prev: { hp = prev.haskellPackages.override { overrides = prev.lib.composeManyExtensions [ (prev.haskell.lib.packagesFromDirectory { directory = ./deps; }) (hfinal: hprev: { waybill-fixture-t = hfinal.waybill-fixture-u_0_3_2; waybill-fixture-v = hfinal.waybill-fixture-v_next; }) ]; }; }; x = { waybill-fixture-w = y.waybill-fixture-w_0_3_2; }; }"),
        ("deps/waybill-fixture-u_0_3_2.nix", &cabal2nix("waybill-fixture-u", "\"0.3.2\"", "")),
        ("deps/waybill-fixture-v_next.nix", &cabal2nix("waybill-fixture-v", "\"0.4\"", "")),
        ("deps/waybill-fixture-w_0_3_2.nix", &cabal2nix("waybill-fixture-w", "\"0.3.2\"", "")),
    ]);
    for name in ["waybill-fixture-t", "waybill-fixture-v", "waybill-fixture-w"] {
        assert!(!pins.contains_key(name), "{name}: {:?}", pins.get(name));
    }
}

/// #1780 — a rebind and a direct pin that disagree are two answers.
#[test]
fn i1780_a_rebind_and_a_direct_pin_that_disagree_are_several_pins() {
    let (_d, pins) = tree(&[
        ("flake.nix", "{ o = final: prev: { hp = prev.haskellPackages.override { overrides = prev.lib.composeManyExtensions [ (prev.haskell.lib.packagesFromDirectory { directory = ./deps; }) (hfinal: hprev: { waybill-fixture-x = hfinal.waybill-fixture-x_0_3_2; }) (hfinal: hprev: { waybill-fixture-x = hfinal.callHackage \"waybill-fixture-x\" \"0.4.0\" { }; }) ]; }; }; }"),
        ("deps/waybill-fixture-x_0_3_2.nix", &cabal2nix("waybill-fixture-x", "\"0.3.2\"", "")),
    ]);
    assert_eq!(
        pins.get("waybill-fixture-x"),
        Some(&PinVerdict::Unread {
            reason: UnreadReason::SeveralPins,
            files: vec!["deps/waybill-fixture-x_0_3_2.nix".into(), "flake.nix".into()]
        })
    );
}
