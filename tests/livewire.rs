//! The Livewire endpoints, exercised through the real middleware stack.

use laravel::testing::prelude::*;
use serde_json::{Value, json};

/// Reads the `counter` component's snapshot and the page's CSRF token out of its markup.
struct Page {
    update_uri: String,
    token: String,
    snapshot: String,
}

fn parse(html: &str) -> Page {
    Page {
        update_uri: attribute(html, "data-update-uri").expect("the page names the update endpoint"),
        token: attribute(html, "content")
            .filter(|_| html.contains("csrf-token"))
            .unwrap_or_default(),
        snapshot: unescape(&first_component(html).expect("the page rendered the component")),
    }
}

fn first_component(html: &str) -> Option<String> {
    let start = html.find("wire:snapshot=\"")? + "wire:snapshot=\"".len();
    let rest = &html[start..];
    let end = rest.find('"')?;

    Some(rest[..end].to_owned())
}

fn attribute(html: &str, name: &str) -> Option<String> {
    let needle = if name == "content" {
        "csrf-token\" content=\"".to_owned()
    } else {
        format!("{name}=\"")
    };
    let start = html.find(&needle)? + needle.len();
    let rest = &html[start..];
    let end = rest.find('"')?;

    Some(rest[..end].to_owned())
}

/// Every value of one attribute in the markup.
fn attributes(html: &str, name: &str) -> Vec<String> {
    let needle = format!("{name}=\"");
    let mut values = Vec::new();
    let mut rest = html;

    while let Some(start) = rest.find(&needle) {
        rest = &rest[start + needle.len()..];
        let Some(end) = rest.find('"') else { break };
        values.push(rest[..end].to_owned());
        rest = &rest[end..];
    }

    values
}

fn unescape(value: &str) -> String {
    value
        .replace("&quot;", "\"")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&#39;", "'")
}

/// The body of one update: the snapshot, its updates, and its calls.
fn update(page: &Page, snapshot: &str, updates: Value, calls: Value) -> Value {
    json!({
        "_token": page.token,
        "components": [{
            "snapshot": snapshot,
            "updates": updates,
            "calls": calls,
        }],
    })
}

/// Stores the response snapshot on `page` and returns its parsed JSON.
fn remember_snapshot(page: &mut Page, body: &Value) -> Value {
    let encoded = body["components"][0]["snapshot"]
        .as_str()
        .expect("a snapshot")
        .to_owned();
    let snapshot: Value = serde_json::from_str(&encoded).expect("valid JSON");
    page.snapshot = encoded;
    snapshot
}

/// Posts one batch whose only call is `save`, which is the validation action.
macro_rules! save {
    ($app:expr, $page:expr, $snapshot:expr, $updates:expr) => {
        $app.post(&$page.update_uri)
            .header("x-livewire", "1")
            .json(update(
                &$page,
                $snapshot,
                $updates,
                json!([{"method": "save", "params": [], "metadata": {}}]),
            ))
            .await
    };
}

#[laravel::test]
async fn the_counter_page_renders_its_snapshot_and_runtime(app: Application) {
    let response = app.get("/livewire/counter").await;
    let html = response.text();

    response.assert_ok();

    assert!(html.contains("wire:id=\""), "a component id");
    assert!(html.contains("wire:name=\"counter\""), "the component name");
    assert!(html.contains("wire:snapshot=\""), "a signed snapshot");
    assert!(html.contains("data-count"), "the component's markup");
    assert!(html.contains(">5<"), "the count the page passed");
    // The layout asks for the runtime itself, so the response must not add it again.
    assert_eq!(html.matches("livewire.min.js").count(), 1, "the runtime loads once");
    assert!(html.contains("name=\"csrf-token\""), "the page carries the token");

    let page = parse(&html);
    assert!(
        page.update_uri.starts_with("/livewire-"),
        "the endpoint is application-specific"
    );
    assert!(!page.token.is_empty(), "the token is readable");
    assert!(
        page.snapshot.contains("\"name\":\"counter\""),
        "the snapshot names the component"
    );
}

#[laravel::test]
async fn the_podcast_embed_renders_the_example(app: Application) {
    let response = app.get("/examples/podcast").await;
    let html = response.text();

    response.assert_ok();

    assert!(html.contains("How to Finish Things"), "the catalog renders");
    assert!(html.contains("data-podcast-search"), "the search field renders");
}

#[laravel::test]
async fn an_action_updates_the_state_and_returns_new_markup(app: Application) {
    let page = parse(&app.get("/livewire/counter").await.text());

    let response = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({}),
            json!([{"method": "increment", "params": [], "metadata": {}}]),
        ))
        .await;

    response.assert_ok();

    let body = response.json();
    let component = &body["components"][0];

    assert_eq!(
        component["effects"]["html"].as_str().map(|html| html.contains(">6<")),
        Some(true)
    );
    let snapshot: Value =
        serde_json::from_str(component["snapshot"].as_str().expect("a snapshot")).expect("valid JSON");
    assert_eq!(snapshot["data"]["count"], json!(6));
}

#[laravel::test]
async fn a_typed_parameter_reaches_its_action(app: Application) {
    let page = parse(&app.get("/livewire/counter").await.text());

    let response = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({}),
            json!([{"method": "add", "params": [10], "metadata": {}}]),
        ))
        .await;

    response.assert_ok();

    let snapshot: Value = serde_json::from_str(
        response.json()["components"][0]["snapshot"]
            .as_str()
            .expect("a snapshot"),
    )
    .expect("valid JSON");
    assert_eq!(snapshot["data"]["count"], json!(15));
}

#[laravel::test]
async fn a_model_update_reaches_the_field_the_browser_sent(app: Application) {
    let page = parse(&app.get("/livewire/counter").await.text());

    let response = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({"step": 4}),
            json!([{"method": "$refresh", "params": [], "metadata": {}}]),
        ))
        .await;

    response.assert_ok();

    let snapshot: Value = serde_json::from_str(
        response.json()["components"][0]["snapshot"]
            .as_str()
            .expect("a snapshot"),
    )
    .expect("valid JSON");
    assert_eq!(snapshot["data"]["step"], json!(4));
}

#[laravel::test]
async fn a_tampered_snapshot_is_rejected(app: Application) {
    let page = parse(&app.get("/livewire/counter").await.text());
    let mut snapshot: Value = serde_json::from_str(&page.snapshot).expect("valid JSON");
    snapshot["data"]["count"] = json!(999);

    let response = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &snapshot.to_string(),
            json!({}),
            json!([{"method": "increment", "params": [], "metadata": {}}]),
        ))
        .await;

    // In debug mode the framework renders its detailed page, as upstream does; in production the
    // answer is a bare 419.
    response.assert_status(500);
}

#[laravel::test]
async fn a_rolled_back_release_token_is_rejected(app: Application) {
    let page = parse(&app.get("/livewire/counter").await.text());
    let mut snapshot: Value = serde_json::from_str(&page.snapshot).expect("valid JSON");
    snapshot["memo"]["release"] = json!("b-b-b");

    let response = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &snapshot.to_string(),
            json!({}),
            json!([{"method": "increment", "params": [], "metadata": {}}]),
        ))
        .await;

    response.assert_status(500);
}

#[laravel::test]
async fn a_locked_property_cannot_be_updated(app: Application) {
    let page = parse(&app.get("/livewire/counter").await.text());

    let response = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({"id": "hacked"}),
            json!([{"method": "$refresh", "params": [], "metadata": {}}]),
        ))
        .await;

    response.assert_status(419);
}

#[laravel::test]
async fn an_unknown_action_is_rejected(app: Application) {
    let page = parse(&app.get("/livewire/counter").await.text());

    let response = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({}),
            json!([{"method": "deleteEverything", "params": [], "metadata": {}}]),
        ))
        .await;

    // Debug mode renders the framework's page, as upstream's `MethodNotFoundException` does. The
    // production answer is the bare `419`, which the next test proves.
    response.assert_status(500).assert_see("deleteEverything");
}

