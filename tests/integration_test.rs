use sigmaos_gnutls::*;

#[test]
fn crate_links_and_runs() {
    assert!(matches!(pick_backend(), Some(_)));
    let args: Vec<std::ffi::OsString> = ["example.com"].iter().map(Into::into).collect();
    let out = client_argv(&args);
    assert!(out.iter().any(|a| a == "-connect"));
}
