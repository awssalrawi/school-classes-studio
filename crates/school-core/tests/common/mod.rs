pub fn scratch() -> tempfile::TempDir {
    let work = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/work");
    std::fs::create_dir_all(&work).unwrap();
    tempfile::tempdir_in(work).unwrap()
}