#[laravel::test]
async fn production_answers_a_bare_419_without_leaking_details() {
    let app = app::testing::configure().with_envs([("APP_DEBUG", "false")]).create();

    let page = parse(&app.get("/livewire/counter").await.text());

    for (snapshot, calls) in [
        (
            page.snapshot.clone(),
            json!([{"method": "deleteEverything", "params": [], "metadata": {}}]),
        ),
        (
            {
                let mut tampered: Value = serde_json::from_str(&page.snapshot).expect("valid JSON");
                tampered["data"]["count"] = json!(999);
                tampered.to_string()
            },
            json!([{"method": "increment", "params": [], "metadata": {}}]),
        ),
    ] {
        let response = app
            .post(&page.update_uri)
            .header("x-livewire", "1")
            .json(update(&page, &snapshot, json!({}), calls))
            .await;

        response.assert_status(419);
        assert!(response.text().is_empty(), "a rejection leaks nothing");
    }
}

#[laravel::test]
async fn a_redirect_action_sends_no_markup(app: Application) {
    let page = parse(&app.get("/livewire/counter").await.text());

    let response = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({}),
            json!([{"method": "leave", "params": [], "metadata": {}}]),
        ))
        .await;

    response.assert_ok();

    let component = &response.json()["components"][0];
    assert_eq!(component["effects"]["redirect"], json!("/"));
    assert!(
        component["effects"].get("html").is_none(),
        "a redirect renders no markup"
    );
    assert!(
        component.get("snapshot").is_some(),
        "the browser keeps the signed state"
    );
}

#[laravel::test]
async fn a_dispatch_effect_reaches_the_browser(app: Application) {
    let page = parse(&app.get("/livewire/counter").await.text());

    let response = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({}),
            json!([{"method": "announce", "params": [], "metadata": {}}]),
        ))
        .await;

    let effects = &response.json()["components"][0]["effects"];
    assert_eq!(effects["dispatches"][0]["name"], json!("counter-announced"));
    assert_eq!(effects["dispatches"][0]["params"]["count"], json!(5));
}

#[laravel::test]
async fn a_renderless_action_returns_no_markup(app: Application) {
    let page = parse(&app.get("/livewire/counter").await.text());

    let response = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({}),
            json!([{"method": "quietly", "params": [], "metadata": {}}]),
        ))
        .await;

    let component = &response.json()["components"][0];
    assert_eq!(component["effects"]["skipRender"], json!(true));
    assert!(component["effects"].get("html").is_none(), "no markup");
    // The state changes even without a render, so the client still stores a snapshot.
    let snapshot: Value =
        serde_json::from_str(component["snapshot"].as_str().expect("a snapshot")).expect("valid JSON");
    assert_eq!(snapshot["memo"]["name"], json!("counter"));
}

#[laravel::test]
async fn a_session_property_persists_outside_the_snapshot(app: Application) {
    let page_response = app.get("/livewire/counter").await;
    let page = parse(&page_response.text());
    assert!(
        page_response.text().contains("data-selection>0<"),
        "the session starts empty"
    );

    let update_response = app
        .post(&page.update_uri)
        .with_cookies_from(&page_response)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({}),
            json!([{"method": "select", "params": [7], "metadata": {}}]),
        ))
        .await;
    update_response.assert_ok();

    let snapshot: Value = serde_json::from_str(
        update_response.json()["components"][0]["snapshot"]
            .as_str()
            .expect("a snapshot"),
    )
    .expect("valid JSON");
    assert!(
        snapshot["data"].get("selection").is_none(),
        "a session field stays out of the snapshot"
    );

    let reloaded = app.get("/livewire/counter").with_cookies_from(&update_response).await;
    reloaded.assert_ok();
    assert!(
        reloaded.text().contains("data-selection>7<"),
        "the session carries the value to the next page"
    );
}

#[laravel::test]
async fn a_download_action_returns_a_file_instead_of_markup(app: Application) {
    let page = parse(&app.get("/livewire/counter").await.text());

    let response = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({}),
            json!([{"method": "export", "params": [], "metadata": {}}]),
        ))
        .await;
    response.assert_ok();

    let effects = &response.json()["components"][0]["effects"];
    assert_eq!(effects["download"]["name"], json!("counter.csv"));
    assert_eq!(effects["download"]["contentType"], json!("text/csv"));
    assert_eq!(effects["download"]["content"], json!("Y291bnQsNQo="));
    assert_eq!(effects["skipRender"], json!(true));
}

#[laravel::test]
async fn a_query_string_field_starts_from_the_page_url(app: Application) {
    let response = app
        .get("/livewire/counter?q=widgets&page=3")
        .header("referer", "http://localhost/livewire/counter?q=old&page=1")
        .await;
    response.assert_ok();

    let html = response.text();
    assert!(
        html.contains("data-search>widgets<"),
        "the page's own query string reached the field"
    );
    assert!(html.contains("data-page>page 3<"), "and reached the second field");
}

#[laravel::test]
async fn a_text_query_field_keeps_a_json_looking_value(app: Application) {
    for (query, expected) in [("2024", "2024"), ("true", "true"), ("%5B123%5D", "[123]")] {
        let response = app.get(format!("/livewire/counter?q={query}&page=2")).await;
        response.assert_ok();

        let html = response.text();
        assert!(
            html.contains(&format!("data-search>{expected}<")),
            "the text field kept {expected}"
        );
    }
}

#[laravel::test]
async fn a_repeated_query_key_keeps_the_last_value(app: Application) {
    let response = app.get("/livewire/counter?q=old&q=new&page=5&page=2").await;
    response.assert_ok();

    let html = response.text();
    assert!(html.contains("data-search>new<"), "the last text value wins");
    assert!(html.contains("data-page>page 2<"), "the last page value wins");
}

#[laravel::test]
async fn the_url_effect_describes_each_query_string_field(app: Application) {
    let html = app.get("/livewire/counter").await.text();
    let effects: Value = serde_json::from_str(&unescape(
        &attribute(&html, "wire:effects").expect("the element carries its effects"),
    ))
    .expect("valid JSON");

    // The browser owns the URL: it reads the property from the component and writes the query
    // string itself, so the server sends the descriptor rather than a value.
    assert_eq!(
        effects["url"]["search"],
        json!({"as": "q", "use": "replace", "alwaysShow": false, "except": null}),
        "an aliased key replaced in place"
    );
    assert_eq!(
        effects["url"]["page"],
        json!({"as": "page", "use": "push", "alwaysShow": true, "except": "keep"}),
        "a pushed key that always shows and leaves another key out"
    );
}

#[laravel::test]
async fn an_update_does_not_resend_the_url_descriptor(app: Application) {
    let page = parse(&app.get("/livewire/counter?q=widgets").await.text());

    let response = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({"search": "bolts"}),
            json!([{"method": "$refresh", "params": [], "metadata": {}}]),
        ))
        .await;
    response.assert_ok();

    // The browser registered the tracker when the component mounted, as upstream sends it once.
    assert!(
        response.json()["components"][0]["effects"].get("url").is_none(),
        "the descriptor is a mount-time effect"
    );
}

#[laravel::test]
async fn a_computed_property_renders_and_follows_the_state(app: Application) {
    let page = parse(&app.get("/livewire/counter").await.text());
    let html = app.get("/livewire/counter").await.text();
    assert!(html.contains("data-doubled>doubled: 10<"), "the computed value renders");

    let response = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({}),
            json!([{"method": "increment", "params": [], "metadata": {}}]),
        ))
        .await;
    response.assert_ok();

    let markup = response.json()["components"][0]["effects"]["html"]
        .as_str()
        .expect("markup")
        .to_owned();
    assert!(
        markup.contains("data-doubled>doubled: 12<"),
        "the computed value follows the count"
    );
}

#[laravel::test]
async fn a_dispatched_event_runs_the_listener_that_handles_it(app: Application) {
    let page = parse(&app.get("/livewire/counter").await.text());

    let response = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({}),
            json!([{"method": "__dispatch", "params": ["counter-reset", []], "metadata": {}}]),
        ))
        .await;
    response.assert_ok();

    let snapshot: Value = serde_json::from_str(
        response.json()["components"][0]["snapshot"]
            .as_str()
            .expect("a snapshot"),
    )
    .expect("valid JSON");
    assert_eq!(snapshot["data"]["count"], json!(0), "the listener ran");
}

