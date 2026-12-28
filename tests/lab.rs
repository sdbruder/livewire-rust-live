//! The feature lab: one page, one test per mechanism it shows.

use laravel::Application;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

/// One component of the lab page: its snapshot, and what the page said about the update endpoint.
struct Page {
    update_uri: String,
    token: String,
}

fn attribute(html: &str, name: &str) -> Option<String> {
    let needle = format!("{name}=\"");
    let start = html.find(&needle)? + needle.len();
    let rest = &html[start..];

    Some(rest[..rest.find('"')?].to_owned())
}

/// Every value of one attribute in the markup.
fn attribute_values(html: &str, name: &str) -> Vec<String> {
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

/// Parses the lab page once and finds every component snapshot by its name.
fn lab(html: &str) -> (Page, Vec<(String, Value)>) {
    let page = Page {
        update_uri: attribute(html, "data-update-uri").expect("the page names the update endpoint"),
        token: attribute(html, "content")
            .filter(|_| html.contains("csrf-token"))
            .unwrap_or_default(),
    };

    let mut components = Vec::new();
    let mut rest = html;

    while let Some(start) = rest.find("wire:snapshot=\"") {
        rest = &rest[start + "wire:snapshot=\"".len()..];
        let end = rest.find('"').expect("the attribute ends");
        let snapshot: Value = serde_json::from_str(&unescape(&rest[..end])).expect("a snapshot is JSON");
        let name = snapshot["memo"]["name"].as_str().unwrap_or_default().to_owned();
        components.push((name, snapshot));
        rest = &rest[end..];
    }

    (page, components)
}

/// One component's snapshot from the parsed page.
fn snapshot_of(components: &[(String, Value)], name: &str) -> Value {
    components
        .iter()
        .find(|(component, _)| component == name)
        .map(|(_, snapshot)| snapshot.clone())
        .unwrap_or_else(|| panic!("the page mounts {name}"))
}

/// The text inside the element whose opening tag carries `marker`.
fn tag_text(html: &str, marker: &str) -> String {
    let start = html[html.find(marker).expect("the marker renders")..]
        .find('>')
        .map(|offset| html.find(marker).expect("the marker renders") + offset + 1)
        .expect("the tag ends");
    let rest = &html[start..];
    let end = rest.find('<').unwrap_or(rest.len());
    rest[..end].trim().to_owned()
}

fn update(page: &Page, snapshot: &Value, calls: Value) -> Value {
    json!({
        "_token": page.token,
        "components": [{
            "snapshot": snapshot.to_string(),
            "updates": {},
            "calls": calls,
        }],
    })
}

fn call(method: &str) -> Value {
    json!([{"method": method, "params": [], "metadata": {}}])
}

#[laravel::test]
async fn the_lab_shows_the_code_behind_each_section(app: Application) {
    let html = app.get("/").await.text();

    assert_eq!(html.matches("class=\"snippet\"").count(), 19, "one block per section");
    assert!(
        html.contains("style=\"color:"),
        "the blocks are highlighted: no script ships for it"
    );
    assert!(
        html.contains("#[derive(Default, LivewireComponent)]"),
        "the first block is the struct"
    );
    assert!(
        !html.contains("<script>window.hljs"),
        "no highlighter script is included"
    );
}

#[laravel::test]
async fn the_lab_page_mounts_every_point(app: Application) {
    let html = app.get("/livewire/lab").await.text();

    assert_eq!(html.matches("data-point=\"").count(), 19, "every point has a section");
    for name in [
        "lab-page",
        "counter",
        "profile",
        "lab-effects",
        "nested-wrapper",
        "deferred",
        "ticker",
        "lab-teleport",
        "post-card",
        "upload",
        "streamer",
        "locale",
        "computed-tags",
        "located-card",
        "namespaced-card",
        "folder-view",
    ] {
        assert!(html.contains(&format!("wire:name=\"{name}\"")), "{name} is mounted");
    }
    assert!(
        html.contains("data-link-posts"),
        "the pagination section links its page"
    );
    assert!(html.contains("data-link-page"), "and so does the page component's");
    assert!(html.contains("data-link-guard"), "and the guarded page's");
    assert!(
        html.contains(r#"data-forwarded="yes""#),
        "the child root carries the forwarded attribute"
    );
    assert!(
        html.contains("A slot for the placeholder"),
        "the placeholder prints the parent's slot"
    );
    assert!(
        html.contains(r#"data-deferred-forwarded="yes""#),
        "the placeholder carries the forwarded attribute"
    );
}

#[laravel::test]
async fn tagged_computed_values_flush_together(app: Application) {
    let html = app.get("/livewire/computed-tags").await.text();
    let (page, components) = lab(&html);
    let computed = snapshot_of(&components, "computed-tags");
    let cached = tag_text(&html, "data-computed-cached");
    let persisted = tag_text(&html, "data-computed-persisted");

    // The mount computes without storing; the first update stores both values.
    let stored = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(&page, &computed, call("$refresh")))
        .await;
    stored.assert_ok();
    let body = stored.json();
    let markup = body["components"][0]["effects"]["html"]
        .as_str()
        .expect("markup")
        .to_owned();
    let stored_cached = tag_text(&markup, "data-computed-cached");
    let stored_persisted = tag_text(&markup, "data-computed-persisted");
    assert_ne!(stored_cached, cached);
    assert_ne!(stored_persisted, persisted);
    let snapshot: Value =
        serde_json::from_str(body["components"][0]["snapshot"].as_str().expect("snapshot")).expect("json");

    // The next update reads both cached values.
    let refreshed = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(&page, &snapshot, call("$refresh")))
        .await;
    refreshed.assert_ok();
    let markup = refreshed.json()["components"][0]["effects"]["html"]
        .as_str()
        .expect("markup")
        .to_owned();
    assert_eq!(
        tag_text(&markup, "data-computed-cached"),
        stored_cached,
        "a cached tag stays"
    );
    assert_eq!(
        tag_text(&markup, "data-computed-persisted"),
        stored_persisted,
        "a persisted tag stays"
    );

    let flushed = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(&page, &snapshot, call("flush_posts")))
        .await;
    flushed.assert_ok();
    let body = flushed.json();
    let markup = body["components"][0]["effects"]["html"]
        .as_str()
        .expect("markup")
        .to_owned();
    let flushed_cached = tag_text(&markup, "data-computed-cached");
    let flushed_persisted = tag_text(&markup, "data-computed-persisted");
    assert_ne!(
        flushed_cached, stored_cached,
        "flushing posts recomputes the tagged cache value"
    );
    assert_ne!(
        flushed_persisted, stored_persisted,
        "flushing posts recomputes the tagged persisted value"
    );

    let snapshot: Value =
        serde_json::from_str(body["components"][0]["snapshot"].as_str().expect("snapshot")).expect("json");
    let again = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(&page, &snapshot, call("$refresh")))
        .await;
    again.assert_ok();
    let markup = again.json()["components"][0]["effects"]["html"]
        .as_str()
        .expect("markup")
        .to_owned();
    assert_eq!(tag_text(&markup, "data-computed-cached"), flushed_cached);
    assert_eq!(tag_text(&markup, "data-computed-persisted"), flushed_persisted);
}

