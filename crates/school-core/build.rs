fn main() {
    // Rebuild the embedded sqlx migrator when a migration is added.
    println!("cargo::rerun-if-changed=migrations");
}