#[laravel::test]
async fn an_event_the_component_does_not_listen_for_is_rejected(app: Application) {
    let page = parse(&app.get("/livewire/counter").await.text());

    let response = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({}),
            json!([{"method": "__dispatch", "params": ["counter-never", []], "metadata": {}}]),
        ))
        .await;

    response.assert_status(500).assert_see("counter-never");
}

#[laravel::test]
async fn a_json_action_answers_with_its_value_and_no_markup(app: Application) {
    let page = parse(&app.get("/livewire/counter").await.text());

    let response = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({}),
            json!([{"method": "report", "params": [], "metadata": {}}]),
        ))
        .await;
    response.assert_ok();

    let component = &response.json()["components"][0];
    assert_eq!(component["effects"]["returns"], json!([{"count": 5, "doubled": 10}]));
    assert!(
        component["effects"].get("html").is_none(),
        "a JSON action renders nothing"
    );
    assert!(component.get("snapshot").is_some(), "and still sends the signed state");

    let page_snapshot: Value = serde_json::from_str(&page.snapshot).expect("valid JSON");
    assert_eq!(page_snapshot["memo"]["json"], json!(["report", "report_validated"]));
}

#[laravel::test]
async fn the_snapshot_lists_the_async_actions_and_the_isolation(app: Application) {
    let page = parse(&app.get("/livewire/counter").await.text());
    let snapshot: Value = serde_json::from_str(&page.snapshot).expect("valid JSON");

    assert_eq!(snapshot["memo"]["isolate"], json!(true));
    assert_eq!(
        snapshot["memo"]["async"],
        json!(["refresh_later", "report", "report_validated"])
    );
}

#[laravel::test]
async fn every_render_carries_the_components_transition(app: Application) {
    let page = parse(&app.get("/livewire/counter").await.text());

    let response = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({}),
            json!([{"method": "increment", "params": [], "metadata": {}}]),
        ))
        .await;

    assert_eq!(
        response.json()["components"][0]["effects"]["transition"],
        json!({"type": "fade"})
    );
}

#[laravel::test]
async fn each_component_answers_with_its_script_effect(app: Application) {
    let response = app.get("/livewire/counter-pair").await;
    response.assert_ok();

    let html = response.text();

    // The block is not printed inline: the client runs it from the effect, per component instance.
    assert!(
        !html.contains("<script>window.__counterScripts"),
        "the script block is captured, not rendered inline"
    );
    assert_eq!(html.matches("wire:id=\"").count(), 2, "both components render");

    let effects: Vec<Value> = attributes(&html, "wire:effects")
        .iter()
        .map(|value| serde_json::from_str(&unescape(value)).expect("the effects are JSON"))
        .collect();
    assert_eq!(effects.len(), 2, "one effect set per component");
    for effect in &effects {
        let script = effect["scripts"]["counter:script:0"]
            .as_str()
            .expect("the component carries its script");
        assert!(script.contains("__counterScripts"), "the captured block: {script}");
    }

    let snapshots: Vec<Value> = attributes(&html, "wire:snapshot")
        .iter()
        .map(|value| serde_json::from_str(&unescape(value)).expect("the snapshot is JSON"))
        .collect();
    for snapshot in &snapshots {
        assert_eq!(snapshot["memo"]["scripts"], json!(["counter:script:0"]));
    }
}

#[laravel::test]
async fn a_component_module_is_served_from_its_encoded_url(app: Application) {
    let html = app.get("/livewire/counter").await.text();
    let page = parse(&html);
    let prefix = page.update_uri.trim_end_matches("/update");

    // Mounting announces both modules, with the hash the browser appends for cache busting.
    assert!(html.contains("styleModule"), "the stylesheet is announced");
    assert!(html.contains("scriptModule"), "the script is announced");

    let script = app.get(format!("{prefix}/js/counter.js")).await;
    script.assert_ok();
    script.assert_header("content-type", "application/javascript; charset=utf-8");
    assert!(script.text().contains("export function run"));

    let style = app.get(format!("{prefix}/css/counter.css")).await;
    style.assert_ok();
    style.assert_header("content-type", "text/css; charset=utf-8");
    assert!(style.text().contains("tabular-nums"), "the file is served");
    assert!(
        style.text().contains(r#"[wire\:name="counter"]"#),
        "a component's stylesheet is scoped to its element"
    );

    // A component without a module, a name that would escape, and a wrong extension are all 404s.
    app.get(format!("{prefix}/js/missing-component.js"))
        .await
        .assert_status(404);
    app.get(format!("{prefix}/js/..--etc--passwd.js"))
        .await
        .assert_status(404);
    app.get(format!("{prefix}/js/counter.css")).await.assert_status(404);
}

#[laravel::test]
async fn the_update_endpoint_hides_itself_from_other_clients(app: Application) {
    let page = parse(&app.get("/livewire/counter").await.text());

    app.post(&page.update_uri)
        .json(json!({"components": []}))
        .await
        .assert_status(404);

    app.post(&page.update_uri)
        .header("x-livewire", "1")
        .json(json!({"components": []}))
        .await
        .assert_status(404);
}

#[laravel::test]
async fn the_runtime_is_served_from_the_application_prefix(app: Application) {
    let html = app.get("/livewire/counter").await.text();
    let page = parse(&html);
    let prefix = page.update_uri.trim_end_matches("/update");

    let response = app.get(format!("{prefix}/livewire.min.js")).await;

    response.assert_ok();
    let body = response.text();
    assert!(body.contains("Livewire"), "the bundle is the runtime");
    response.assert_header("content-type", "application/javascript; charset=utf-8");

    app.get(format!("{prefix}/missing.js")).await.assert_status(404);
}

#[laravel::test]
async fn the_lab_is_the_home_page(app: Application) {
    let home = app.get("/").await;
    home.assert_ok();
    home.assert_see("Feature lab");

    // The published links name the old path, which still answers with the same page.
    app.get("/livewire/lab").await.assert_ok().assert_see("Feature lab");
}

#[laravel::test]
async fn a_form_object_is_updated_through_its_paths(app: Application) {
    let page = parse(&app.get("/livewire/profile").await.text());

    let snapshot: Value = serde_json::from_str(&unescape(&page.snapshot)).expect("valid JSON");
    assert_eq!(
        snapshot["data"]["preferences"],
        json!([{ "name": "", "newsletter": false }, { "s": "form" }]),
        "a form object crosses as a tagged tuple"
    );

    let response = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({ "preferences.name": "Ada", "preferences.newsletter": true }),
            json!([]),
        ))
        .await;

    response.assert_ok();

    let body = response.json();
    let component = &body["components"][0];
    let html = component["effects"]["html"].as_str().unwrap_or_default();
    // Morph markers wrap the `{% if %}`, so the summary is asserted in pieces.
    let summary = html.split("data-summary").nth(1).unwrap_or_default();
    assert!(summary.contains(">Ada"), "the name updated: {summary}");
    assert!(summary.contains("— subscribed"), "the checkbox updated: {summary}");

    let snapshot: Value =
        serde_json::from_str(component["snapshot"].as_str().expect("a snapshot")).expect("valid JSON");
    assert_eq!(
        snapshot["data"]["preferences"],
        json!([{ "name": "Ada", "newsletter": true }, { "s": "form" }])
    );
    assert_eq!(component["effects"]["returns"], json!([]), "no calls, no return slots");
}

#[laravel::test]
async fn an_unauthorized_action_is_refused_with_a_403(app: Application) {
    let page = parse(&app.get("/livewire/counter").await.text());

    let refused = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({}),
            json!([{"method": "secret", "params": [], "metadata": {}}]),
        ))
        .await;

    refused.assert_forbidden();

    // The same page's allowed action still runs, so the refusal is the method's and not the page's.
    let allowed = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({}),
            json!([{"method": "increment", "params": [], "metadata": {}}]),
        ))
        .await;

    allowed.assert_ok();
}