#[laravel::test]
async fn configured_locations_namespaces_and_emoji_directories_render(app: Application) {
    let html = app.get("/livewire/configured-paths").await.text();
    let (page, components) = lab(&html);
    assert!(html.contains("data-located-card"), "a configured location resolves");
    assert!(
        html.contains("data-located-include"),
        "an include falls back to that location"
    );
    assert!(html.contains("data-namespaced-card"), "a configured namespace resolves");

    for (name, marker) in [
        ("located-card", "data-located-count>1<"),
        ("namespaced-card", "data-namespaced-count>1<"),
    ] {
        let snapshot = snapshot_of(&components, name);
        let updated = app
            .post(&page.update_uri)
            .header("x-livewire", "1")
            .json(update(&page, &snapshot, call("increment")))
            .await;
        updated.assert_ok();
        let markup = updated.json()["components"][0]["effects"]["html"]
            .as_str()
            .expect("markup")
            .to_owned();
        assert!(markup.contains(marker), "{name} updates: {markup}");
    }

    let html = app.get("/livewire/folder-view").await.text();
    let (page, components) = lab(&html);
    assert!(html.contains("data-folder-view"), "an emoji directory resolves");
    let folder = snapshot_of(&components, "folder-view");
    let updated = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(&page, &folder, call("increment")))
        .await;
    updated.assert_ok();
    let markup = updated.json()["components"][0]["effects"]["html"]
        .as_str()
        .expect("markup")
        .to_owned();
    assert!(
        markup.contains("data-folder-count>1<"),
        "the folder view updates: {markup}"
    );
}

#[laravel::test]
async fn the_gap_examples_are_embeddable(app: Application) {
    for (path, marker) in [
        ("/examples/computed-tags", "data-computed-tags"),
        ("/examples/configured-paths", "data-located-card"),
        ("/examples/configured-paths", "data-namespaced-card"),
        ("/examples/folder-view", "data-folder-view"),
    ] {
        let response = app.get(path).await;
        response.assert_ok();
        let html = response.text();
        assert!(html.contains(marker), "{path} renders {marker}");
    }
}

