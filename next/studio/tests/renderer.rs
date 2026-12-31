#[path = "../renderer_names.rs"]
mod renderer_names;

#[test]
fn page_handlers_cannot_shadow_other_views() {
    let mut names = renderer_names::RendererNames::default();
    names
        .add(
            "validation.js",
            "function checksPage(){\n function helper(){}\n}",
        )
        .unwrap();
    names
        .add(
            "bench.js",
            "function savedChecksPage(){\n function helper(){}\n}",
        )
        .unwrap();
    let msg = names
        .add("lab.js", "\nasync function checksPage() {}")
        .unwrap_err();
    assert!(
        msg.contains("checksPage") && msg.contains("validation.js:1") && msg.contains("lab.js:2")
    );
    renderer_names::check_sources().unwrap();
}