#[laravel::test]
async fn a_lazy_component_renders_a_placeholder_then_its_view(app: Application) {
    let html = app.get("/livewire/deferred").await.text();
    let page = parse(&html);

    assert!(
        html.contains(r#"wire:init="__lazyLoad""#),
        "the placeholder asks the browser to load the component"
    );
    assert!(
        html.contains("data-placeholder"),
        "the configured placeholder view rendered: {html}"
    );
    assert!(!html.contains("data-title"), "the first render leaves the view out");

    let snapshot: Value = serde_json::from_str(&unescape(&page.snapshot)).expect("valid JSON");
    assert_eq!(
        snapshot["memo"]["lazyLoaded"],
        json!(false),
        "the component is not loaded yet"
    );

    let loaded = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({}),
            json!([{"method": "__lazyLoad", "params": [], "metadata": {}}]),
        ))
        .await;

    loaded.assert_ok();

    let body = loaded.json();
    let component = &body["components"][0];
    let html = component["effects"]["html"].as_str().unwrap_or_default();
    assert!(html.contains("data-title"), "the load renders the view: {html}");
    assert!(html.contains("Late"), "with the page's prop: {html}");

    let snapshot: Value =
        serde_json::from_str(component["snapshot"].as_str().expect("a snapshot")).expect("valid JSON");
    assert_eq!(
        snapshot["memo"]["lazyLoaded"],
        json!(true),
        "the component is loaded now"
    );
}

#[laravel::test]
async fn a_lazy_placeholder_refuses_other_updates_and_calls_until_loaded(_app: Application) {
    let app = app::testing::configure().with_envs([("APP_DEBUG", "false")]).create();
    let html = app.get("/livewire/deferred").await.text();
    let page = parse(&html);

    for (label, updates, calls) in [
        (
            "$refresh",
            json!({}),
            json!([{"method": "$refresh", "params": [], "metadata": {}}]),
        ),
        (
            "$set",
            json!({}),
            json!([{"method": "$set", "params": ["title", "Nope"], "metadata": {}}]),
        ),
        (
            "$commit",
            json!({}),
            json!([{"method": "$commit", "params": [], "metadata": {}}]),
        ),
        ("an empty call list", json!({}), json!([])),
        ("a property update", json!({"title": "Nope"}), json!([])),
    ] {
        let refused = app
            .post(&page.update_uri)
            .header("x-livewire", "1")
            .json(update(&page, &page.snapshot, updates, calls))
            .await;

        refused.assert_status(419);
        assert!(refused.text().is_empty(), "{label} leaks nothing");
    }

    let loaded = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({}),
            json!([{"method": "__lazyLoad", "params": [], "metadata": {}}]),
        ))
        .await;

    loaded.assert_ok();
    let body = loaded.json();
    let snapshot: Value =
        serde_json::from_str(body["components"][0]["snapshot"].as_str().expect("a snapshot")).expect("valid JSON");
    assert_eq!(snapshot["memo"]["lazyLoaded"], json!(true));
}

#[laravel::test]
async fn a_page_that_redirects_in_mount_answers_with_a_redirect(app: Application) {
    let response = app.get("/livewire/page-redirect").await;
    assert_eq!(response.status(), 302, "a mount redirect is an HTTP redirect");
    let location = response
        .headers()
        .get("location")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    assert_eq!(location, "/livewire/page-demo");
    assert!(
        !response.text().contains("data-redirect-page"),
        "the page body does not render"
    );

    let with_header = app.get("/livewire/page-redirect").header("x-livewire", "1").await;
    assert_eq!(
        with_header.status(),
        302,
        "the page route still redirects when the request carries the Livewire header"
    );
}

#[laravel::test]
async fn nested_and_array_uploads_append_and_remove(app: Application) {
    let mut page = parse(&app.get("/livewire/upload").await.text());

    let asked = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({}),
            json!([{"method": "_startUpload", "params": ["photo"], "metadata": {}}]),
        ))
        .await;
    asked.assert_ok();
    let url = asked.json()["components"][0]["effects"]["dispatches"]
        .as_array()
        .expect("a dispatch")
        .iter()
        .find(|event| event["name"] == "upload:generatedSignedUrl")
        .expect("the signed URL")["params"]["url"]
        .as_str()
        .expect("a URL")
        .to_owned();

    let boundary = "----livewiretest2";
    let multipart = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"files[]\"; filename=\"one.txt\"\r\nContent-Type: text/plain\r\n\r\nfirst\r\n--{boundary}\r\nContent-Disposition: form-data; name=\"files[]\"; filename=\"two.txt\"\r\nContent-Type: text/plain\r\n\r\nsecond\r\n--{boundary}--\r\n"
    );
    let stored = app
        .post(&url)
        .header("accept", "application/json")
        .header("x-csrf-token", &page.token)
        .header("content-type", format!("multipart/form-data; boundary={boundary}"))
        .body(multipart)
        .await;
    assert_eq!(stored.status(), 200, "the upload is accepted: {}", stored.text());
    let stored: Value = serde_json::from_str(&stored.text()).expect("paths");
    let paths: Vec<String> = stored["paths"]
        .as_array()
        .expect("two paths")
        .iter()
        .map(|path| path.as_str().expect("a path").to_owned())
        .collect();
    assert_eq!(paths.len(), 2);
    let filenames: Vec<String> = paths
        .iter()
        .map(|path| path.split_once(':').expect("token:name").1.to_owned())
        .collect();

    let finish = |page: &Page, name: &str, refs: Vec<String>, multiple: bool, append: bool| {
        let call = json!([{
            "method": "_finishUpload",
            "params": [name, refs, multiple, append],
            "metadata": {},
        }]);
        update(page, &page.snapshot, json!({}), call)
    };

    let finished = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(finish(&page, "photo", vec![paths[0].clone()], false, false))
        .await;
    finished.assert_ok();
    let snapshot = remember_snapshot(&mut page, &finished.json());
    assert_eq!(snapshot["data"]["photo"], json!(filenames[0]));

    let nested = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(finish(&page, "form.attachment", vec![paths[1].clone()], false, false))
        .await;
    nested.assert_ok();
    let snapshot = remember_snapshot(&mut page, &nested.json());
    assert_eq!(
        snapshot["data"]["form"][0]["attachment"],
        json!(filenames[1]),
        "a nested file field is written through its dotted path"
    );

    let appended = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(finish(&page, "form.files", paths.clone(), true, true))
        .await;
    appended.assert_ok();
    let snapshot = remember_snapshot(&mut page, &appended.json());
    assert_eq!(
        snapshot["data"]["form"][0]["files"],
        json!([filenames[0], filenames[1]]),
        "a multiple nested upload writes the whole array"
    );

    let appended = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(finish(&page, "form.files", vec![paths[0].clone()], true, true))
        .await;
    appended.assert_ok();
    let snapshot = remember_snapshot(&mut page, &appended.json());
    assert_eq!(
        snapshot["data"]["form"][0]["files"],
        json!([filenames[0], filenames[1], filenames[0]]),
        "append adds to the existing array"
    );

    let single_to_array = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(finish(&page, "photos", vec![paths[0].clone()], false, false))
        .await;
    single_to_array.assert_ok();
    let snapshot = remember_snapshot(&mut page, &single_to_array.json());
    assert_eq!(snapshot["data"]["photos"], json!([filenames[0]]));

    let single_to_array = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(finish(&page, "photos", vec![paths[1].clone()], false, false))
        .await;
    single_to_array.assert_ok();
    let snapshot = remember_snapshot(&mut page, &single_to_array.json());
    assert_eq!(
        snapshot["data"]["photos"],
        json!([filenames[0], filenames[1]]),
        "a single upload appends to an array field"
    );

    let removed = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({}),
            json!([{"method": "_removeUpload", "params": ["photos", filenames[0]], "metadata": {}}]),
        ))
        .await;
    removed.assert_ok();
    let body = removed.json();
    let snapshot = remember_snapshot(&mut page, &body);
    assert_eq!(
        snapshot["data"]["photos"],
        json!([filenames[1]]),
        "remove takes the matching file out of the array"
    );
    let dispatches = body["components"][0]["effects"]["dispatches"]
        .as_array()
        .expect("a dispatch");
    assert!(
        dispatches
            .iter()
            .any(|event| event["name"] == "upload:removed" && event["params"]["name"] == "photos"),
        "the browser is told which field lost a file"
    );

    let removed = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({}),
            json!([{"method": "_removeUpload", "params": ["photo", filenames[0]], "metadata": {}}]),
        ))
        .await;
    removed.assert_ok();
    let snapshot = remember_snapshot(&mut page, &removed.json());
    assert_eq!(
        snapshot["data"]["photo"],
        json!(""),
        "removing the single file clears the field"
    );
}