#[laravel::test]
async fn the_ticker_snapshot_lists_islands_and_loads_a_nested_placeholder(app: Application) {
    let html = app.get("/livewire/lab").await.text();
    let (page, components) = lab(&html);
    let ticker = snapshot_of(&components, "ticker");

    let islands = ticker["memo"]["islands"].as_array().expect("memo.islands");
    let names: Vec<&str> = islands
        .iter()
        .map(|island| island["name"].as_str().expect("an island name"))
        .collect();
    assert_eq!(
        names,
        [
            "log",
            "always",
            "outer",
            "inner",
            "pair",
            "pair",
            "label",
            "details",
            "feed",
            "lazy",
            "nested-placeholder",
        ]
    );
    assert!(
        islands
            .iter()
            .all(|island| island["token"].as_str().is_some_and(|token| !token.is_empty())),
        "every island carries a token"
    );

    assert!(
        html.contains("data-nested-placeholder"),
        "the nested placeholder renders"
    );
    assert!(html.contains("nested loading 0"), "it reads the component data");
    assert!(
        html.contains("wire:intersect.once=\"__lazyLoadIsland\""),
        "the placeholder loads when scrolled into view"
    );

    let loaded = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(&page, &ticker, island_call("$refresh", "nested-placeholder")))
        .await;
    loaded.assert_ok();
    let fragment = loaded.json()["components"][0]["effects"]["islandFragments"][0]
        .as_str()
        .expect("a fragment")
        .to_owned();
    assert!(fragment.contains("data-nested-content"), "{fragment}");
    assert!(fragment.contains("Nested lazy: 0"), "{fragment}");
}

#[laravel::test]
async fn the_effects_demo_answers_in_each_shape(app: Application) {
    let html = app.get("/livewire/lab").await.text();
    let (page, components) = lab(&html);
    let effects = snapshot_of(&components, "lab-effects");

    // New markup.
    let bumped = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(&page, &effects, call("bump")))
        .await;
    bumped.assert_ok();
    let body = bumped.json();
    let component = &body["components"][0];
    assert!(
        component["effects"]["html"].is_string(),
        "a rendered answer carries markup"
    );
    assert!(
        component["effects"]["html"]
            .as_str()
            .unwrap()
            .contains("data-effects-count>2<"),
        "the count moved"
    );
    let after = serde_json::from_str(component["snapshot"].as_str().expect("a snapshot")).expect("valid JSON");

    // A JSON return: the value rides in `returns`, the markup still renders.
    let reported = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(&page, &after, call("report")))
        .await;
    reported.assert_ok();
    let body = reported.json();
    let component = &body["components"][0];
    assert_eq!(
        component["effects"]["returns"],
        json!([{"count": 2, "doubled": 4}]),
        "the JSON action's value"
    );

    // Renderless: no markup, and the state still moved.
    let quiet = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(&page, &after, call("quietly")))
        .await;
    quiet.assert_ok();
    let body = quiet.json();
    let component = &body["components"][0];
    let quiet_snapshot: Value =
        serde_json::from_str(component["snapshot"].as_str().expect("a snapshot")).expect("valid JSON");
    assert_eq!(quiet_snapshot["data"]["fired"], json!(1), "the action ran");

    // The awaited body.
    let slow = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(&page, &after, call("slow")))
        .await;
    slow.assert_ok();
    let slow_body = slow.json();
    let slow_snapshot: Value =
        serde_json::from_str(slow_body["components"][0]["snapshot"].as_str().expect("a snapshot")).expect("valid JSON");
    assert_eq!(slow_snapshot["data"]["count"], json!(12), "the async body ran");
    assert!(
        slow_body["components"][0]["effects"]["html"]
            .as_str()
            .unwrap()
            .contains("data-effects-count>12<"),
        "and the answer rendered it"
    );

    // The evaluated statement.
    let celebrated = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(&page, &after, call("celebrate")))
        .await;
    celebrated.assert_ok();
    let effects = &celebrated.json()["components"][0]["effects"];
    assert_eq!(
        effects["xjs"],
        json!([{"expression": "window.__labCelebrations = 2", "params": {}}]),
        "the xjs effect is the list the client iterates"
    );
}

