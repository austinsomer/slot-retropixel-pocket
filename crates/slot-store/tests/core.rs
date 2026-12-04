use slot_store::{
    core_for_platform, native_port, pair_for, read_selected_cores, write_selected_core, Core,
    Platform,
};
use tempfile::tempdir;

fn core_for(root: &std::path::Path, stem: &str) -> Core {
    core_for_platform(root, stem, Platform::Gba, Core::Mgba)
}

fn root_with(ini: Option<&str>) -> tempfile::TempDir {
    let d = tempdir().unwrap();
    std::fs::create_dir(d.path().join("Config")).unwrap();
    if let Some(text) = ini {
        std::fs::write(d.path().join("Config/selected_core.txt"), text).unwrap();
    }
    d
}

#[test]
fn absent_file_means_everything_defaults() {
    let d = root_with(None);
    assert!(read_selected_cores(d.path()).is_empty());
    assert_eq!(core_for(d.path(), "Emerald"), Core::Mgba);
}

#[test]
fn a_listed_stem_gets_its_core() {
    let d = root_with(Some("Pokemon - Emerald Version (USA, Europe) = gpsp\n"));
    assert_eq!(
        core_for(d.path(), "Pokemon - Emerald Version (USA, Europe)"),
        Core::Gpsp
    );
}

#[test]
fn an_unlisted_stem_defaults_to_mgba() {
    let d = root_with(Some("Emerald = gpsp\n"));
    assert_eq!(core_for(d.path(), "Metroid Fusion"), Core::Mgba);
}

#[test]
fn malformed_lines_are_ignored_rather_than_fatal() {
    let d = root_with(Some(concat!(
        "\n",
        "# a comment\n",
        "; another comment\n",
        "[cores]\n",
        "no equals sign here\n",
        "Emerald = notacore\n",
        "  Spaced Out   =   gpsp  \n",
        "= gpsp\n",
        "Trailing =\n",
    )));
    let map = read_selected_cores(d.path());
    assert_eq!(
        map.get("Spaced Out"),
        Some(&Core::Gpsp),
        "whitespace not trimmed"
    );
    assert_eq!(
        map.get("Emerald"),
        None,
        "an unknown core name must not be stored"
    );
    assert_eq!(core_for(d.path(), "Emerald"), Core::Mgba);
    assert_eq!(map.len(), 1, "only the one good line should survive");
}

#[test]
fn a_later_duplicate_wins() {
    let d = root_with(Some("Emerald = mgba\nEmerald = gpsp\n"));
    assert_eq!(core_for(d.path(), "Emerald"), Core::Gpsp);
}

#[test]
fn the_last_line_for_a_cart_wins_even_when_it_is_the_typo() {
    let d = root_with(Some("Emerald = gpsp\nEmerald = notacore\n"));
    assert_eq!(
        core_for(d.path(), "Emerald"),
        Core::Mgba,
        "a line the later one superseded is still in force"
    );
    assert_eq!(
        read_selected_cores(d.path()).get("Emerald"),
        None,
        "the map and core_for read the same two lines differently"
    );

    let d = root_with(Some("Emerald = notacore\nEmerald = gpsp\n"));
    assert_eq!(core_for(d.path(), "Emerald"), Core::Gpsp);
    assert_eq!(
        read_selected_cores(d.path()).get("Emerald"),
        Some(&Core::Gpsp)
    );
}

#[test]
fn core_names_round_trip() {
    for c in Core::ALL {
        assert_eq!(Core::parse(c.as_str()), Some(c));
    }
    assert_eq!(
        Core::parse("MGBA"),
        Some(Core::Mgba),
        "case is not the user's problem"
    );
    assert_eq!(Core::parse("nonsense"), None);
    assert_eq!(Core::default(), Core::Mgba);
}

#[test]
fn writing_a_core_creates_the_file_when_absent() {
    let d = root_with(None);
    slot_store::write_selected_core(d.path(), Platform::Gba, "Emerald", Core::Gpsp).unwrap();
    assert_eq!(core_for(d.path(), "Emerald"), Core::Gpsp);
}

#[test]
fn writing_a_core_replaces_that_carts_line_and_leaves_the_rest_alone() {
    let d = root_with(Some(concat!(
        "# my notes\n",
        "\n",
        "Emerald = mgba\n",
        "Metroid Fusion = gpsp\n",
    )));
    slot_store::write_selected_core(d.path(), Platform::Gba, "Emerald", Core::Gpsp).unwrap();

    let text = std::fs::read_to_string(d.path().join("Config/selected_core.txt")).unwrap();
    assert!(
        text.contains("# my notes"),
        "a hand-written comment was destroyed"
    );
    assert!(
        text.contains("Metroid Fusion = gpsp"),
        "another cart's entry was lost"
    );
    assert_eq!(core_for(d.path(), "Emerald"), Core::Gpsp);
    assert_eq!(core_for(d.path(), "Metroid Fusion"), Core::Gpsp);
    assert_eq!(
        text.matches("Emerald").count(),
        1,
        "the old line was left behind"
    );
}