#[laravel::test]
async fn an_island_answer_carries_its_fragment_and_not_the_markup(app: Application) {
    let html = app.get("/livewire/ticker").await.text();
    let page = parse(&html);

    assert!(html.contains("FRAGMENT:type=island|name=log"), "the block is an island");
    assert!(
        html.contains("<p data-count>0</p>") || html.contains("data-count>0"),
        "it starts at zero"
    );

    let loaded = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({}),
            json!([{
                "method": "tick",
                "params": [],
                "metadata": {"island": {"name": "log", "mode": "morph"}},
            }]),
        ))
        .await;

    loaded.assert_ok();

    let body = loaded.json();
    let effects = &body["components"][0]["effects"];

    assert!(
        effects.get("html").is_none(),
        "the whole component is not sent: {effects}"
    );
    let fragments = effects["islandFragments"].as_array().expect("island fragments");
    assert_eq!(fragments.len(), 1, "one fragment per island the call came from");
    let fragment = fragments[0].as_str().expect("fragment html");
    assert!(
        fragment.contains("name=log"),
        "the fragment names its island: {fragment}"
    );
    assert!(
        fragment.contains("data-count>1"),
        "the fragment holds the new state: {fragment}"
    );
    assert!(
        fragment.contains("data-tick"),
        "the action lives inside the island, so the browser sends its context: {fragment}"
    );
}

#[laravel::test]
async fn a_page_component_renders_the_whole_document(app: Application) {
    let response = app.get("/livewire/page-demo").await;

    response.assert_ok();
    response.assert_header("pragma", "no-cache");
    response.assert_header(
        "cache-control",
        "no-cache, must-revalidate, no-store, max-age=0, private",
    );

    let html = response.text();
    assert!(html.contains("<!DOCTYPE html>"), "the layout is part of the response");
    assert!(
        html.contains("<title>A page component · "),
        "the class title reaches the layout"
    );
    assert!(
        html.contains("<h1>A page component</h1>"),
        "the component's own view renders"
    );
    assert!(html.contains("wire:snapshot"), "the page is a live component");
    assert!(
        html.contains("livewire-styles") || html.contains("<style"),
        "the styles are present"
    );

    let page = parse(&html);
    let clicked = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({}),
            json!([{"method": "click", "params": [], "metadata": {}}]),
        ))
        .await;

    clicked.assert_ok();
    let snapshot: Value = serde_json::from_str(
        clicked.json()["components"][0]["snapshot"]
            .as_str()
            .expect("a snapshot"),
    )
    .expect("valid JSON");
    assert_eq!(snapshot["data"]["clicks"], json!(1), "the page is live");
}

#[laravel::test]
async fn a_policy_that_fails_is_a_server_fault_not_a_refusal(app: Application) {
    let page = parse(&app.get("/livewire/counter").await.text());

    let failed = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({}),
            json!([{"method": "fragile", "params": [], "metadata": {}}]),
        ))
        .await;

    // A production response keeps the message out of the body, as every 500 does; the status is
    // what a caller acts on, and it is neither the 404 of a malformed payload nor the 403 of a
    // refusal.
    assert_eq!(failed.status(), 500, "a failed policy is a server fault");
}

/// Every component's snapshot on a page, in render order.
fn snapshots(html: &str) -> Vec<String> {
    let needle = "wire:snapshot=\"";
    let mut found = Vec::new();
    let mut rest = html;

    while let Some(at) = rest.find(needle) {
        let value = &rest[at + needle.len()..];
        let end = value.find('"').expect("the attribute closes");
        found.push(unescape(&value[..end]));
        rest = &value[end..];
    }

    found
}

#[laravel::test]
async fn an_unchanged_reactive_child_skips_its_render(app: Application) {
    let html = app.get("/livewire/nested").await.text();
    let page = parse(&html);
    let all = snapshots(&html);

    assert_eq!(all.len(), 2, "the wrapper and its child");

    // The parent's slot renders as elements, and is not component state.
    let slot_at = html.find("data-slot>").expect("the child renders its slot");
    let slot = &html[slot_at..(slot_at + 200).min(html.len())];
    assert!(
        slot.contains("<em data-slot-content>"),
        "the slot's markup renders: {slot}"
    );
    assert!(!slot.contains("&lt;em"), "the slot is not escaped: {slot}");
    assert!(
        slot.contains("FRAGMENT:type=slot"),
        "the slot is a fragment of the child: {slot}"
    );

    let wrapper: Value = serde_json::from_str(&all[0]).expect("the wrapper's snapshot");
    let child: Value = serde_json::from_str(&all[1]).expect("the child's snapshot");
    assert_eq!(wrapper["memo"]["name"], "nested-wrapper");
    assert_eq!(child["memo"]["name"], "nested-child");
    assert_eq!(
        child["memo"]["props"],
        json!(["step"]),
        "the child names the prop it is driven by"
    );
    assert!(
        child["data"].get("slot").is_none(),
        "a slot is not component state: {child}"
    );

    let child_id = child["memo"]["id"].as_str().expect("the child's id");
    let marker = format!("FRAGMENT:type=slot|name=slot|token=slot|id={child_id}");
    assert!(
        html.contains(&marker),
        "the child marks its slot as its own fragment: {marker}"
    );
    let child_id = child["memo"]["id"].as_str().expect("an id").to_owned();

    let commit = || json!([{"method": "$commit", "params": [], "metadata": {}}]);

    // Nothing moved: the child has no reason to render.
    let quiet = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(json!({
            "_token": page.token,
            "components": [
                {"snapshot": all[0], "updates": {}, "calls": commit()},
                {"snapshot": all[1], "updates": {}, "calls": commit()},
            ],
        }))
        .await;

    quiet.assert_ok();
    let body = quiet.json();
    let components = body["components"].as_array().expect("one answer per component");
    assert_eq!(components[0].get("skip"), None, "the wrapper renders");

    // The wrapper stubbed the child, so it hands back the slot as a fragment for the browser to
    // morph inside the child's element.
    let fragments = components[0]["effects"]["slotFragments"]
        .as_array()
        .expect("the wrapper sends the slot it stubbed");
    assert_eq!(fragments.len(), 1, "one slot, one fragment");
    let fragment = fragments[0].as_str().expect("fragment html");
    assert!(
        fragment.contains(&format!("id={child_id}")),
        "the fragment names the child: {fragment}"
    );
    assert!(
        fragment.contains("<em data-slot-content>"),
        "the fragment holds the slot: {fragment}"
    );
    assert_eq!(components[1]["skip"], json!(true), "the child is skipped");
    assert_eq!(components[1]["id"], json!(child_id), "the answer names the child");

    // The parent moves the prop: the child must render, with the parent's value.
    let moved = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(json!({
            "_token": page.token,
            "components": [
                {"snapshot": all[0], "updates": {}, "calls": [{"method": "bump", "params": [], "metadata": {}}]},
                {"snapshot": all[1], "updates": {}, "calls": commit()},
            ],
        }))
        .await;

    moved.assert_ok();
    let body = moved.json();
    let child_answer = &body["components"][1];
    let rendered: Value =
        serde_json::from_str(child_answer["snapshot"].as_str().expect("the child rendered")).expect("valid JSON");

    assert_eq!(
        rendered["data"]["step"],
        json!(1),
        "the parent's value reached the child"
    );
    let child_html = child_answer["effects"]["html"].as_str().unwrap_or_default();
    assert!(
        child_html.contains("data-child-step>1"),
        "the child's markup shows the new step: {child_html}"
    );
    assert!(
        child_html.contains("<em data-slot-content>"),
        "the slot still renders on a later render: {child_html}"
    );
}

