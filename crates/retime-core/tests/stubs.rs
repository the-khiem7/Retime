//! The steps after the plan are declared but not implemented before Phase 3; they say so.

use retime_core::apply::{apply, ApplyOptions};
use retime_core::job::JobControl;
use retime_core::journal::{recover, undo};
use retime_core::plan::{NameDate, Plan};
use retime_core::time::Zone;
use retime_core::verify::verify_file;
use retime_core::Error;
use std::path::Path;

fn is_not_implemented(e: &Error, what: &str) -> bool {
    matches!(e, Error::NotImplemented { what: w, phase } if *w == what && *phase == "Phase 3")
}

#[test]
fn apply_undo_recover_and_verify_return_not_implemented() {
    let plan = Plan {
        rows: vec![],
        scan_errors: vec![],
        zone_name: "UTC".into(),
    };
    let opts = ApplyOptions {
        zone: Zone::utc(),
        set_file_times: true,
        backup_original: false,
    };
    let ctl = JobControl::new();
    assert!(is_not_implemented(
        &apply(&plan, &opts, &ctl).expect_err("apply"),
        "apply"
    ));
    assert!(is_not_implemented(&undo("run", &ctl).expect_err("undo"), "undo"));
    assert!(is_not_implemented(
        &recover(&ctl).expect_err("recover"),
        "journal recovery"
    ));
    let nd = NameDate {
        unix: 0,
        wall: retime_core::time::wall(1970, 1, 1, 0, 0, 0).expect("wall"),
        offset_seconds: 0,
        precision: retime_core::patterns::Precision::Second,
        time_source: retime_core::plan::TimeSource::Name,
        dst: None,
    };
    assert!(is_not_implemented(
        &verify_file(Path::new("x"), &nd, &Zone::utc()).expect_err("verify"),
        "verify"
    ));
}

#[test]
fn the_error_text_names_the_phase() {
    let e = Error::NotImplemented {
        what: "apply",
        phase: "Phase 3",
    };
    assert_eq!(e.to_string(), "apply is not implemented yet (Phase 3)");
}

#[test]
fn the_journal_folder_is_under_the_local_app_data_folder() {
    let dir = retime_core::journal::journal_dir().expect("LOCALAPPDATA is set on Windows");
    assert!(dir.ends_with("Retime\\journal"), "{}", dir.display());
}
