//! Writes the ADOS-2 items (masculine wording) as JSON for the browser preview:
//! `cargo run -p dv-domain --example ados_json -- apps/desktop/src/web/adosItems.json`

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "apps/desktop/src/web/adosItems.json".into());
    let mut json = serde_json::to_string_pretty(&dv_domain::ados_items(None))?;
    json.push('\n');
    std::fs::write(path, json)?;
    Ok(())
}