#[laravel::test]
async fn the_teleport_demo_moves_markup_and_keeps_its_fields(app: Application) {
    let html = app.get("/livewire/lab").await.text();
    let (page, components) = lab(&html);
    let teleport = snapshot_of(&components, "lab-teleport");
    assert!(
        teleport["data"]["kept"].is_string(),
        "the persisted field crosses the wire"
    );

    let opened = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(&page, &teleport, call("toggle")))
        .await;
    opened.assert_ok();
    let html = opened.json()["components"][0]["effects"]["html"]
        .as_str()
        .expect("the answer renders")
        .to_owned();
    assert!(html.contains("data-teleport-dialog"), "the dialog renders");
    assert!(html.contains("x-teleport=\"body\""), "and it is a teleport of the body");

    let after: Value = serde_json::from_str(opened.json()["components"][0]["snapshot"].as_str().expect("a snapshot"))
        .expect("valid JSON");
    assert_eq!(after["data"]["open"], json!(true), "it is open");

    // Sending keeps what the persisted input held.
    let sent = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(json!({
            "_token": page.token,
            "components": [{
                "snapshot": after.to_string(),
                "updates": {"draft": "hello"},
                "calls": call("send"),
            }],
        }))
        .await;
    sent.assert_ok();
    let html = sent.json()["components"][0]["effects"]["html"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(html.contains("hello"), "the sent value renders: {html}");
}

#[laravel::test]
async fn legacy_direct_models_hydrate_before_the_render(app: Application) {
    use app::models::{Post, User};
    use laravel::model::create;

    let user = User::factory().create().await.expect("a user");
    let row = create!(Post {
        user: &user,
        title: "Legacy direct",
        body: "Body"
    })
    .await
    .expect("a post");

    let html = app.get("/").await.text();
    let (page, components) = lab(&html);
    let card = snapshot_of(&components, "post-card");

    let loaded = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &card,
            json!([{"method": "load_legacy", "params": [row.id], "metadata": {}}]),
        ))
        .await;
    loaded.assert_ok();
    let body = loaded.json();
    let component = &body["components"][0];
    let snapshot: Value = serde_json::from_str(component["snapshot"].as_str().expect("a snapshot")).expect("JSON");
    assert!(
        snapshot["data"]["legacy"].is_array(),
        "the direct field carries a key: {}",
        snapshot["data"]
    );

    let refreshed = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(&page, &snapshot, call("$refresh")))
        .await;
    refreshed.assert_ok();
    let snapshot: Value = serde_json::from_str(
        refreshed.json()["components"][0]["snapshot"]
            .as_str()
            .expect("a snapshot"),
    )
    .expect("JSON");
    assert!(snapshot["data"]["legacy"].is_array(), "the row rehydrates");
}

#[laravel::test]
async fn the_locale_survives_an_update(app: Application) {
    let html = app.get("/").await.text();
    let (page, components) = lab(&html);
    let locale = snapshot_of(&components, "locale");

    assert!(html.contains("data-locale-value>en<"), "the initial locale renders");

    let changed = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(&page, &locale, call("portuguese")))
        .await;
    changed.assert_ok();
    let body = changed.json();
    let markup = body["components"][0]["effects"]["html"]
        .as_str()
        .expect("the component renders");
    assert!(markup.contains("data-locale-value>pt_BR<"), "{markup}");
    let snapshot: Value =
        serde_json::from_str(body["components"][0]["snapshot"].as_str().expect("a snapshot")).expect("valid JSON");
    assert_eq!(snapshot["memo"]["locale"], "pt_BR");
}

#[laravel::test]
async fn the_lazy_component_renders_when_the_client_asks(app: Application) {
    let html = app.get("/livewire/lab").await.text();
    let (page, components) = lab(&html);
    let carrier = snapshot_of(&components, "deferred");

    assert!(
        html.contains("__lazyLoad"),
        "the placeholder asks the browser to load it"
    );
    assert!(
        html.contains("A slot for the placeholder"),
        "the placeholder prints the slot"
    );
    assert!(
        html.contains(r#"data-deferred-forwarded="yes""#),
        "the placeholder carries the forwarded attribute"
    );

    let loaded = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(&page, &carrier, call("__lazyLoad")))
        .await;

    loaded.assert_ok();
    let body = loaded.json();
    let html = body["components"][0]["effects"]["html"]
        .as_str()
        .expect("the component renders")
        .to_owned();
    assert!(
        html.contains("Rendered on the second request"),
        "the real view arrived: {html}"
    );
}

fn island_call(method: &str, name: &str) -> Value {
    json!([{
        "method": method,
        "params": [],
        "metadata": {"island": {"name": name, "mode": "morph"}},
    }])
}