#[laravel::test]
async fn a_failed_rule_renders_with_its_message_in_the_snapshot(app: Application) {
    let page = parse(&app.get("/livewire/counter").await.text());

    // An empty label fails `required`, and the answer is still a 200 with new markup.
    let rejected = save!(app, page, &page.snapshot, json!({ "label": "" }));
    rejected.assert_ok();

    let body = rejected.json();
    let component = &body["components"][0];
    let snapshot: Value =
        serde_json::from_str(component["snapshot"].as_str().expect("a snapshot")).expect("valid JSON");
    let errors = snapshot["memo"]["errors"]
        .as_object()
        .expect("the memo carries the errors");

    assert!(errors.contains_key("label"), "the failing field is named: {errors:?}");
    // The client's `$errors.first(field)` reads `messages[0]`, so the message is a list.
    assert!(
        errors["label"]
            .as_array()
            .is_some_and(|messages| messages.first().is_some_and(|message| message.is_string())),
        "the field maps to a list of messages: {errors:?}"
    );
    assert_eq!(
        component["effects"]["returns"],
        json!([null]),
        "the call occupies its slot"
    );
    assert!(component["effects"]["html"].is_string(), "the component still renders");

    // A label past `max_length(10)` fails too.
    let too_long = save!(
        app,
        page,
        component["snapshot"].as_str().expect("a snapshot"),
        json!({ "label": "0123456789abc" })
    );
    too_long.assert_ok();
    let body = too_long.json();
    let snapshot: Value =
        serde_json::from_str(body["components"][0]["snapshot"].as_str().expect("a snapshot")).expect("valid JSON");
    assert!(
        snapshot["memo"]["errors"].get("label").is_some(),
        "the long label is rejected: {}",
        snapshot["memo"]["errors"]
    );

    // A label the rules accept clears the bag.
    let accepted = save!(
        app,
        page,
        body["components"][0]["snapshot"].as_str().expect("a snapshot"),
        json!({ "label": "ok" })
    );
    accepted.assert_ok();
    let body = accepted.json();
    let snapshot: Value =
        serde_json::from_str(body["components"][0]["snapshot"].as_str().expect("a snapshot")).expect("valid JSON");
    assert!(
        snapshot["memo"].get("errors").is_none(),
        "no errors once the field passes: {snapshot}"
    );
}

#[laravel::test]
async fn a_component_pages_through_the_paginator(app: Application) -> laravel::Result<()> {
    use app::models::{Post, User};
    use laravel::model::create;

    let user = User::factory().create().await?;

    for title in ["First", "Second", "Third"] {
        create!(Post {
            user: &user,
            title,
            body: "Body"
        })
        .await?;
    }

    let html = app.get("/livewire/post-list").await.text();
    let page = parse(&html);

    // The newest two rows, and the page's own address.
    assert_eq!(html.matches("data-row=").count(), 2, "a page holds two rows");
    assert!(html.contains("data-row"), "rows render: {html}");
    assert!(
        html.contains(">Third<") && html.contains(">Second<"),
        "newest first: {html}"
    );
    assert!(!html.contains(">First<"), "the older post waits for page two");

    let moved = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({}),
            json!([{"method": "nextPage", "params": [], "metadata": {}}]),
        ))
        .await;

    moved.assert_ok();

    let body = moved.json();
    let component = &body["components"][0];
    let markup = component["effects"]["html"].as_str().unwrap_or_default();
    assert!(
        markup.contains(">First<"),
        "the next page holds the older post: {markup}"
    );
    assert!(!markup.contains(">Third<"), "the first page's rows are gone: {markup}");

    let snapshot: Value =
        serde_json::from_str(component["snapshot"].as_str().expect("a snapshot")).expect("valid JSON");
    assert_eq!(snapshot["data"]["page"], json!(2));
    assert_eq!(
        snapshot["data"]["paginator"]["last_page"],
        json!(2),
        "the paginator carries the last page"
    );
    assert_eq!(snapshot["data"]["__meta__"]["paginator"]["s"], json!("pgn"));

    // A page past the end is clamped rather than empty.
    let clamped = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            component["snapshot"].as_str().expect("a snapshot"),
            json!({}),
            json!([{"method": "gotoPage", "params": [99], "metadata": {}}]),
        ))
        .await;
    clamped.assert_ok();
    let clamped_body = clamped.json();
    let snapshot: Value = serde_json::from_str(clamped_body["components"][0]["snapshot"].as_str().expect("a snapshot"))
        .expect("valid JSON");
    assert_eq!(snapshot["data"]["page"], json!(2), "the page stays inside the range");

    // The trait's own previous and reset actions.
    let back = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            clamped_body["components"][0]["snapshot"].as_str().expect("a snapshot"),
            json!({}),
            json!([{"method": "previousPage", "params": [], "metadata": {}}]),
        ))
        .await;
    back.assert_ok();
    let back_snapshot: Value =
        serde_json::from_str(back.json()["components"][0]["snapshot"].as_str().expect("a snapshot"))
            .expect("valid JSON");
    assert_eq!(back_snapshot["data"]["page"], json!(1), "previousPage goes back");

    let reset = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            clamped_body["components"][0]["snapshot"].as_str().expect("a snapshot"),
            json!({}),
            json!([{"method": "resetPage", "params": [], "metadata": {}}]),
        ))
        .await;
    reset.assert_ok();
    let reset_snapshot: Value =
        serde_json::from_str(reset.json()["components"][0]["snapshot"].as_str().expect("a snapshot"))
            .expect("valid JSON");
    assert_eq!(reset_snapshot["data"]["page"], json!(1), "resetPage returns to one");

    Ok(())
}

#[laravel::test]
async fn a_model_reference_fetches_its_row_before_the_render(app: Application) -> laravel::Result<()> {
    use app::models::{Post, User};
    use laravel::model::create;

    let user = User::factory().create().await?;
    let post = create!(Post {
        user: &user,
        title: "Held by reference",
        body: "The body"
    })
    .await?;

    let html = app.get("/livewire/post-card").await.text();
    let page = parse(&html);

    assert!(html.contains("data-empty"), "an empty reference shows nothing: {html}");
    let start: Value = serde_json::from_str(&unescape(&page.snapshot)).expect("valid JSON");
    assert_eq!(start["data"]["post"], Value::Null, "an empty reference crosses as null");

    // The action points the card at the row; the same response already renders it.
    let loaded = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({}),
            json!([{"method": "load", "params": [post.id], "metadata": {}}]),
        ))
        .await;

    loaded.assert_ok();

    let body = loaded.json();
    let component = &body["components"][0];
    let markup = component["effects"]["html"].as_str().unwrap_or_default();
    assert!(
        markup.contains("Held by reference"),
        "the fetched row renders: {markup}"
    );
    assert!(markup.contains("The body"), "its columns render: {markup}");

    let snapshot: Value =
        serde_json::from_str(component["snapshot"].as_str().expect("a snapshot")).expect("valid JSON");
    assert_eq!(snapshot["data"]["post"], json!(post.id), "the snapshot keeps the key");
    assert_eq!(
        snapshot["data"]["__meta__"]["post"]["class"], "post",
        "the synthesizer's metadata rides beside it"
    );
    assert!(
        !snapshot["data"].to_string().contains("Held by reference"),
        "the row itself never crosses the wire: {snapshot}"
    );

    // A browser update writes the key as well, and the second resolve pass fetches it.
    let second = create!(Post {
        user: &user,
        title: "Second post",
        body: "Another body"
    })
    .await?;
    let set = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            component["snapshot"].as_str().expect("a snapshot"),
            json!({ "post": second.id }),
            json!([]),
        ))
        .await;

    set.assert_ok();
    let body = set.json();
    let markup = body["components"][0]["effects"]["html"].as_str().unwrap_or_default();
    assert!(
        markup.contains("Second post"),
        "a $set-style key resolves too: {markup}"
    );

    // A key that names nothing is a 404, not an empty card.
    let missing = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({}),
            json!([{"method": "load", "params": [9_999_999], "metadata": {}}]),
        ))
        .await;

    assert_eq!(missing.status(), 404, "a missing row is not found");

    Ok(())
}

