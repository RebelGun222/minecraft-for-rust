#[test]
fn packaged_diagnostics_function_reports_prepared_stock_fast_station_replay() {
    // The launcher --atomic-verify invokes this same function before touching
    // local profiles. Each replay creates a private temporary directory.
    let result = atomic_client::diagnostics::verify().expect("headless production replay");
    assert_eq!(
        result["ordinary_fast_stations_26_4"],
        "prepared-stock synthetic replay passed; not fresh-world path"
    );
    assert_eq!(result["ordinary_furnace_26_4"], "passed");
    assert_eq!(result["ordinary_iron_26_4"], "passed");
}