#[laravel::test]
async fn an_island_action_answers_with_only_its_fragment(app: Application) {
    let html = app.get("/livewire/lab").await.text();
    let (page, components) = lab(&html);
    let ticker = snapshot_of(&components, "ticker");

    for name in [
        "log",
        "always",
        "outer",
        "inner",
        "pair",
        "label",
        "details",
        "feed",
        "lazy",
        "nested-placeholder",
    ] {
        assert!(
            html.contains(&format!("FRAGMENT:type=island|name={name}")),
            "{name} carries its fragment markers"
        );
    }
    assert!(
        html.contains("data-nested-placeholder"),
        "a placeholder nested inside a conditional renders"
    );
    assert!(
        html.contains("data-details-placeholder"),
        "a skipped island shows its placeholder"
    );
    assert!(
        html.contains("data-lazy-placeholder"),
        "a lazy island shows its placeholder"
    );
    assert!(
        html.contains("wire:intersect.once=\"__lazyLoadIsland\""),
        "the lazy island loads when it scrolls into view"
    );

    let acted = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(&page, &ticker, island_call("tick", "log")))
        .await;

    acted.assert_ok();
    let effects = &acted.json()["components"][0]["effects"];
    let fragments = effects["islandFragments"]
        .as_array()
        .expect("an island answer carries fragments");
    assert_eq!(fragments.len(), 1, "only the targeted island answers");
    assert!(
        fragments[0].as_str().unwrap().contains("data-count>1<"),
        "the island's state moved: {fragments:?}"
    );
    assert!(effects.get("html").is_none(), "the component's markup is not sent");
}

#[laravel::test]
async fn a_full_update_skips_islands_unless_always(app: Application) {
    let html = app.get("/livewire/lab").await.text();
    let (page, components) = lab(&html);
    let ticker = snapshot_of(&components, "ticker");

    let ticked = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(&page, &ticker, call("tick")))
        .await;

    ticked.assert_ok();
    let markup = ticked.json()["components"][0]["effects"]["html"]
        .as_str()
        .expect("a full update sends the component's markup")
        .to_owned();
    assert!(markup.contains("data-shared>1<"), "the page markup moved");
    assert!(markup.contains("data-always>1<"), "an always island follows");
    assert!(
        markup.contains("name=log") && markup.contains("mode=skip"),
        "a plain island is skipped"
    );
    assert!(
        !markup.contains("data-count>1<"),
        "the skipped island keeps its markup: {markup:.200}"
    );
}

#[laravel::test]
async fn islands_sharing_a_name_update_together(app: Application) {
    let html = app.get("/livewire/lab").await.text();
    let (page, components) = lab(&html);
    let ticker = snapshot_of(&components, "ticker");

    let acted = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(&page, &ticker, island_call("$refresh", "pair")))
        .await;

    acted.assert_ok();
    let fragments = acted.json()["components"][0]["effects"]["islandFragments"]
        .as_array()
        .expect("fragments")
        .clone();
    assert_eq!(fragments.len(), 2, "both islands with that name answer");
    for fragment in &fragments {
        assert!(
            fragment.as_str().unwrap().contains("data-pair-"),
            "the pair's markup: {fragment}"
        );
    }
}

#[laravel::test]
async fn an_island_with_value_is_a_local(app: Application) {
    let html = app.get("/livewire/lab").await.text();
    let (page, components) = lab(&html);
    let ticker = snapshot_of(&components, "ticker");

    let acted = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(&page, &ticker, island_call("$refresh", "label")))
        .await;

    acted.assert_ok();
    let fragment = acted.json()["components"][0]["effects"]["islandFragments"][0]
        .as_str()
        .expect("a fragment")
        .to_owned();
    assert!(
        fragment.contains("data-label>0<"),
        "the with value reads the component: {fragment}"
    );
}

#[laravel::test]
async fn a_nested_island_updates_without_its_parent(app: Application) {
    let html = app.get("/livewire/lab").await.text();
    let (page, components) = lab(&html);
    let ticker = snapshot_of(&components, "ticker");

    let acted = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(&page, &ticker, island_call("$refresh", "inner")))
        .await;

    acted.assert_ok();
    let fragment = acted.json()["components"][0]["effects"]["islandFragments"][0]
        .as_str()
        .expect("a fragment")
        .to_owned();
    assert!(fragment.contains("data-inner>0<"), "the nested island: {fragment}");
    assert!(!fragment.contains("data-outer"), "the parent island stays: {fragment}");
}