#[test]
fn writing_a_core_appends_a_cart_the_file_has_never_seen() {
    let d = root_with(Some("Emerald = gpsp\n"));
    slot_store::write_selected_core(d.path(), Platform::Gba, "Drill Dozer", Core::Gpsp).unwrap();
    assert_eq!(core_for(d.path(), "Emerald"), Core::Gpsp);
    assert_eq!(core_for(d.path(), "Drill Dozer"), Core::Gpsp);
}

#[test]
fn writing_the_default_still_records_it() {
    let d = root_with(Some("Emerald = gpsp\n"));
    slot_store::write_selected_core(d.path(), Platform::Gba, "Emerald", Core::Mgba).unwrap();
    assert_eq!(core_for(d.path(), "Emerald"), Core::Mgba);
    let text = std::fs::read_to_string(d.path().join("Config/selected_core.txt")).unwrap();
    assert!(text.contains("Emerald = mgba"));
}

#[test]
fn an_unlisted_gb_stem_takes_the_card_default() {
    let d = tempdir().unwrap();
    assert_eq!(
        core_for_platform(d.path(), "Tetris", Platform::Gb, Core::Gambatte),
        Core::Gambatte
    );
    assert_eq!(
        core_for_platform(d.path(), "Tetris Chromatic", Platform::Gbc, Core::Gambatte),
        Core::Gambatte
    );
    assert_eq!(
        core_for_platform(d.path(), "Tetris", Platform::Gb, Core::Mgba),
        Core::Mgba
    );
}

#[test]
fn an_unlisted_gba_stem_stays_mgba() {
    let d = tempdir().unwrap();
    assert_eq!(
        core_for_platform(d.path(), "Emerald", Platform::Gba, Core::Gambatte),
        Core::Mgba
    );
    assert_eq!(
        core_for_platform(d.path(), "Emerald", Platform::Gbav, Core::Gambatte),
        Core::Mgba
    );
}

#[test]
fn a_gb_stem_listed_gpsp_takes_the_card_default() {
    let d = tempdir().unwrap();
    write_selected_core(d.path(), Platform::Gb, "Tetris", Core::Gpsp).unwrap();
    assert_eq!(
        core_for_platform(d.path(), "Tetris", Platform::Gb, Core::Gambatte),
        Core::Gambatte
    );
}

#[test]
fn a_gb_stem_listed_mgba_keeps_mgba() {
    let d = tempdir().unwrap();
    write_selected_core(d.path(), Platform::Gb, "Tetris", Core::Mgba).unwrap();
    assert_eq!(
        core_for_platform(d.path(), "Tetris", Platform::Gb, Core::Gambatte),
        Core::Mgba
    );
}

#[test]
fn gambatte_round_trips() {
    let d = root_with(None);
    write_selected_core(d.path(), Platform::Gb, "Tetris", Core::Gambatte).unwrap();
    assert_eq!(
        read_selected_cores(d.path()).get("GB/Tetris"),
        Some(&Core::Gambatte)
    );
    assert_eq!(Core::parse("gambatte"), Some(Core::Gambatte));
    assert_eq!(Core::Gambatte.as_str(), "gambatte");
    assert_eq!(Core::Gambatte.text(), "Gambatte");
    assert!(Core::Gambatte.runs(Platform::Gb));
    assert!(Core::Gambatte.runs(Platform::Gbc));
    assert!(!Core::Gambatte.runs(Platform::Gba));
    assert!(!Core::Gambatte.runs(Platform::Gbav));
}

#[test]
fn pairs_by_platform() {
    assert_eq!(Core::pair(Platform::Gba), [Core::Mgba, Core::Gpsp]);
    assert_eq!(Core::pair(Platform::Gbav), [Core::Mgba, Core::Gpsp]);
    assert_eq!(Core::pair(Platform::Gb), [Core::Mgba, Core::Gambatte]);
    assert_eq!(Core::pair(Platform::Gbc), [Core::Mgba, Core::Gambatte]);
}

#[test]
fn a_cart_can_ask_for_a_non_default_core_by_hand() {
    let d = tempfile::tempdir().unwrap();
    write_selected_core(d.path(), Platform::Gba, "Emerald", Core::Gpsp).unwrap();
    assert_ne!(Core::Mgba, Core::Gpsp);
    assert_eq!(
        core_for_platform(d.path(), "Emerald", Platform::Gba, Core::Mgba),
        Core::Gpsp
    );
}

#[test]
fn a_line_naming_a_core_the_platform_cannot_run_is_dropped() {
    let d = root_with(Some("Tetris = gpsp\n"));
    assert_eq!(
        core_for_platform(d.path(), "Tetris", Platform::Gb, Core::Mgba),
        Core::Mgba
    );
    assert_eq!(
        core_for_platform(d.path(), "Tetris", Platform::Gbc, Core::Mgba),
        Core::Mgba
    );
}