#[laravel::test]
async fn an_upload_goes_through_a_signed_url(app: Application) {
    let page = parse(&app.get("/livewire/upload").await.text());

    // The browser asks where to post, and the answer names a signed URL.
    let asked = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({}),
            json!([{"method": "_startUpload", "params": ["photo"], "metadata": {}}]),
        ))
        .await;

    asked.assert_ok();
    let body = asked.json();
    let dispatches = body["components"][0]["effects"]["dispatches"]
        .as_array()
        .expect("the answer dispatches the URL");
    let event = dispatches
        .iter()
        .find(|event| event["name"] == "upload:generatedSignedUrl")
        .expect("the client listens for that event");
    let url = event["params"]["url"].as_str().expect("a URL").to_owned();
    assert!(url.contains("signature="), "the URL is signed: {url}");

    // An unsigned copy of the URL is refused before any file is read.
    let unsigned = url.split('?').next().expect("a path").to_owned();
    let refused = app.post(&unsigned).header("accept", "application/json").await;
    assert_eq!(refused.status(), 401, "an unsigned upload is refused");

    // The signed URL accepts the file the browser would send.
    let boundary = "----livewiretest";
    let multipart = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"files[]\"; filename=\"note.txt\"\r\nContent-Type: text/plain\r\n\r\nhello from the browser\r\n--{boundary}--\r\n"
    );
    let stored = app
        .post(&url)
        .header("accept", "application/json")
        .header("x-csrf-token", &page.token)
        .header("content-type", format!("multipart/form-data; boundary={boundary}"))
        .body(multipart)
        .await;

    assert_eq!(stored.status(), 200, "the upload is accepted: {}", stored.text());
    let paths: Value = serde_json::from_str(&stored.text()).expect("paths");
    let path = paths["paths"][0].as_str().expect("a path").to_owned();
    let filename = path
        .split_once(':')
        .map(|(_, filename)| filename)
        .expect("the answer carries a signed temporary reference");
    assert!(
        filename.ends_with(".txt"),
        "the answer names the temporary file: {path}"
    );

    // Naming that file back writes the component's field.
    let finished = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({}),
            json!([{"method": "_finishUpload", "params": ["photo", [path], false, false], "metadata": {}}]),
        ))
        .await;

    finished.assert_ok();
    let body = finished.json();
    let snapshot: Value =
        serde_json::from_str(body["components"][0]["snapshot"].as_str().expect("a snapshot")).expect("valid JSON");

    assert_eq!(
        snapshot["data"]["photo"],
        json!(filename),
        "the field holds the temporary file name, not its signed reference"
    );
    assert_eq!(
        snapshot["data"]["__meta__"]["photo"]["s"], "fil",
        "the field carries the file synth tag"
    );
    assert!(
        body["components"][0]["effects"]["html"]
            .as_str()
            .unwrap_or_default()
            .contains(filename),
        "the markup shows it"
    );
}

#[laravel::test]
async fn a_forged_temporary_reference_is_refused(app: Application) {
    let page = parse(&app.get("/livewire/upload").await.text());

    let refused = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({}),
            json!([{"method": "_finishUpload", "params": ["photo", ["forged-unsigned-path.txt"], false, false], "metadata": {}}]),
        ))
        .await;

    assert_eq!(refused.status(), 403, "an unsigned temporary reference is refused");
}

#[laravel::test]
async fn an_upload_error_reaches_memo_errors(app: Application) {
    let page = parse(&app.get("/livewire/upload").await.text());

    let answered = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({}),
            json!([{
                "method": "_uploadErrored",
                "params": ["photo", "{\"errors\":{\"files.0\":[\"The file may not be larger than 12 kilobytes.\"]}}", false],
                "metadata": {}
            }]),
        ))
        .await;

    answered.assert_ok();
    let body = answered.json();
    let snapshot: Value =
        serde_json::from_str(body["components"][0]["snapshot"].as_str().expect("a snapshot")).expect("valid JSON");
    assert_eq!(
        snapshot["memo"]["errors"]["photo"][0],
        json!("The file may not be larger than 12 kilobytes."),
        "the upload error is recorded for the field"
    );
}

#[laravel::test]
async fn an_upload_past_the_configured_size_is_refused(app: Application) {
    let page = parse(&app.get("/livewire/upload").await.text());

    let asked = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({}),
            json!([{"method": "_startUpload", "params": ["photo"], "metadata": {}}]),
        ))
        .await;

    let body = asked.json();
    let url = body["components"][0]["effects"]["dispatches"][0]["params"]["url"]
        .as_str()
        .expect("a URL")
        .to_owned();

    // The configured rules allow 12 MiB; this body is one megabyte past it.
    let oversize = "x".repeat(13 * 1024 * 1024);
    let boundary = "----livewireoversize";
    let multipart = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"files[]\"; filename=\"big.txt\"\r\nContent-Type: text/plain\r\n\r\n{oversize}\r\n--{boundary}--\r\n"
    );

    let refused = app
        .post(&url)
        .header("accept", "application/json")
        .header("x-csrf-token", &page.token)
        .header("content-type", format!("multipart/form-data; boundary={boundary}"))
        .body(multipart)
        .await;

    assert_eq!(
        refused.status(),
        422,
        "the file is refused before it is stored: {}",
        refused.text()
    );
    assert!(
        refused.text().contains("kilobytes"),
        "the answer names the limit: {}",
        refused.text()
    );
    let body: Value = serde_json::from_str(&refused.text()).expect("a JSON error");
    assert_eq!(
        body["errors"]["files.0"][0], body["message"],
        "the browser forwards this shape to _uploadErrored"
    );
}

/// Asks for a signed URL, posts one file to it, and returns the stored temporary name.
async fn upload_one(app: &Application, page: &Page, filename: &str, boundary: &str) -> String {
    let asked = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            page,
            &page.snapshot,
            json!({}),
            json!([{"method": "_startUpload", "params": ["photo"], "metadata": {}}]),
        ))
        .await;
    assert!(asked.status().is_success(), "the URL is issued");
    let url = asked.json()["components"][0]["effects"]["dispatches"][0]["params"]["url"]
        .as_str()
        .expect("a URL")
        .to_owned();

    let multipart = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"files[]\"; filename=\"{filename}\"\r\nContent-Type: application/octet-stream\r\n\r\nbytes\r\n--{boundary}--\r\n"
    );
    let stored = app
        .post(&url)
        .header("accept", "application/json")
        .header("x-csrf-token", &page.token)
        .header("content-type", format!("multipart/form-data; boundary={boundary}"))
        .body(multipart)
        .await;

    assert_eq!(stored.status(), 200, "the file is stored: {}", stored.text());
    let paths: Value = serde_json::from_str(&stored.text()).expect("paths");

    paths["paths"][0]
        .as_str()
        .expect("a path")
        .split_once(':')
        .map(|(_, filename)| filename.to_owned())
        .expect("a signed temporary reference")
}

#[laravel::test]
async fn only_a_previewable_file_can_be_previewed(app: Application) {
    let page = parse(&app.get("/livewire/upload").await.text());
    let prefix = page
        .update_uri
        .strip_suffix("/update")
        .expect("the update endpoint sits under the prefix")
        .to_owned();

    let picture = upload_one(&app, &page, "picture.png", "----previewpng").await;
    let text = upload_one(&app, &page, "note.txt", "----previewtxt").await;

    let preview = livewire::uploads::preview_url(&picture).expect("a preview URL");
    let shown = app.get(&preview).await;
    assert_eq!(shown.status(), 200, "a png may be previewed");
    assert_eq!(
        shown.header("content-type"),
        Some("image/png"),
        "it is served with its own type"
    );

    let unsigned = app.get(format!("{prefix}/preview-file/{picture}")).await;
    assert_eq!(unsigned.status(), 401, "a preview needs its signature");

    let preview = livewire::uploads::preview_url(&text).expect("a preview URL");
    let refused = app.get(&preview).await;
    assert_eq!(refused.status(), 403, "a text file is not previewable");
}

