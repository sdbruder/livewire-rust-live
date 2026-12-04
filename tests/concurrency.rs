//! Many components in flight at once, each with its own session, must not see each other's state.

use laravel::testing::prelude::*;
use serde_json::{Value, json};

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

fn snapshot_of(html: &str) -> String {
    let start = html.find("wire:snapshot=\"").expect("a snapshot") + "wire:snapshot=\"".len();
    let rest = &html[start..];

    rest[..rest.find('"').expect("the snapshot ends")]
        .replace("&quot;", "\"")
        .replace("&amp;", "&")
}

#[laravel::test]
async fn twenty_sessions_keep_their_own_state(app: Application) {
    let renders: Vec<_> = (0..20)
        .map(|index| {
            let app = &app;
            async move {
                let page = app.get("/livewire/counter").await;
                page.assert_ok();

                let html = page.text();
                (index, page, html)
            }
        })
        .collect();

    let pages = futures_util::future::join_all(renders).await;

    let updates: Vec<_> = pages
        .into_iter()
        .map(|(index, page, html)| {
            let app = &app;
            async move {
                let update_uri = attribute(&html, "data-update-uri");
                let token = attribute(&html, "content");
                let snapshot = snapshot_of(&html);

                let response = app
                    .post(&update_uri)
                    .with_cookies_from(&page)
                    .header("x-livewire", "1")
                    .json(json!({
                        "_token": token,
                        "components": [{
                            "snapshot": snapshot,
                            "updates": {},
                            "calls": [{"method": "add", "params": [index + 1], "metadata": {}}],
                        }],
                    }))
                    .await;
                response.assert_ok();

                (index, response.json())
            }
        })
        .collect();

    let responses = futures_util::future::join_all(updates).await;

    for (index, body) in responses {
        let component = body["components"][0].clone();
        let snapshot: Value =
            serde_json::from_str(component["snapshot"].as_str().expect("a snapshot")).expect("valid JSON");

        // Every component started at five and added its own offset, so a shared state would show
        // here as a count that another request wrote.
        assert_eq!(
            snapshot["data"]["count"],
            json!(5 + index + 1),
            "request {index} saw another request's state"
        );

        // The markup effect is the component's inner view: no wrapper, and this request's count.
        let html = component["effects"]["html"].as_str().expect("markup");
        assert!(
            html.contains(&format!("data-count>{}<", 5 + index + 1)),
            "request {index} rendered another request's count"
        );
    }
}
