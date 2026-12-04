//! The console commands the package registers.

use laravel::testing::prelude::*;

#[laravel::test]
async fn make_livewire_writes_a_module_and_its_view(app: Application) {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = directory.path();

    app.command(&format!("make:livewire pages.counter --mfc --path {}", path.display()))
        .await
        .assert_successful()
        .assert_output_contains("created");

    let module = path.join("src/livewire/pages/counter.rs");
    let view = path.join("resources/views/livewire/pages/counter.livewire");

    let module_source = std::fs::read_to_string(&module).expect("the module was written");
    assert!(module_source.contains("pub struct Counter"));
    assert!(module_source.contains("#[livewire(view = \"livewire.pages.counter\")]"));
    assert!(std::fs::read_to_string(&view).expect("the view was written").contains("<h2>Counter</h2>"));

    // The same name again is refused rather than overwritten.
    app.command(&format!("make:livewire pages.counter --mfc --path {}", path.display()))
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("--force");

    app.command(&format!("make:livewire pages.counter --mfc --force --path {}", path.display()))
        .await
        .assert_successful();
}

#[laravel::test]
async fn the_make_alias_and_the_optional_files_work(app: Application) {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = directory.path();

    app.command(&format!(
        "livewire:make post-editor --sfc --js --css --test --path {}",
        path.display()
    ))
    .await
    .assert_successful();

    let module = std::fs::read_to_string(path.join("src/livewire/post-editor.rs")).expect("the module");
    assert!(module.contains("pub struct PostEditor"));
    assert!(module.contains("#[livewire(inline ="), "an inline view");
    assert!(path.join("resources/views/livewire/post-editor.js").exists());
    assert!(path.join("resources/views/livewire/post-editor.css").exists());
    assert!(path.join("tests/post-editor.rs").exists());
}

#[laravel::test]
async fn livewire_config_prints_the_resolved_section(app: Application) {
    app.command("livewire:config")
        .await
        .assert_successful()
        .assert_output_contains("release_token")
        .assert_output_contains("component_locations");
}

#[laravel::test]
async fn a_name_that_would_escape_the_directory_is_refused(app: Application) {
    let directory = tempfile::tempdir().expect("a temporary directory");

    app.command(&format!("make:livewire ../../etc/passwd --path {}", directory.path().display()))
        .await
        .assert_exit_code(1);

    assert!(!std::path::Path::new("/etc/passwd.rs").exists());
}
