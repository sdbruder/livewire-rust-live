//! The effects and memo entries, pinned to the shapes upstream's PHP writes.
//!
//! Each assertion runs the real component through the real endpoint and compares the wire values
//! with the shape read out of the pinned sources named in the fixture's `source` field.

use laravel::testing::prelude::*;
use serde_json::{Value, json};

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/protocol/effects.json")).expect("the fixture parses")
}

fn attribute(html: &str, name: &str) -> String {
    let needle = if name == "content" {
        "csrf-token\" content=\"".to_owned()
    } else {
        format!("{name}=\"")
    };
    let start = html.find(&needle).expect("the attribute") + needle.len();
    let rest = &html[start..];

    rest[..rest.find('"').expect("the value ends")].to_owned()
}

fn unescape(value: &str) -> String {
    value
        .replace("&quot;", "\"")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&#39;", "'")
}

fn snapshot_of(html: &str) -> Value {
    serde_json::from_str(&unescape(&attribute(html, "wire:snapshot"))).expect("the snapshot parses")
}

fn call(token: &str, snapshot: &Value, calls: Value) -> Value {
    json!({
        "_token": token,
        "components": [{
            "snapshot": serde_json::to_string(snapshot).expect("the snapshot encodes"),
            "updates": {},
            "calls": calls,
        }],
    })
}

#[laravel::test]
async fn the_url_effect_describes_each_property_as_upstream_does(app: Application) {
    let html = app.get("/livewire/counter").await.text();
    let effects: Value = serde_json::from_str(&unescape(&attribute(&html, "wire:effects"))).expect("effects parse");

    assert_eq!(&effects["url"], &fixture()["url"]);
}

#[laravel::test]
async fn the_snapshot_memo_matches_upstreams_lists(app: Application) {
    let html = app.get("/livewire/counter").await.text();
    let memo = &snapshot_of(&html)["memo"];
    let expected = &fixture()["memo"];

    assert_eq!(memo["isolate"], expected["isolate"]);
    assert_eq!(memo["json"], expected["json"]);
    assert_eq!(memo["async"], expected["async"]);
}

#[laravel::test]
async fn an_actions_return_occupies_its_own_slot(app: Application) {
    let page = app.get("/livewire/counter").await;
    let html = page.text();
    let update_uri = attribute(&html, "data-update-uri");
    let token = attribute(&html, "content");
    let snapshot = snapshot_of(&html);

    let plain = app
        .post(&update_uri)
        .with_cookies_from(&page)
        .header("x-livewire", "1")
        .json(call(
            &token,
            &snapshot,
            json!([{"method": "increment", "params": [], "metadata": {}}]),
        ))
        .await;
    plain.assert_ok();
    assert_eq!(
        plain.json()["components"][0]["effects"]["returns"],
        fixture()["returns"]["after_a_plain_action"]
    );

    let json_action = app
        .post(&update_uri)
        .with_cookies_from(&page)
        .header("x-livewire", "1")
        .json(call(
            &token,
            &snapshot,
            json!([{"method": "report", "params": [], "metadata": {}}]),
        ))
        .await;
    json_action.assert_ok();
    assert_eq!(
        json_action.json()["components"][0]["effects"]["returns"],
        fixture()["returns"]["after_a_json_action"]
    );
}
