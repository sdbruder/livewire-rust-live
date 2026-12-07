//! The in-process harness: a component mounted, changed, and called without HTTP.

use std::sync::{Arc, Mutex};

use laravel::testing::prelude::*;
use livewire::ComponentRegistry;
use livewire::component::Params;
use livewire::error::LivewireError;
use livewire::hooks::HookEvent;
use livewire::testing::Testable;
use serde_json::{Map, Value, json};

fn registry() -> Arc<ComponentRegistry> {
    let mut registry = ComponentRegistry::new(Default::default());
    registry
        .register::<app::livewire::counter::Counter>("counter")
        .expect("the counter is registered once");

    Arc::new(registry)
}

#[laravel::test]
async fn the_harness_mounts_sets_and_calls_without_a_request(app: Application) {
    let _app = &app;
    let mut test = Testable::mount(
        registry(),
        "counter",
        Params::Named(Map::from_iter([("count".to_owned(), json!(3))])),
    )
    .expect("the component mounts");

    test.assert_set("count", json!(3));
    test.assert_see("Count:");

    test.call("increment", Params::default())
        .await
        .expect("the action runs");

    test.assert_set("count", json!(4));
    test.assert_set("step", json!(1));
    assert_eq!(test.returns(), json!([Value::Null]), "one slot per call");
    assert!(!test.skipped(), "a counter renders");
}

#[laravel::test]
async fn the_podcast_example_filters_its_catalog(app: Application) {
    let _app = &app;
    let mut registry = ComponentRegistry::new(Default::default());
    registry
        .register::<app::livewire::podcast::Podcast>("podcast")
        .expect("the podcast is registered once");
    let mut test = Testable::mount(Arc::new(registry), "podcast", Params::default()).expect("mounts");

    test.assert_see("How to Finish Things");
    test.assert_see("Nothing is Better Than Something");

    test.set("search", json!("finish")).await.expect("sets the search");

    test.assert_see("How to Finish Things");
    test.assert_dont_see("Nothing is Better Than Something");

    test.set("search", json!("zzz")).await.expect("sets the search");
    test.assert_see("No results found.");
}

#[laravel::test]
async fn the_harness_drives_a_form_object_by_path(app: Application) {
    let _app = &app;
    let mut registry = ComponentRegistry::new(Default::default());
    registry
        .register::<app::livewire::profile::Profile>("profile")
        .expect("the profile is registered once");
    let mut test = Testable::mount(Arc::new(registry), "profile", Params::default()).expect("mounts");

    test.set("preferences.name", json!("Ada")).await.expect("sets the name");
    test.set("preferences.newsletter", json!(true))
        .await
        .expect("sets the checkbox");

    test.assert_set("preferences.name", json!("Ada"));
    test.assert_see("Ada");
    test.assert_see("— subscribed");
}

#[laravel::test]
async fn the_harness_reports_a_guards_error_without_panicking(app: Application) {
    let _app = &app;
    let mut test = Testable::mount(registry(), "counter", Params::default()).expect("mounts");

    let error = test
        .assert_update_fails(Map::from_iter([("id".to_owned(), json!("changed"))]))
        .await;

    assert!(matches!(error, LivewireError::LockedProperty { .. }), "{error}");
}

#[laravel::test]
async fn the_harness_sees_a_rendered_block_despite_its_markers(app: Application) {
    let _app = &app;
    let mut test = Testable::mount(registry(), "counter", Params::default()).expect("mounts");

    test.set("count", json!(7)).await.expect("sets the count");

    // The view wraps conditional text in markers; the assertion reads past them.
    test.assert_see("Count: <strong data-count>7");
    test.assert_dont_see("Count: <strong data-count>8");
}

#[laravel::test]
async fn the_lifecycle_hooks_run_at_each_step(app: Application) {
    let _app = &app;
    let seen: Arc<Mutex<Vec<String>>> = Arc::default();

    let mut registry = ComponentRegistry::new(Default::default());
    registry
        .register::<app::livewire::counter::Counter>("counter")
        .expect("the counter is registered once");

    let recorder = Arc::clone(&seen);
    registry.hook(move |event| {
        let label = match event {
            HookEvent::BeforeMount { name } => format!("before-mount {name}"),
            HookEvent::Mount { name, id } => format!("mount {name} {id}"),
            HookEvent::BeforeUpdate { .. } => "before-update".to_owned(),
            HookEvent::Update { .. } => "update".to_owned(),
            HookEvent::BeforeCall { method, .. } => format!("before-call {method}"),
            HookEvent::Call { method, .. } => format!("call {method}"),
        };

        recorder.lock().expect("the recorder is not poisoned").push(label);
    });

    let mut test = Testable::mount(Arc::new(registry), "counter", Params::default()).expect("mounts");
    test.set("count", json!(2)).await.expect("sets the count");
    test.call("increment", Params::default()).await.expect("increments");

    let id = test.snapshot().id().expect("an id").to_owned();
    let seen = seen.lock().expect("the recorder is not poisoned").clone();

    assert_eq!(
        seen,
        [
            "before-mount counter".to_owned(),
            format!("mount counter {id}"),
            "before-update".to_owned(),
            "update".to_owned(),
            "before-update".to_owned(),
            "before-call increment".to_owned(),
            "call increment".to_owned(),
            "update".to_owned(),
        ],
        "one event pair per step, in order"
    );
}

#[laravel::test]
async fn an_error_reaches_the_browser_through_the_memo(app: Application) {
    let _app = &app;
    let mut registry = ComponentRegistry::new(Default::default());
    registry
        .register::<app::livewire::profile::Profile>("profile")
        .expect("the profile is registered once");
    let mut test = Testable::mount(Arc::new(registry), "profile", Params::default()).expect("mounts");

    assert_eq!(
        test.snapshot().memo_value("errors"),
        None,
        "a fresh component has no errors"
    );

    test.call("reject", Params::default()).await.expect("the action runs");

    assert_eq!(
        test.snapshot().memo_value("errors").cloned(),
        Some(json!({ "preferences.name": ["The name is taken."] })),
        "the $errors bag reads the memo, as a list the client indexes"
    );
}