#[laravel::test]
async fn a_skipped_island_waits_for_its_action(app: Application) {
    let html = app.get("/livewire/lab").await.text();
    let (page, components) = lab(&html);
    let ticker = snapshot_of(&components, "ticker");

    assert!(html.contains("data-details-placeholder"), "the placeholder is rendered");
    assert!(!html.contains("data-details>"), "the body is not rendered yet");

    let acted = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(&page, &ticker, island_call("$refresh", "details")))
        .await;

    acted.assert_ok();
    let fragment = acted.json()["components"][0]["effects"]["islandFragments"][0]
        .as_str()
        .expect("a fragment")
        .to_owned();
    assert!(
        fragment.contains("data-details>Details: 0<"),
        "the body arrives on its action: {fragment}"
    );
}

#[laravel::test]
async fn an_action_can_stream_an_island(app: Application) {
    let html = app.get("/livewire/lab").await.text();
    let (page, components) = lab(&html);
    let ticker = snapshot_of(&components, "ticker");

    let streamed = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(&page, &ticker, call("stream_feed")))
        .await;

    streamed.assert_ok();
    let body = streamed.text();
    assert!(
        body.contains(r#""type":"island""#),
        "an island frame comes first: {body:.160}"
    );
    assert!(
        body.contains("data-feed>Feed: 1<"),
        "the frame carries the island: {body:.160}"
    );
}

#[laravel::test]
async fn the_guarded_page_refuses_an_update_carrying_the_header(app: Application) {
    let html = app.get("/livewire/streamer").await.text();
    let (page, components) = lab(&html);
    let streamer = snapshot_of(&components, "streamer");

    let paused = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .header("x-paused", "1")
        .json(update(&page, &streamer, call("run")))
        .await;

    assert_eq!(paused.status(), 503, "the registered guard answers");
}

#[laravel::test]
async fn the_nested_child_keeps_answering_on_later_bumps(app: Application) {
    let html = app.get("/").await.text();
    let (page, components) = lab(&html);
    let wrapper = snapshot_of(&components, "nested-wrapper");
    let child = snapshot_of(&components, "nested-child");

    let wrapper_id = wrapper["memo"]["id"].as_str().expect("the wrapper's ID");
    let child_id = child["memo"]["id"].as_str().expect("the child's ID");
    let key = wrapper["memo"]["children"]
        .as_object()
        .expect("the wrapper's children")
        .iter()
        .find_map(|(key, entry)| (entry.get(1).and_then(Value::as_str) == Some(child_id)).then_some(key))
        .expect("the child's key");
    assert_eq!(
        child["memo"]["parent"],
        json!([wrapper_id, key]),
        "the child snapshot names its parent and key"
    );

    // The client sends the quiet child beside the parent that acts.
    let first = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(json!({
            "_token": page.token,
            "components": [
                {"snapshot": child.to_string(), "updates": {}, "calls": []},
                {"snapshot": wrapper.to_string(), "updates": {}, "calls": call("bump")},
            ],
        }))
        .await;
    first.assert_ok();

    let body = first.json();
    // The batch answered the child first: it renders with the prop the parent had.
    let child_after: Value = serde_json::from_str(
        body["components"][0]["snapshot"]
            .as_str()
            .expect("the child's snapshot"),
    )
    .expect("valid JSON");
    let parent_after: Value =
        serde_json::from_str(body["components"][1]["snapshot"].as_str().expect("a snapshot")).expect("valid JSON");
    assert_eq!(
        child_after["memo"]["attributes"]["data-forwarded"], "yes",
        "the child keeps the forwarded attribute in its snapshot"
    );

    let second = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(json!({
            "_token": page.token,
            "components": [
                {"snapshot": child_after.to_string(), "updates": {}, "calls": []},
                {"snapshot": parent_after.to_string(), "updates": {}, "calls": call("bump")},
            ],
        }))
        .await;

    second.assert_ok();
    let body = second.json();

    // The child keeps its slot, which it renders in its own answer...
    let child_html = body["components"][0]["effects"]["html"]
        .as_str()
        .expect("the child renders");
    assert!(
        child_html.contains("data-child-step"),
        "the child still renders: {child_html}"
    );
    assert!(
        child_html.contains("from the parent"),
        "and keeps the slot content: {child_html}"
    );

    // ...and the parent's answer stubs the child and sends its slot as a fragment.
    let parent_effects = &body["components"][1]["effects"];
    assert!(
        parent_effects["slotFragments"].is_array(),
        "the slot travels as a fragment"
    );
    let parent_html = parent_effects["html"].as_str().expect("the parent renders again");
    assert!(
        !parent_html.contains("data-child-step"),
        "the parent stubs the child: {parent_html}"
    );
}

