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
    let view = path.join("resources/views/livewire/pages/⚡counter.livewire");

    let module_source = std::fs::read_to_string(&module).expect("the module was written");
    assert!(module_source.contains("pub struct Counter"));
    assert!(module_source.contains("#[livewire(view = \"livewire.pages.⚡counter\")]"));
    assert!(
        std::fs::read_to_string(&view)
            .expect("the view was written")
            .contains("<h2>Counter</h2>")
    );

    // The same name again is refused rather than overwritten.
    app.command(&format!("make:livewire pages.counter --mfc --path {}", path.display()))
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("--force");

    app.command(&format!(
        "make:livewire pages.counter --mfc --force --path {}",
        path.display()
    ))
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

    app.command(&format!(
        "make:livewire ../../etc/passwd --path {}",
        directory.path().display()
    ))
    .await
    .assert_exit_code(1);

    assert!(!std::path::Path::new("/etc/passwd.rs").exists());
}

#[laravel::test]
async fn livewire_layout_writes_a_page_layout(app: Application) {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = directory.path();

    app.command(&format!("livewire:layout app --path {}", path.display()))
        .await
        .assert_successful()
        .assert_output_contains("created");

    let layout =
        std::fs::read_to_string(path.join("resources/views/layouts/app.html")).expect("the layout was written");
    assert!(layout.contains("{% block content %}"));
    assert!(layout.contains("{{ livewire_styles() }}"));
    assert!(layout.contains("{{ livewire_scripts() }}"));
}

#[laravel::test]
async fn published_stubs_are_what_the_generator_copies(app: Application) {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = directory.path();

    app.command(&format!("livewire:stubs --path {}", path.display()))
        .await
        .assert_successful();

    let stub = path.join("stubs/livewire/component.rs.stub");
    let contents = std::fs::read_to_string(&stub).expect("the stub");
    std::fs::write(
        &stub,
        contents.replace("/// A component", "/// Edited by the application"),
    )
    .expect("edited");

    app.command(&format!("make:livewire counter --mfc --path {}", path.display()))
        .await
        .assert_successful();

    let module = std::fs::read_to_string(path.join("src/livewire/counter.rs")).expect("the module");
    assert!(
        module.contains("Edited by the application"),
        "the application's stub was used"
    );
    assert!(module.contains("pub struct Counter"));
    assert!(
        module.contains("#[livewire(view = \"livewire.⚡counter\")]"),
        "the stub's placeholder view is filled in, without doubling the namespace"
    );
}

#[laravel::test]
async fn livewire_publish_writes_the_runtime(app: Application) {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = directory.path();

    app.command(&format!("livewire:publish --assets --path {}", path.display()))
        .await
        .assert_successful();

    let bundle = path.join("public/vendor/livewire/livewire.min.js");
    let manifest = path.join("public/vendor/livewire/manifest.json");

    assert!(std::fs::metadata(&bundle).expect("the bundle").len() > 10_000);
    assert!(
        std::fs::read_to_string(&manifest)
            .expect("the manifest")
            .contains("livewire.js")
    );
}

#[laravel::test]
async fn livewire_convert_moves_a_component_between_its_two_forms(app: Application) {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = directory.path();
    let module = path.join("src/livewire/counter.rs");
    let view = path.join("resources/views/livewire/⚡counter.livewire");

    app.command(&format!("make:livewire counter --sfc --path {}", path.display()))
        .await
        .assert_successful();
    assert!(!view.exists());

    app.command(&format!("livewire:convert counter --path {}", path.display()))
        .await
        .assert_successful()
        .assert_output_contains("wrote");
    assert!(
        std::fs::read_to_string(&module)
            .expect("the module")
            .contains("#[livewire(view = \"livewire.⚡counter\")]")
    );
    assert!(view.exists(), "the markup moved into a view");

    app.command(&format!(
        "livewire:convert counter --path {} --remove-view",
        path.display()
    ))
    .await
    .assert_successful()
    .assert_output_contains("removed");
    assert!(
        std::fs::read_to_string(&module)
            .expect("the module")
            .contains("#[livewire(inline = ")
    );
    assert!(!view.exists(), "the view is gone");
}

#[laravel::test]
async fn livewire_form_writes_a_form_object(app: Application) {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = directory.path();

    app.command(&format!("livewire:form SampleForm --path {}", path.display()))
        .await
        .assert_successful()
        .assert_output_contains("created");

    let module = path.join("src/livewire/forms/sample_form.rs");
    let source = std::fs::read_to_string(&module).expect("the form was written");
    assert!(source.contains("pub struct SampleForm"));
    assert!(source.contains("#[derive(Default, LivewireComponent)]"));
    assert!(source.contains("#[livewire(inline = \"<div></div>\")]"));

    // A second run refuses to replace it without --force.
    app.command(&format!("livewire:form SampleForm --path {}", path.display()))
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("--force");

    app.command(&format!("livewire:form SampleForm --force --path {}", path.display()))
        .await
        .assert_successful();
}

#[laravel::test]
async fn livewire_form_keeps_a_subdirectory_and_a_published_stub(app: Application) {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = directory.path();

    app.command(&format!("livewire:form Auth/SampleForm --path {}", path.display()))
        .await
        .assert_successful();

    let nested = path.join("src/livewire/forms/auth/sample_form.rs");
    assert!(
        std::fs::read_to_string(&nested)
            .expect("the nested form was written")
            .contains("pub struct SampleForm")
    );

    // A published stub is filled in instead of the built-in one.
    let stubs = path.join("stubs/livewire");
    std::fs::create_dir_all(&stubs).expect("the stubs directory");
    std::fs::write(
        stubs.join("form.rs.stub"),
        "//! published Dummy dummy\nuse livewire::LivewireComponent;\n#[derive(Default, LivewireComponent)]\n#[livewire(inline = \"<div></div>\")]\npub struct Dummy {}\n",
    )
    .expect("the stub");

    app.command(&format!("livewire:form PublishedForm --path {}", path.display()))
        .await
        .assert_successful();

    let published = std::fs::read_to_string(path.join("src/livewire/forms/published_form.rs"))
        .expect("the published form was written");
    assert!(published.contains("pub struct PublishedForm"), "{published}");
    assert!(
        published.contains("published PublishedForm published-form"),
        "{published}"
    );
}