#[laravel::test]
async fn a_streamed_answer_carries_its_frames_before_the_payload(app: Application) {
    let html = app.get("/livewire/streamer").await.text();
    assert!(html.contains("wire:stream=\"log\""), "the target survives the render");
    let page = parse(&html);

    let streamed = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({}),
            json!([{"method": "run", "params": [], "metadata": {}}]),
        ))
        .await;

    streamed.assert_ok();
    assert_eq!(
        streamed.header("content-type"),
        Some("text/event-stream"),
        "the answer is a stream"
    );
    assert_eq!(streamed.header("x-livewire-stream"), Some("true"));
    assert_eq!(streamed.header("x-accel-buffering"), Some("no"));

    let body = streamed.text();
    assert!(
        body.starts_with(r#"{"stream":true"#),
        "the frames come first: {body:.80}"
    );
    assert_eq!(body.matches(r#""endStream":true"#).count(), 3, "one frame per line");

    // The payload a plain answer would have sent follows the frames.
    let payload_at = body.rfind(r#"{"components""#).expect("the payload follows the frames");
    let payload: Value = serde_json::from_str(&body[payload_at..]).expect("the payload parses");
    assert!(
        payload["components"][0]["snapshot"].is_string(),
        "the payload carries the snapshot: {payload}"
    );
}

#[laravel::test]
async fn a_stream_can_target_an_element_and_a_ref(app: Application) {
    let page = parse(&app.get("/livewire/streamer").await.text());

    let streamed = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({}),
            json!([{"method": "run_targets", "params": [], "metadata": {}}]),
        ))
        .await;

    streamed.assert_ok();
    assert_eq!(streamed.header("x-accel-buffering"), Some("no"));
    let body = streamed.text();
    assert!(body.contains(r#""type":"element""#), "{body:.200}");
    assert!(body.contains(r#""el":"[data-target]""#), "{body:.200}");
    assert!(body.contains(r#""type":"ref""#), "{body:.200}");
    assert!(body.contains(r#""ref":"target-ref""#), "{body:.200}");
}

#[laravel::test]
async fn an_update_from_another_origin_is_refused(app: Application) {
    let html = app.get("/livewire/counter").await.text();
    let page = parse(&html);

    let snapshot: Value = serde_json::from_str(&unescape(&page.snapshot)).expect("valid JSON");
    assert_eq!(
        snapshot["memo"]["path"], "/livewire/counter",
        "the page's path is recorded"
    );
    assert_eq!(snapshot["memo"]["method"], "GET");
    assert!(
        snapshot["memo"]["origin"].is_string(),
        "and the origin it was rendered on"
    );

    let stolen = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .header("origin", "https://elsewhere.test")
        .json(update(
            &page,
            &page.snapshot,
            json!({}),
            json!([{"method": "increment", "params": [], "metadata": {}}]),
        ))
        .await;

    assert_eq!(stolen.status(), 404, "a snapshot is not driven from another origin");

    let allowed = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({}),
            json!([{"method": "increment", "params": [], "metadata": {}}]),
        ))
        .await;

    allowed.assert_ok();
}

#[laravel::test]
async fn a_guard_runs_on_the_updates_of_the_page_it_was_registered_for(app: Application) {
    let page = parse(&app.get("/livewire/streamer").await.text());

    let paused = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .header("x-paused", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({}),
            json!([{"method": "run", "params": [], "metadata": {}}]),
        ))
        .await;

    assert_eq!(paused.status(), 503, "the guard answers for its own page");

    let allowed = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({}),
            json!([{"method": "run", "params": [], "metadata": {}}]),
        ))
        .await;

    allowed.assert_ok();

    // The guard names one page, so another page's update is untouched.
    let counter = parse(&app.get("/livewire/counter").await.text());
    let other = app
        .post(&counter.update_uri)
        .header("x-livewire", "1")
        .header("x-paused", "1")
        .json(update(
            &counter,
            &counter.snapshot,
            json!({}),
            json!([{"method": "increment", "params": [], "metadata": {}}]),
        ))
        .await;

    other.assert_ok();
}

#[laravel::test]
async fn a_page_a_post_renders_records_its_route_context(app: Application) {
    let page = parse(&app.post("/livewire/counter").await.text());
    let snapshot: Value = serde_json::from_str(&unescape(&page.snapshot)).expect("valid JSON");

    assert_eq!(
        snapshot["memo"]["method"], "POST",
        "the page's method is what rendered it"
    );
    assert_eq!(snapshot["memo"]["path"], "/livewire/counter");

    let refused = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .header("origin", "https://elsewhere.test")
        .json(update(
            &page,
            &page.snapshot,
            json!({}),
            json!([{"method": "increment", "params": [], "metadata": {}}]),
        ))
        .await;

    assert_eq!(refused.status(), 404, "a POST-rendered page is guarded too");
}

#[laravel::test]
async fn the_upload_endpoint_is_throttled_as_configured(app: Application) {
    let page = parse(&app.get("/livewire/upload").await.text());
    let unsigned = page.update_uri.replace("/update", "/upload-file");

    // The configured throttle is 60 attempts in 60 seconds, and the answer to a throttled attempt
    // comes before the handler reads anything.
    let mut statuses = Vec::new();
    for _ in 0..61 {
        statuses.push(app.post(&unsigned).header("accept", "application/json").await.status());
    }

    assert_eq!(
        statuses.iter().filter(|status| status.as_u16() == 401).count(),
        60,
        "the first sixty reach the endpoint"
    );
    assert_eq!(
        statuses.last().copied().map(|status| status.as_u16()),
        Some(429),
        "the sixty-first is throttled"
    );
}

#[laravel::test]
async fn a_preview_cannot_run_anything_and_is_not_sniffed(app: Application) {
    let page = parse(&app.get("/livewire/upload").await.text());

    let asked = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &page.snapshot,
            json!({}),
            json!([{"method": "_startUpload", "params": ["photo"], "metadata": {}}]),
        ))
        .await;
    let body = asked.json();
    let url = body["components"][0]["effects"]["dispatches"]
        .as_array()
        .expect("the answer dispatches the URL")
        .iter()
        .find(|event| event["name"] == "upload:generatedSignedUrl")
        .and_then(|event| event["params"]["url"].as_str())
        .expect("a signed URL")
        .to_owned();

    let boundary = "----livewirepreview";
    let multipart = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"files[]\"; filename=\"dot.png\"\r\nContent-Type: image/png\r\n\r\n\u{89}PNG\r\n--{boundary}--\r\n"
    );
    let stored = app
        .post(&url)
        .header("accept", "application/json")
        .header("x-csrf-token", &page.token)
        .header("content-type", format!("multipart/form-data; boundary={boundary}"))
        .body(multipart)
        .await;
    stored.assert_ok();
    let path = stored.json()["paths"][0]
        .as_str()
        .expect("a path")
        .split_once(':')
        .map(|(_, filename)| filename.to_owned())
        .expect("a signed temporary reference");

    let preview_url = livewire::uploads::preview_url(&path).expect("a preview URL");
    let preview = app.get(&preview_url).await;

    preview.assert_ok();
    preview.assert_header("x-content-type-options", "nosniff");
    preview.assert_header("content-security-policy", "default-src 'none'; sandbox");
    preview.assert_header("content-disposition", &format!("inline; filename=\"{path}\""));
}

#[laravel::test]
async fn a_registered_gate_guards_an_action(app: Application) {
    let page = parse(&app.get("/livewire/counter").await.text());
    let call = json!([{"method": "gated", "params": [], "metadata": {}}]);

    let refused = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(&page, &page.snapshot, json!({}), call.clone()))
        .await;
    refused.assert_status(403);

    let allowed = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .header("x-open", "1")
        .json(update(&page, &page.snapshot, json!({}), call))
        .await;

    allowed.assert_ok();
    assert!(
        allowed.json()["components"][0]["effects"]["html"]
            .as_str()
            .is_some_and(|html| html.contains("data-count>6<")),
        "the gate let the action run"
    );

    // A name the registry does not hold fails closed, even when the request would pass a gate.
    let missing = json!([{"method": "missing_gate", "params": [], "metadata": {}}]);
    let unknown = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .header("x-open", "1")
        .json(update(&page, &page.snapshot, json!({}), missing))
        .await;
    unknown.assert_status(403);
}