#[laravel::test]
async fn a_page_component_answers_updates_with_its_fragment(app: Application) {
    let html = app.get("/livewire/page-demo").await.text();
    assert!(html.starts_with("<!DOCTYPE html>"), "the route answers a document");
    assert!(html.contains("data-page-demo"), "the component's markup is inside it");

    let (page, components) = lab(&html);
    let demo = snapshot_of(&components, "page-demo");

    let clicked = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(&page, &demo, call("click")))
        .await;

    clicked.assert_ok();
    let body = clicked.json();
    let markup = body["components"][0]["effects"]["html"]
        .as_str()
        .expect("the update renders")
        .to_owned();

    // A document morphed onto the page's <html> destroys head and body; the update must be the
    // fragment the layout wraps on the first request.
    assert!(
        markup.starts_with("<div"),
        "the answer is a fragment: {}",
        &markup[..40.min(markup.len())]
    );
    assert!(!markup.contains("<html"), "never a document");
    assert!(markup.contains("data-clicks>1<"), "the state moved: {markup}");
}

#[laravel::test]
async fn an_embedded_example_allows_only_the_documentation_to_frame_it(app: Application) {
    app.get("/examples/counter")
        .await
        .assert_ok()
        .assert_header_missing("x-frame-options")
        .assert_header_contains("content-security-policy", "frame-ancestors https://localdev.it");
}

#[laravel::test]
async fn a_failed_validation_feeds_the_error_helper_and_the_json_meta(app: Application) {
    let html = app.get("/livewire/counter").await.text();
    let (page, components) = lab(&html);
    let counter = snapshot_of(&components, "counter");
    let mut long = update(&page, &counter, call("save"));
    long["components"][0]["updates"] = json!({ "label": "this label is far too long" });

    let rendered = app.post(&page.update_uri).header("x-livewire", "1").json(long).await;
    rendered.assert_ok();
    let body = rendered.json();
    let markup = body["components"][0]["effects"]["html"].as_str().expect("markup");
    let snap: Value =
        serde_json::from_str(body["components"][0]["snapshot"].as_str().expect("snapshot")).expect("json");
    assert!(snap["memo"]["errors"].is_object(), "memo errors: {}", snap["memo"]);
    assert!(
        markup.contains("data-label-error"),
        "the template's error() sees the failure; markup: {markup}"
    );

    let mut json_call = update(&page, &counter, call("report_validated"));
    json_call["components"][0]["updates"] = json!({ "label": "this label is far too long" });
    let answered = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(json_call)
        .await;
    answered.assert_ok();
    let body = answered.json();
    let errors = &body["components"][0]["effects"]["returnsMeta"]["0"]["errors"]["label"];
    assert!(
        errors.as_array().is_some_and(|messages| !messages.is_empty()),
        "a JSON call answers in returnsMeta"
    );
}

#[laravel::test]
async fn optional_and_list_references_fetch_their_rows(app: Application) {
    use app::models::{Post, User};
    use laravel::model::create;

    let user = User::factory().create().await.expect("a user");
    let first = create!(Post {
        user: &user,
        title: "Optional first",
        body: "Body"
    })
    .await
    .expect("a post");
    let second = create!(Post {
        user: &user,
        title: "Optional second",
        body: "Body"
    })
    .await
    .expect("a post");

    let response = app.get("/livewire/model-shapes").await;
    let html = response.text();
    let (page, components) = lab(&html);
    let shapes = snapshot_of(&components, "model-shapes");

    let marked = app
        .post(&page.update_uri)
        .with_cookies_from(&response)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &shapes,
            json!([{"method": "choose", "params": [first.id], "metadata": {}}]),
        ))
        .await;
    marked.assert_ok();
    let body = marked.json();
    let markup = body["components"][0]["effects"]["html"].as_str().expect("markup");
    assert!(
        markup.contains("Optional first"),
        "the optional row is fetched before render: {markup}"
    );

    let after: Value =
        serde_json::from_str(body["components"][0]["snapshot"].as_str().expect("snapshot")).expect("json");
    let listed = app
        .post(&page.update_uri)
        .with_cookies_from(&response)
        .header("x-livewire", "1")
        .json(update(
            &page,
            &after,
            json!([{"method": "load_pair", "params": [first.id, second.id], "metadata": {}}]),
        ))
        .await;
    listed.assert_ok();
    let markup = listed.json()["components"][0]["effects"]["html"]
        .as_str()
        .expect("markup")
        .to_owned();
    assert_eq!(
        markup.matches("data-many-title").count(),
        2,
        "both rows are fetched and rendered"
    );
}