#[test]
fn same_named_games_on_two_systems_keep_their_own_cores() {
    let d = root_with(None);
    write_selected_core(d.path(), Platform::Gba, "Harry Potter", Core::Gpsp).unwrap();
    write_selected_core(d.path(), Platform::Gbc, "Harry Potter", Core::Mgba).unwrap();
    assert_eq!(
        core_for_platform(d.path(), "Harry Potter", Platform::Gba, Core::Gambatte),
        Core::Gpsp
    );
    assert_eq!(
        core_for_platform(d.path(), "Harry Potter", Platform::Gbc, Core::Gambatte),
        Core::Mgba
    );
}

#[test]
fn a_line_without_a_system_still_counts_for_every_system() {
    let d = root_with(Some("Harry Potter = mgba\n"));
    assert_eq!(
        core_for_platform(d.path(), "Harry Potter", Platform::Gba, Core::Gambatte),
        Core::Mgba
    );
    assert_eq!(
        core_for_platform(d.path(), "Harry Potter", Platform::Gbc, Core::Gambatte),
        Core::Mgba
    );
}

#[test]
fn a_line_with_a_system_wins_over_one_without() {
    let d = root_with(Some("GBC/Harry Potter = gambatte\nHarry Potter = mgba\n"));
    assert_eq!(
        core_for_platform(d.path(), "Harry Potter", Platform::Gbc, Core::Mgba),
        Core::Gambatte
    );
}

#[test]
fn writing_a_core_moves_a_line_without_a_system_onto_one_with() {
    let d = root_with(Some("Emerald = mgba\n"));
    write_selected_core(d.path(), Platform::Gba, "Emerald", Core::Gpsp).unwrap();
    let text = std::fs::read_to_string(d.path().join("Config/selected_core.txt")).unwrap();
    assert_eq!(text, "GBA/Emerald = gpsp\n");
}

#[cfg(not(feature = "nds"))]
#[test]
fn the_core_list_has_four_entries() {
    assert_eq!(Core::ALL.len(), 4);
}

#[cfg(feature = "nds")]
#[test]
fn nds_games_always_run_dsperate() {
    let d = root_with(Some("x=mgba\n"));
    assert_eq!(
        core_for_platform(d.path(), "x", Platform::Nds, Core::Gambatte),
        Core::Dsperate
    );
    assert_eq!(
        core_for_platform(d.path(), "y", Platform::Nds, Core::Mgba),
        Core::Dsperate
    );
    assert!(Core::Dsperate.runs(Platform::Nds));
    assert!(!Core::Dsperate.runs(Platform::Gba));
    assert!(!Core::Mgba.runs(Platform::Nds));
    assert_eq!(Core::parse("dsperate"), Some(Core::Dsperate));
}

fn with_native_port(stem: &str) -> tempfile::TempDir {
    let d = tempdir().unwrap();
    std::fs::create_dir_all(d.path().join("Config")).unwrap();
    std::fs::write(
        d.path().join("Config/native_ports.txt"),
        format!("{stem} = /storage/gsrecomp/slot-run.sh\n"),
    )
    .unwrap();
    d
}

#[test]
fn a_cart_with_a_native_port_offers_it_in_place_of_mgba() {
    let d = with_native_port("Golden Sun");
    assert_eq!(pair_for(d.path(), Platform::Gba, "Golden Sun"), [Core::Native, Core::Gpsp]);
    assert_eq!(pair_for(d.path(), Platform::Gba, "Other"), [Core::Mgba, Core::Gpsp]);
    assert_eq!(
        native_port(d.path(), Platform::Gba, "Golden Sun").as_deref(),
        Some("/storage/gsrecomp/slot-run.sh")
    );
    assert_eq!(native_port(d.path(), Platform::Gb, "Golden Sun"), None);
}

#[test]
fn native_is_kept_only_while_the_port_is_listed() {
    let d = with_native_port("Golden Sun");
    write_selected_core(d.path(), Platform::Gba, "Golden Sun", Core::Native).unwrap();
    assert_eq!(core_for_platform(d.path(), "Golden Sun", Platform::Gba, Core::Mgba), Core::Native);
    std::fs::remove_file(d.path().join("Config/native_ports.txt")).unwrap();
    assert_ne!(core_for_platform(d.path(), "Golden Sun", Platform::Gba, Core::Mgba), Core::Native);
}

#[test]
fn a_native_ports_cart_starts_on_native() {
    let d = with_native_port("Golden Sun (Recomp)");
    assert_eq!(
        core_for_platform(d.path(), "Golden Sun (Recomp)", Platform::Gba, Core::Mgba),
        Core::Native
    );
    write_selected_core(d.path(), Platform::Gba, "Golden Sun (Recomp)", Core::Gpsp).unwrap();
    assert_eq!(
        core_for_platform(d.path(), "Golden Sun (Recomp)", Platform::Gba, Core::Mgba),
        Core::Gpsp
    );
}