#[laravel::test]
async fn a_modelable_child_takes_the_parent_value(app: Application) {
    let html = app.get("/livewire/modelable").await.text();
    let (page, components) = lab(&html);
    let parent = snapshot_of(&components, "modelable");
    let child = snapshot_of(&components, "modelable-field");

    assert!(
        html.contains("wire:model=\"$parent.name\""),
        "the parent writes the binding: {html}"
    );
    assert!(
        html.contains("x-modelable=\"$wire.value\""),
        "the child exposes its field"
    );
    assert!(
        html.contains("data-child-value>Ada"),
        "the mount seeds the child: {html}"
    );
    assert_eq!(child["memo"]["bindings"]["name"], json!("value"));
    assert_eq!(child["memo"]["bindingsDirectives"]["wire:model"], json!("$parent.name"));

    // The parent changes the value on the server, and the child, in the same batch, ends with it.
    let both = json!({
        "_token": page.token,
        "components": [
            {"snapshot": parent.to_string(), "updates": {}, "calls": [{"method": "rename", "params": [], "metadata": {}}]},
            {"snapshot": child.to_string(), "updates": {}, "calls": [{"method": "$commit", "params": [], "metadata": {}}]},
        ],
    });
    let answered = app.post(&page.update_uri).header("x-livewire", "1").json(both).await;
    answered.assert_ok();
    let body = answered.json();
    let markup = body["components"][1]["effects"]["html"]
        .as_str()
        .expect("the child rendered");
    assert!(
        markup.contains("from the server"),
        "the child honours the parent's value: {markup}"
    );
}

#[laravel::test]
async fn a_bound_child_accepts_its_own_update(app: Application) {
    let html = app.get("/livewire/modelable").await.text();
    let (page, components) = lab(&html);
    let child = snapshot_of(&components, "modelable-field");
    let mut payload = update(&page, &child, call("$commit"));
    payload["components"][0]["updates"] = json!({ "value": "Zed" });
    let answered = app.post(&page.update_uri).header("x-livewire", "1").json(payload).await;
    eprintln!(
        "BOUND status={} body={}",
        answered.status(),
        answered.text().chars().take(300).collect::<String>()
    );
    answered.assert_ok();
}

#[laravel::test]
async fn a_child_mounted_by_an_update_announces_its_module(app: Application) {
    let html = app.get("/livewire/lab").await.text();
    let (page, components) = lab(&html);
    let effects = snapshot_of(&components, "lab-effects");

    let answer = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(&page, &effects, call("mount_child")))
        .await;

    answer.assert_status(200);
    let body = answer.json();
    let component = &body["components"][0];
    let markup = component["effects"]["html"].as_str().expect("the update renders");

    assert!(markup.contains("data-child"), "the late child mounted");
    assert!(markup.contains("data-slot"), "its slotless view still renders");

    let modules = component["effects"]["childScriptModules"]
        .as_array()
        .expect("the mounted child's module is announced");
    assert_eq!(modules.len(), 1);
    assert_eq!(modules[0]["name"], json!("nested-child"));
    assert!(modules[0]["hash"].is_number(), "the module carries its file hash");

    // A child mounted by an update still runs its blocks: the scripts ride on its own effects, and
    // the asset goes into the response-level object the client injects.
    let child_scripts = attribute_values(markup, "wire:effects")
        .into_iter()
        .map(|value| serde_json::from_str::<Value>(&unescape(&value)).expect("the child effects are JSON"))
        .find_map(|effect| effect["scripts"]["nested-child:script:0"].as_str().map(str::to_owned))
        .expect("the child carries its script effect");
    assert!(child_scripts.contains("__nestedScripts"), "{child_scripts}");

    let assets = body["assets"]
        .as_object()
        .expect("the response carries an assets object");
    let asset = assets["nested-child:assets:0"]
        .as_str()
        .expect("the child's asset is in the response");
    assert!(asset.contains("__nestedAssets"), "{asset}");
}

#[laravel::test]
async fn a_render_does_not_resend_blocks_the_snapshot_already_ran(app: Application) {
    let html = app.get("/livewire/lab").await.text();
    let (page, components) = lab(&html);
    let effects = snapshot_of(&components, "lab-effects");

    let answer = app
        .post(&page.update_uri)
        .header("x-livewire", "1")
        .json(update(&page, &effects, call("bump")))
        .await;

    answer.assert_status(200);
    let body = answer.json();
    let component = &body["components"][0];

    assert!(
        component["effects"].get("scripts").is_none(),
        "the script block already ran on the page"
    );
    assert_eq!(body["assets"], json!({}), "the asset block is not sent twice");

    let snapshot: Value = serde_json::from_str(component["snapshot"].as_str().expect("a snapshot")).expect("JSON");
    assert_eq!(snapshot["memo"]["scripts"], json!(["lab-effects:script:0"]));
    assert_eq!(snapshot["memo"]["assets"], json!(["lab-effects:assets:0"]));
}
